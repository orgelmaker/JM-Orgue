"""Windows background test of the embedded Tauri UI (pywin32 and websocket-client).

Starts its own test profile on a private, never activated Windows desktop.
DevTools sends pointer input to that WebView2 target only. No system mouse,
production profile, installed app or foreground window is used. Routing tests
require an available stereo (or wider) stream. No notes or test tones are sent.
"""
import argparse
import base64
from contextlib import contextmanager
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
from urllib.request import Request, urlopen
import uuid

import websocket
import win32con
import win32event
import win32process
import win32service
from organ_project_background_test import fixtures, stop_map, write_fixture


def unused_port():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


def get_json(port, path, body=None, timeout=2):
    data = None if body is None else json.dumps(body).encode()
    request = Request(f'http://127.0.0.1:{port}{path}', data=data,
                      headers={'Content-Type': 'application/json'} if data else {})
    with urlopen(request, timeout=timeout) as stream:
        return json.load(stream)


def fixture_with_pedal(directory):
    source, _, _ = fixtures(directory)
    text = source.read_text(encoding='utf-8')
    text = text.replace('HasPedals=N', 'HasPedals=Y').replace('NumberOfStops=2', 'NumberOfStops=1')
    text = text.replace('Stop002=002\n', '')
    # Put the second existing stop on a real GrandOrgue pedal division.
    pedal = text[text.index('[Manual001]'):text.index('[Stop001]')]
    pedal = pedal.replace('[Manual001]', '[Manual000]').replace('Name=Manuaal', 'Name=Pedaal')
    path = directory / 'Routeringsproef.organ'
    write_fixture(path, (text + pedal.replace('Stop001=001', 'Stop001=002')).encode('utf-8'))
    return path


def routes(port):
    return {entry['name']: entry['channels'] for entry in get_json(port, '/division_channels')['divisions']}


def wait_routes(port, expected):
    deadline = time.monotonic() + 6
    while time.monotonic() < deadline:
        actual = routes(port)
        if actual == expected:
            return
        time.sleep(.1)
    raise AssertionError(f'Native routes {actual} differ from {expected}')


class Page:
    def __init__(self, socket_url):
        self.socket = websocket.create_connection(socket_url, timeout=5, suppress_origin=True)
        self.sequence = 0

    def command(self, method, params):
        self.sequence += 1
        self.socket.send(json.dumps({'id': self.sequence, 'method': method, 'params': params}))
        while True:
            response = json.loads(self.socket.recv())
            if response.get('id') == self.sequence:
                assert 'error' not in response, response
                return response['result']

    def evaluate(self, expression):
        result = self.command('Runtime.evaluate', {'expression': expression, 'returnByValue': True})
        assert 'exceptionDetails' not in result, result
        return result['result'].get('value')

    def mode(self):
        return self.evaluate('document.querySelector("[data-testid=interface-mode]:not(:disabled)")?.dataset.mode')

    def wait_for(self, expression, seconds=4):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            if self.evaluate(expression):
                return
            time.sleep(.05)
        raise AssertionError(f'Condition timed out: {expression}')

    def screenshot(self, path):
        image = self.command('Page.captureScreenshot', {'format': 'png', 'fromSurface': True})
        path.write_bytes(base64.b64decode(image['data']))

    def pointer(self, event_type, xy):
        self.command('Input.dispatchMouseEvent', {'type': event_type, 'x': xy[0], 'y': xy[1],
            'button': 'left', 'buttons': 0 if event_type == 'mouseReleased' else 1, 'clickCount': 1})

    def key(self, event_type, key, keycode):
        self.command('Input.dispatchKeyEvent', {'type': event_type, 'key': key, 'code': key,
            'windowsVirtualKeyCode': keycode, 'nativeVirtualKeyCode': keycode})

    def function_key(self, number):
        for event_type in ('rawKeyDown', 'keyUp'):
            self.key(event_type, f'F{number}', 111 + number)

    def button_position(self, selector='[data-testid=interface-mode]'):
        xy = self.evaluate('''(selector => {
            const button = document.querySelector(selector);
            if (!button) return null;
            button.scrollIntoView({block: 'nearest'});
            const r = button.getBoundingClientRect();
            const x = r.x + r.width / 2, y = r.y + r.height / 2;
            return button.contains(document.elementFromPoint(x, y)) ? [x,y] : null;
        })(''' + json.dumps(selector) + ')')
        assert xy, f'Button {selector} is missing, covered or outside its viewport'
        return xy

    def click(self, selector):
        self.wait_for('!!document.querySelector(' + json.dumps(selector + ':not(:disabled)') + ')')
        xy = self.button_position(selector)
        self.pointer('mousePressed', xy)
        self.pointer('mouseReleased', xy)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--output', type=Path, help='Parent directory for new test artifacts')
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    assert exe.is_file() and exe.name.lower() == 'vpo-app.exe'
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='interface-webview-', dir=args.output)).resolve()
    print(f'Test directory: {work}', flush=True)
    profile = work / 'profile'
    profile.mkdir()
    name = 'JM-Orgue-test-' + uuid.uuid4().hex
    desktop = win32service.CreateDesktop(name, 0, win32con.MAXIMUM_ALLOWED, None)
    station = win32service.GetUserObjectInformation(win32service.GetProcessWindowStation(), win32con.UOI_NAME)
    result = {'status': 'running', 'executable': str(exe), 'private_desktop': name,
              'processes': [], 'checks': []}

    @contextmanager
    def run():
        api_port = unused_port()
        debug_port = unused_port()
        assert api_port != debug_port
        env = os.environ.copy()
        env['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = (
            f'--remote-debugging-address=127.0.0.1 --remote-debugging-port={debug_port} '
            '--disable-background-timer-throttling --disable-renderer-backgrounding '
            '--disable-backgrounding-occluded-windows'
        )
        startup = win32process.STARTUPINFO()
        startup.lpDesktop = station + '\\' + name
        args = [str(exe), f'--test-api={api_port}', '--test-data-dir', str(profile)]
        process, thread, pid, _ = win32process.CreateProcess(str(exe), subprocess.list2cmdline(args),
            None, None, False, subprocess.CREATE_NO_WINDOW | win32con.CREATE_UNICODE_ENVIRONMENT,
            env, str(exe.parent), startup)
        result['processes'].append(pid)
        attached = None
        page_url = None
        try:
            deadline = time.monotonic() + 55
            while time.monotonic() < deadline:
                assert win32event.WaitForSingleObject(process, 0) != win32con.WAIT_OBJECT_0, 'App exited during startup'
                try:
                    actual = get_json(api_port, '/test/profile')
                    assert actual['process_id'] == pid and Path(actual['app_data_dir']).resolve() == profile
                    if not attached:
                        for item in get_json(debug_port, '/json/list'):
                            if item.get('type') != 'page':
                                continue
                            page_url = item.get('url', '')
                            if page_url.startswith(('http://tauri.localhost/', 'https://tauri.localhost/')):
                                attached = Page(item['webSocketDebuggerUrl'])
                                break
                    if attached and attached.mode() and attached.evaluate('!document.querySelector(".boot-splash")'):
                        break
                except (OSError, websocket.WebSocketException):
                    pass
                time.sleep(.15)
            else:
                raise TimeoutError(f'No ready embedded mode button; page URL: {page_url}')
            assert any(win32process.GetWindowThreadProcessId(window)[1] == pid
                       for window in desktop.EnumDesktopWindows()), 'Window outside private desktop'
            result['page_url'] = page_url
            yield attached, api_port
        finally:
            if attached:
                attached.socket.close()
            if win32event.WaitForSingleObject(process, 0) != win32con.WAIT_OBJECT_0:
                win32process.TerminateProcess(process, 0)
                assert win32event.WaitForSingleObject(process, 10000) == win32con.WAIT_OBJECT_0
            thread.Close()
            process.Close()

    def check(label):
        result['checks'].append(label)
        print('OK', label, flush=True)

    def require_mode(page, port, expected):
        assert page.mode() == expected
        assert get_json(port, '/settings/interface_mode')['mode'] == expected

    def hold(page, port, before, after):
        xy = page.button_position()
        page.pointer('mousePressed', xy)
        started = time.monotonic()
        time.sleep(2.6)
        require_mode(page, port, before)
        while time.monotonic() - started < 5:
            if page.mode() == after:
                break
            time.sleep(.025)
        elapsed = time.monotonic() - started
        assert 2.95 <= elapsed < 5, f'transition after {elapsed:.3f}s'
        require_mode(page, port, after)
        result.setdefault('transition_seconds', []).append(round(elapsed, 3))
        # Stay down past a possible second 3-second interval.
        time.sleep(3.1)
        page.pointer('mouseReleased', xy)
        require_mode(page, port, after)
        check(f'one {before} to {after} transition while held, threshold observed at {elapsed:.3f}s')

    try:
        with run() as (page, port):
            require_mode(page, port, 'normal')
            page.function_key(2)
            page.wait_for('!!document.querySelector("[data-testid=basic-settings]")')
            check('Normal F2 opens basic settings')
            page.function_key(5)
            assert page.evaluate('!!document.querySelector("[data-testid=basic-settings]") && !document.querySelector("[data-testid=organ-builder]")')
            check('Normal F5 leaves basic settings open and the organ builder hidden')
            page.screenshot(work / 'normal-basic-settings.png')
            xy = page.button_position()
            page.pointer('mousePressed', xy)
            page.pointer('mouseReleased', xy)
            require_mode(page, port, 'normal')
            assert page.evaluate('!!document.querySelector("#interface-mode-help.shown")')
            check('short click explains the gesture and keeps Normal')
            page.pointer('mousePressed', xy)
            time.sleep(2.6)
            page.pointer('mouseReleased', xy)
            time.sleep(.6)
            require_mode(page, port, 'normal')
            check('release after 2.6 seconds cancels the pending switch')
            page.pointer('mousePressed', xy)
            time.sleep(.1)
            page.pointer('mouseMoved', [1, 1])
            time.sleep(3.2)
            page.pointer('mouseReleased', [1, 1])
            require_mode(page, port, 'normal')
            check('moving outside the pressed button cancels the pending switch')
            hold(page, port, 'normal', 'pro')
        with run() as (page, port):
            require_mode(page, port, 'pro')
            check('new native process with the same profile opens in Pro')
            page.function_key(5)
            page.wait_for('!!document.querySelector("[data-testid=organ-builder]")')
            check('Pro F5 opens the organ builder with an empty library')
            page.function_key(1)
            page.wait_for('!document.querySelector("[data-testid=organ-builder]")')
            page.click('[role=tab][title=F5]')
            page.wait_for('!!document.querySelector("[data-testid=organ-builder]")')
            check('Pro organ builder opens by clicking its tab from the library')
            page.screenshot(work / 'pro-organ-builder.png')
            hold(page, port, 'pro', 'normal')
        with run() as (page, port):
            require_mode(page, port, 'normal')
            check('third native process opens in Normal')

            first = fixture_with_pedal(work / 'organs')
            get_json(port, '/load_organ', {'path': str(first)}, timeout=30)
            organ = get_json(port, '/organ')
            assert Path(organ['id']).resolve() == first
            page.wait_for('!!document.querySelector(".header-organ-name")')
            page.function_key(2)
            page.wait_for('!!document.querySelector("[data-testid=basic-next]")', seconds=8)
            channels = get_json(port, '/division_channels')['channels']
            result['audio_stream_channels'] = channels
            assert channels >= 2, 'The native routing UI test requires an active stereo or multichannel stream'
            manual = '[data-testid=basic-output-routing] [data-division="Manuaal"]'
            pedal = '[data-testid=basic-output-routing] [data-division="Pedaal"]'
            first_pair = ' input[data-output-start="0"]'
            for selector in (manual, pedal):
                page.wait_for('!!document.querySelector(' + json.dumps(selector + first_pair) + ')')
            check('Normal audio setup exposes separate output choices for the manual and pedal')
            page.click(manual + first_pair)
            wait_routes(port, {'Manuaal': [0, 1], 'Pedaal': []})
            page.click(pedal + ' details summary')
            page.click(pedal + ' input[data-output-channel="1"]')
            expected_routes = {'Manuaal': [0, 1], 'Pedaal': [1]}
            wait_routes(port, expected_routes)
            check('real selections route the manual to channels 1 and 2, and the pedal to channel 2 alone')
            page.screenshot(work / 'normal-manual-pedal-outputs.png')
            page.click('[data-testid=basic-next]')
            page.wait_for('!!document.querySelector("[data-testid=basic-play]")')
            page.click('[data-testid=basic-play]')
            page.wait_for('!document.querySelector("[data-testid=basic-settings]")')
            stop_id = next(iter(stop_map(organ).values()))['id']
            drawn = get_json(port, '/stops/set', {'ids': [stop_id]})
            assert stop_id in drawn['drawn_stops']
            hold(page, port, 'normal', 'pro')
            assert get_json(port, '/organ')['id'] == organ['id']
            assert get_json(port, '/stops/drawn') == drawn
            wait_routes(port, expected_routes)
            result['organ'] = {'id': organ['id'], 'drawn_stops': drawn['drawn_stops']}
            check('same loaded organ and drawn register before and after the real mode-button press')

            xy = page.button_position()
            page.pointer('mousePressed', xy)
            page.pointer('mouseReleased', xy)
            assert page.evaluate('document.activeElement?.dataset.testid === "interface-mode"')
            page.key('rawKeyDown', 'Enter', 13)
            time.sleep(2.6)
            require_mode(page, port, 'pro')
            page.wait_for('document.querySelector("[data-testid=interface-mode]")?.dataset.mode === "normal"', seconds=2)
            page.key('keyUp', 'Enter', 13)
            require_mode(page, port, 'normal')
            check('holding Enter on the focused mode button changes Pro into Normal')
            wait_routes(port, expected_routes)
        with run() as (page, port):
            require_mode(page, port, 'normal')
            get_json(port, '/load_organ', {'path': str(first)}, timeout=30)
            page.wait_for('!!document.querySelector(".header-organ-name")')
            page.function_key(2)
            page.wait_for('!!document.querySelector(' + json.dumps(manual + first_pair) + ')?.checked')
            page.wait_for('!!document.querySelector(' + json.dumps(pedal + first_pair) + ')?.indeterminate')
            wait_routes(port, expected_routes)
            result['restored_output_routes_zero_based'] = expected_routes
            check('manual and pedal output selections survive both mode switches, a native restart and organ reload')
        result['status'] = 'passed'
    except BaseException as error:
        result['status'] = 'failed'
        result['error'] = repr(error)
        raise
    finally:
        desktop.CloseDesktop()
        (work / 'result.json').write_text(json.dumps(result, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
