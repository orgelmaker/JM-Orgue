"""Echte app op een verborgen Windows-bureaublad: setzer inleren via MIDI, en de setzerstand die vensters delen.

Eigen testprofiel, eigen MIDI-injectie; er is geen echte speeltafel of muis bij nodig.
Gebruik: python testscripts/setzer_schermen_webview_test.py --exe target/release/vpo-app.exe
"""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile
import time
import uuid

import win32con
import win32event
import win32process
import win32service
from interface_mode_webview_test import Page, fixture_with_pedal, get_json, unused_port


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    exe = parser.parse_args().exe.resolve(strict=True)
    work = Path(tempfile.mkdtemp(prefix='setzer-webview-')).resolve()
    (work / 'profile').mkdir()
    desktop = win32service.CreateDesktop('JM-Orgue-test-' + uuid.uuid4().hex, 0, win32con.MAXIMUM_ALLOWED, None)
    station = win32service.GetUserObjectInformation(win32service.GetProcessWindowStation(), win32con.UOI_NAME)
    port, debug = unused_port(), unused_port()
    env = dict(os.environ, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f'--remote-debugging-address=127.0.0.1 '
               f'--remote-debugging-port={debug} --disable-background-timer-throttling --disable-renderer-backgrounding '
               '--disable-backgrounding-occluded-windows')
    startup = win32process.STARTUPINFO()
    startup.lpDesktop = station + '\\' + win32service.GetUserObjectInformation(desktop, win32con.UOI_NAME)
    args = [str(exe), f'--test-api={port}', '--test-data-dir', str(work / 'profile')]
    process, thread, _, _ = win32process.CreateProcess(str(exe), subprocess.list2cmdline(args), None, None, False,
        subprocess.CREATE_NO_WINDOW | win32con.CREATE_UNICODE_ENVIRONMENT, env, str(exe.parent), startup)

    def pagina(kies, seconden=40):
        eind = time.monotonic() + seconden
        while time.monotonic() < eind:
            try:
                for item in get_json(debug, '/json/list'):
                    if item.get('type') == 'page' and 'tauri.localhost' in item['url'] and kies(item['url']):
                        return Page(item['webSocketDebuggerUrl'])
            except OSError:
                pass
            time.sleep(.2)
        raise TimeoutError('venster niet gevonden')

    def druk(noot):
        for aan in (1, 0):
            get_json(port, f'/midi/inject?note={noot}&channel=15&on={aan}', {})
            time.sleep(.05)

    def nummer(page, tekst):
        page.wait_for(f'document.querySelector(".setzer-display")?.textContent.trim() === "{tekst}"', seconds=5)

    try:
        page = pagina(lambda url: '#panel' not in url)
        page.wait_for('!!document.querySelector("[data-testid=interface-mode]:not(:disabled)") && !document.querySelector(".boot-splash")', 40)
        page.evaluate('localStorage.setItem("jm-orgue-inst-tab-alg", "pistons")')
        if page.mode() != 'pro':
            xy = page.button_position()
            page.pointer('mousePressed', xy)
            page.wait_for('document.querySelector("[data-testid=interface-mode]")?.dataset.mode === "pro"', 6)
            page.pointer('mouseReleased', xy)
        get_json(port, '/load_organ', {'path': str(fixture_with_pedal(work / 'organs'))}, timeout=30)
        page.wait_for('!!document.querySelector(".setzer-display")', 15)

        # Inleren op de balk (rechtermuis op cijfer 4).
        page.evaluate('document.querySelectorAll(".digit-btn")[4].dispatchEvent(new MouseEvent("contextmenu", {bubbles: true}))')
        page.wait_for('!!document.querySelector(".setzer-context-menu button")')
        page.evaluate('document.querySelector(".setzer-context-menu button").click()')
        page.wait_for('!!document.querySelector("[data-testid=setzer-leer] button")')
        begin = time.monotonic()
        page.evaluate('1 + 1')
        assert time.monotonic() - begin < 1, 'het venster staat stil tijdens het inleren'
        time.sleep(.3)
        druk(20)
        page.wait_for('document.querySelectorAll(".digit-btn")[4].classList.contains("has-midi")')
        time.sleep(.3)
        druk(20)
        nummer(page, '004')
        print('OK inleren op de balk, en de knop roept het cijfer op', flush=True)

        # Het andere scherm. Een echt extra venster krijgt in testmodus een eigen browserprofiel en is van buiten
        # niet te bedienen; daarom meldt deze pagina zelf een stand als "ander venster" via de echte backend.
        # Twee echte pagina's naast elkaar staan in setzer_schermen_ui_test.mjs.
        page.evaluate("""window.gezien = []; window.stuur = (preset, setMode) => window.__TAURI_INTERNALS__.invoke('get_setzer_state')
            .then(s => window.__TAURI_INTERNALS__.invoke('report_setzer_state', { organ: s.organ, level: s.level, preset, setMode,
                data: s.data, bron: 'ander venster', alleenData: false })).catch(e => { window.fout = String(e); }); 0""")
        page.evaluate('window.stuur(14, false); 0')
        nummer(page, '014')
        stop_id = next(s for d in get_json(port, '/organ')['divisions'] for s in d['stops'])['id']
        get_json(port, '/stops/set', {'ids': [stop_id]})
        page.evaluate('window.stuur(14, true); 0')
        page.wait_for('!!document.querySelector(".set-btn.active")')
        page.evaluate('document.querySelectorAll(".digit-btn")[6].click()')
        nummer(page, '016')
        setzer = get_json(port, '/state')['setzer']
        assert setzer['preset'] == 16 and not setzer['set_mode'] and setzer['data'][6], setzer
        druk(20)
        nummer(page, '014')
        assert not page.evaluate('window.fout || ""')
        print('OK stand van een ander venster komt over, en de backend kent de stand van dit venster', flush=True)

        # Lijst in de instellingen: cijfer 7 inleren, proberen, annuleren.
        page.function_key(3)
        page.wait_for('!!document.querySelector("#sec-pistons-learn_title")', 6)
        for tekst in ('Overslaan', 'Knoppen inleren'):
            page.evaluate(f'[...document.querySelectorAll("button")].find(b => b.textContent.trim() === "{tekst}")?.click()')
        page.evaluate('document.querySelector("#sec-pistons-learn_title").parentElement.querySelector("button").click()')
        rij = 'document.querySelector(\'.fb-learn-row[data-actie="7"]\')'
        page.wait_for('!!' + rij)
        page.evaluate(rij + '.querySelector("button").click()')
        page.wait_for(rij + '.classList.contains("learning")')
        time.sleep(.3)
        druk(21)
        page.wait_for(rij + '.querySelector(".fb-learn-note").textContent.includes("✓")')
        time.sleep(1.8)  # de setzerbalk telt pas na anderhalve seconde als weg
        druk(21)
        page.wait_for(rij + '.classList.contains("ingedrukt")', 2)
        page.evaluate('document.querySelector(\'.fb-learn-row[data-actie="8"] button\').click()')
        page.wait_for('document.querySelector(\'.fb-learn-row[data-actie="8"]\').classList.contains("learning")')
        time.sleep(.3)
        page.evaluate('document.querySelector(\'.fb-learn-row[data-actie="8"] button\').click()')
        page.wait_for('!document.querySelector(".fb-learn-row.learning")', 2)
        page.screenshot(work / 'pistons.png')
        page.function_key(1)
        nummer(page, '014')
        codes = sorted(b['preset_num'] for b in get_json(port, '/test/preset_bindings')['bindings'])
        assert codes == [4, 7], codes
        print('OK lijst in de instellingen; nummer blijft na terugkeer', work, flush=True)
    finally:
        if win32event.WaitForSingleObject(process, 0) != win32con.WAIT_OBJECT_0:
            win32process.TerminateProcess(process, 0)
            win32event.WaitForSingleObject(process, 10000)


if __name__ == '__main__':
    main()
