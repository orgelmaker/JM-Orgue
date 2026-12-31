"""Echte app op een verborgen Windows-bureaublad: inleren blokkeert niets, klankkeuzes en setzergeheugens blijven bewaard.

Eigen testprofiel, eigen MIDI-injectie; er is geen echte speeltafel of muis bij nodig.
Gebruik: python testscripts/inleren_bewaren_webview_test.py --exe target/release/vpo-app.exe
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
    work = Path(tempfile.mkdtemp(prefix='inleren-webview-')).resolve()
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

        division = get_json(port, '/organ')['divisions'][0]['name']
        get_json(port, '/midi/mapping', {'division': division, 'channel': 0})
        page.evaluate("""window.inv = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a || {});
            window.vraag = (naam, c, a) => { window[naam] = undefined; inv(c, a).then(r => { window[naam] = r; }, e => { window[naam] = 'FOUT ' + e; }); };
            window.klik = (t, bron) => [...(bron || document).querySelectorAll('button')].find(b => b.textContent.trim() === t)?.click();
            // Er is geen echt klavier: de app denkt van wel.
            window.opdrachten = [];
            const echt = window.fetch.bind(window);
            window.fetch = async (url, opties) => {
              const naam = decodeURIComponent(String(url?.url || url)).split('/').pop();
              window.opdrachten.push(naam);
              const r = await echt(url, opties);
              if (naam !== 'get_status') return r;
              const status = await r.json();
              return new Response(JSON.stringify({ ...status, midi_connected: true }), { status: r.status, headers: r.headers });
            }; 0""")
        page.evaluate('klik("Overslaan")')
        time.sleep(1.2)  # de statusregel wordt elke seconde ververst

        def antwoord(naam, command, args='{}', seconden=5):
            page.evaluate(f'vraag("{naam}", "{command}", {args}); 0')
            page.wait_for(f'window.{naam} !== undefined', seconden)
            return page.evaluate(f'window.{naam}')

        def toets(noot, aan, kanaal=0):
            get_json(port, f'/midi/inject?note={noot}&channel={kanaal}&on={aan}', {})

        def klinkt(noot):
            toets(noot, 1)
            time.sleep(.3)
            vast = [h[1] for h in get_json(port, '/held_notes')['held']]
            toets(noot, 0)
            return noot in vast

        # 1. Kanaal inleren bij Noteren zet de vensters niet stil.
        page.evaluate('vraag("kanaal", "notation_learn_midi_channel"); 0')
        time.sleep(.3)
        begin = time.monotonic()
        antwoord('status', 'get_status', seconden=1)
        assert time.monotonic() - begin < 1
        assert page.evaluate('window.kanaal === undefined')
        toets(60, 1, 5); toets(60, 0, 5)
        page.wait_for('window.kanaal === 5')
        print('OK app blijft reageren tijdens kanaal inleren', flush=True)

        # 2. Klavier inleren annuleren: de volgende toets klinkt meteen weer.
        assert klinkt(60)
        page.function_key(2)
        page.evaluate('klik("Alles")')
        page.wait_for('!!document.querySelector(".midi-transpose")', 6)
        page.evaluate('document.querySelector(".midi-mapping-controls .midi-learn-btn").click()')
        page.wait_for('!!document.querySelector(".kb-learn-modal")')
        time.sleep(.5)
        assert not klinkt(61), 'proef onjuist: er werd niet ingeleerd'
        time.sleep(.8)
        page.evaluate('klik("Annuleren", document.querySelector(".kb-learn-modal"))')
        time.sleep(.6)
        assert klinkt(62), 'na annuleren blijft het klavier stom'
        print('OK annuleren geeft het klavier meteen terug', flush=True)

        # 6. Dezelfde regelaar twee keer inleren laat de knop niet hangen.
        for keer in (1, 2):
            antwoord('leer', 'misc_cc_learn', "{doel: 'background_gain'}")
            assert antwoord('bezig', 'misc_cc_learn_actief') is True
            for waarde in (10, 60):
                get_json(port, f'/midi/inject?cc=20&value={waarde}&channel=3', {})
            time.sleep(.2)
            assert antwoord('bezig', 'misc_cc_learn_actief') is False
        print('OK opnieuw inleren van dezelfde regelaar eindigt', flush=True)

        # 5. Toonhoogte, stemming en galm staan binnen een paar tellen bij het orgel.
        page.evaluate("""(() => { const zet = (el, v, soort) => { el.value = v; el.dispatchEvent(new Event(soort, {bubbles: true})); };
            zet([...document.querySelectorAll('input[type=range]')].find(e => e.closest('.swell-config-row')?.querySelector('.swell-config-value')?.textContent.trim().endsWith(' ct')), 7, 'input');
            const s = document.querySelector('.temperament-select'); s.selectedIndex = 3; s.dispatchEvent(new Event('change', {bubbles: true})); })()""")
        time.sleep(2.5)
        s = antwoord('inst', 'get_organ_settings')
        assert s['pitch_offset_cents'] == 7, s['pitch_offset_cents']
        assert s['temperament'] and s['temperament']['retune'], s['temperament']
        print('OK stemming en toonhoogte meteen bewaard:', s['temperament']['name'], flush=True)

        # 4. Een ander venster wijzigt galm en stemming: dit venster toont het, en zet de galm niet opnieuw.
        page.evaluate("""window.opdrachten = [];
            inv('get_organ_info').then(o => inv('plugin:event|emit', { event: 'jm-orgue:klank-gewijzigd', payload: { bron: 'ander', organ: o.id,
              galm: { reverbType: 'convolution', reverbPreset: -1, reverbRt60: 3, reverbPreDelay: 20, reverbDamping: 40, reverbRoomSize: 70, reverb: 63, reverbIrPath: null, reverbIrLoaded: false, reverbIrName: '' },
              stemming: { name: 'Proefstemming', nameDutch: 'Proefstemming', category: 'custom', cents: Array(12).fill(1) }, customCents: Array(12).fill(1), fineTune: 4, pitchOffsetCents: -9 } })); 0""")
        page.wait_for('[...document.querySelectorAll(".slider-value")].some(e => e.textContent.trim().startsWith("63"))')
        page.wait_for('document.querySelector(".temperament-select").selectedOptions[0]?.textContent === "Proefstemming"')
        page.wait_for('[...document.querySelectorAll(".swell-config-value")].some(e => e.textContent.trim() === "-9 ct")')
        time.sleep(.5)
        opdrachten = page.evaluate('window.opdrachten.join()').split(',')
        assert 'get_status' in opdrachten, 'proef onjuist: opdrachten niet gezien'
        assert not [o for o in opdrachten if 'reverb' in o or 'set_temperament' in o or 'impulse' in o], opdrachten
        print('OK wijziging uit een ander venster overgenomen zonder echo', flush=True)

        # 3. Geheugenniveau 3: bewaard bij het orgel, en terug nadat de browseropslag leeg is.
        page.function_key(1)
        page.wait_for('!!document.querySelector(".setzer-display")', 6)
        stop = get_json(port, '/organ')['divisions'][0]['stops'][0]['id']
        get_json(port, '/stops/set', {'ids': [stop]})
        page.evaluate('document.querySelectorAll(".memory-btn")[2].click()')
        time.sleep(.3)
        page.evaluate('document.querySelector(".set-btn").click()')
        page.wait_for('!!document.querySelector(".set-btn.active")')
        page.evaluate('document.querySelectorAll(".digit-btn")[5].click()')
        time.sleep(2.5)
        s = antwoord('inst', 'get_organ_settings')
        assert '5' in s['preset_niveaus']['3'], s.get('preset_niveaus')
        page.evaluate('Object.keys(localStorage).filter(k => k.startsWith("jm-orgue-presets-")).forEach(k => localStorage.removeItem(k))')
        page.evaluate("""inv('get_organ_info').then(o => inv('plugin:event|emit', { event: 'jm-orgue:load-organ', payload: { kind: 'organ', path: o.id } })); 0""")
        page.wait_for('Object.keys(localStorage).some(k => /^jm-orgue-presets-.*-m3$/.test(k) && JSON.parse(localStorage[k])[5])', 20)
        print('OK geheugenniveau 3 staat bij het orgel en komt terug met een lege browseropslag', flush=True)
        page.screenshot(work / 'eind.png')
        print('KLAAR', work)
    finally:
        if win32event.WaitForSingleObject(process, 0) != win32con.WAIT_OBJECT_0:
            win32process.TerminateProcess(process, 0)
            win32event.WaitForSingleObject(process, 10000)


if __name__ == '__main__':
    main()
