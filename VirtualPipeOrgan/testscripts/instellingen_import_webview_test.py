"""Echte app op een verborgen Windows-bureaublad: geïmporteerde instellingen gelden meteen en blijven bewaard.

Eigen testprofiel; de bestandskeuze van Windows is nagebootst.
Gebruik: python testscripts/instellingen_import_webview_test.py --exe target/release/vpo-app.exe
"""
import argparse
import json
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
    parser.add_argument('--tegenproef', action='store_true', help='sla export en foutmelding over, om alleen het importeren op een oudere versie te toetsen')
    opties = parser.parse_args()
    exe = opties.exe.resolve(strict=True)
    work = Path(tempfile.mkdtemp(prefix='import-webview-')).resolve()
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

        page.evaluate("""window.inv = (c, a) => window.__TAURI_INTERNALS__.invoke(c, a || {});
            window.vraag = (naam, c, a) => { window[naam] = undefined; inv(c, a).then(r => { window[naam] = r ?? null; }, e => { window[naam] = 'FOUT ' + e; }); };
            window.klik = t => { const b = [...document.querySelectorAll('button')].find(b => b.textContent.trim() === t); b?.click(); return !!b; };
            window.gekozen = null; window.meldingen = []; window.geladen = 0; window.vragen = []; window.toch = false;
            window.alert = t => { window.meldingen.push(String(t)); };
            const echt = window.fetch.bind(window);
            window.fetch = async (url, opties) => {
              const naam = decodeURIComponent(String(url?.url || url)).split('/').pop();
              if (naam === 'plugin:dialog|open' || naam === 'plugin:dialog|save')
                return new Response(JSON.stringify(window.gekozen), { status: 200, headers: { 'content-type': 'application/json', 'tauri-response': 'ok' } });
              if (naam === 'plugin:dialog|message' || naam === 'plugin:dialog|confirm') {
                window.vragen.push(typeof opties?.body === 'string' ? opties.body : new TextDecoder().decode(opties?.body));
                const knop = JSON.parse(window.vragen.at(-1)).buttons?.OkCancelCustom;
                return new Response(JSON.stringify(naam.endsWith('confirm') ? window.toch : knop ? knop[window.toch ? 0 : 1] : window.toch ? 'Ok' : 'Cancel'),
                  { status: 200, headers: { 'content-type': 'application/json', 'tauri-response': 'ok' } });
              }
              const r = await echt(url, opties);
              if (naam === 'load_organ') window.geladen++;
              return r;
            }; 0""")
        page.evaluate('klik("Overslaan")')
        time.sleep(1.2)

        def antwoord(command, args='{}', seconden=5):
            page.evaluate(f'vraag("antwoord", "{command}", {args}); 0')
            page.wait_for('window.antwoord !== undefined', seconden)
            uitkomst = page.evaluate('window.antwoord')
            assert not str(uitkomst).startswith('FOUT'), (command, uitkomst)
            return uitkomst

        def kies(bestand, knop):
            page.evaluate(f'window.gekozen = {json.dumps(str(bestand))}; 0')
            assert page.evaluate(f'klik({json.dumps(knop)})'), 'knop niet gevonden: ' + knop

        organ = get_json(port, '/organ')
        division = organ['divisions'][0]
        organ_id = antwoord('get_organ_info')['id']
        hash_js = '(s => { let h = 0; for (const c of s) h = ((h << 5) - h + c.charCodeAt(0)) | 0; return Math.abs(h).toString(36); })'
        sleutel = lambda n: f'`jm-orgue-presets-${{{hash_js}({json.dumps(organ_id)})}}-m{n}`'
        combinatie = lambda naam: {'name': naam, 'stops': [division['stops'][0]['id']], 'couplers': []}

        # Eigen stand op deze pc: klavier op kanaal 3, eigen volgorde, combinaties op niveau 1 en 3.
        get_json(port, '/midi/mapping', {'division': division['name'], 'channel': 2})
        page.evaluate(f'localStorage.setItem({sleutel(1)}, JSON.stringify({{1: {json.dumps(combinatie("oud"))}}}))')
        page.evaluate(f'localStorage.setItem({sleutel(3)}, JSON.stringify({{1: {json.dumps(combinatie("oud"))}}}))')
        page.evaluate(f'localStorage.setItem("jm-orgue-stop-order-" + {json.dumps(organ_id)}, "{{}}")')
        page.function_key(2)
        page.evaluate('klik("Alles")')
        page.wait_for('[...document.querySelectorAll("button")].some(b => b.textContent.trim() === "Importeer instellingen...")', 6)

        # 1. De export bevat de stand van nu, ook als er nog niets was opgeslagen.
        export = work / 'export.json'
        if opties.tegenproef:
            antwoord('save_current_organ_settings', f'{{ presets: {{1: {json.dumps(combinatie("oud"))}}}, niveaus: {{3: {{1: {json.dumps(combinatie("oud"))}}}}} }}')
        kies(export, 'Exporteer instellingen...')
        eind = time.monotonic() + 8
        while not export.exists() and time.monotonic() < eind:
            time.sleep(.2)
        assert export.exists(), ('geen export', page.evaluate('window.meldingen.join()'))
        data = json.loads(export.read_text(encoding='utf8'))
        assert [m['channel'] for m in data['midi_mappings'] if m['division'] == division['name']] == [2], data['midi_mappings']
        assert data['presets']['1'] and data['preset_niveaus']['3']['1'], (data['presets'], data.get('preset_niveaus'))
        print('OK export bevat de actuele stand en alle geheugens', flush=True)

        # 2. Een verkeerd bestand geeft een melding en verandert niets.
        if not opties.tegenproef:
            kapot = work / 'kapot.json'
            kapot.write_text('geen json', encoding='utf8')
            kies(kapot, 'Importeer instellingen...')
            page.wait_for('window.meldingen.length === 1', 5)
            assert page.evaluate('window.geladen') == 0
            print('OK verkeerd bestand:', page.evaluate('window.meldingen[0]'), flush=True)

        # Een bestand van een ander orgel: eerst vragen. Annuleren verandert niets, toch importeren mag.
        if not opties.tegenproef:
            assert data['orgel']['naam'] and str(work) not in export.read_text(encoding='utf8').split('"presets"')[0], data['orgel']
            vreemd = work / 'vreemd.json'
            vreemd.write_text(json.dumps({**data, 'orgel': {'naam': 'Dorpskerk', 'bestand': 'dorp.organ'}, 'master_volume_db': -21.0}), encoding='utf8')
            kies(vreemd, 'Importeer instellingen...')
            page.wait_for('window.vragen.length === 1', 5)
            assert 'Dorpskerk' in page.evaluate('window.vragen[0]'), page.evaluate('window.vragen[0]')
            time.sleep(1.5)
            assert page.evaluate('window.geladen') == 0 and antwoord('get_organ_settings')['master_volume_db'] != -21.0
            page.evaluate('window.toch = true; 0')
            kies(vreemd, 'Importeer instellingen...')
            page.wait_for('window.geladen === 1', 15)
            time.sleep(2)
            assert antwoord('get_organ_settings')['master_volume_db'] == -21.0
            page.evaluate('window.toch = false; window.geladen = 0; 0')
            page.function_key(2)
            page.evaluate('klik("Alles")')
            page.wait_for('[...document.querySelectorAll("button")].some(b => b.textContent.trim() === "Importeer instellingen...")', 6)
            print('OK bestand van een ander orgel: waarschuwing, annuleren en toch importeren', flush=True)

        # 3. Importeren: alles geldt meteen, en de volgende opslag laat het staan.
        volgorde = [s['id'] for s in division['stops']][::-1]
        data.update(master_volume_db=-13.0, pitch_offset_cents=12.0, presets={}, preset_niveaus={'2': {'4': combinatie('nieuw')}},
                    temperament={'name': 'Vreemde stemming', 'custom_cents': [float(n) for n in range(12)], 'fine_tune_cents': 3.0, 'a4_hz': 440.0, 'retune': True})
        for m in data['midi_mappings']:
            m['channel'] = 6
        data['remote_layout'] = {**(data.get('remote_layout') or {}), 'custom_stop_order': {division['name']: volgorde}}
        vlaggen = antwoord('get_orgel_vlaggen')
        assert vlaggen['windwerk_van_set'] is True
        data.pop('windwerk_van_set')  # een bestand van een oudere versie
        nieuw = work / 'nieuw.json'
        nieuw.write_text(json.dumps(data), encoding='utf8')
        kies(nieuw, 'Importeer instellingen...')
        time.sleep(4)  # ook de uitgestelde opslag van de oude stand krijgt zo zijn kans
        assert page.evaluate('window.meldingen.length') == (0 if opties.tegenproef else 1), page.evaluate('window.meldingen.join()')
        page.wait_for('![...document.querySelectorAll(".loading-overlay")].length', 20)

        def controleer(wanneer):
            s = antwoord('get_organ_settings')
            gemeten = {'volume': s['master_volume_db'], 'toonhoogte': s['pitch_offset_cents'], 'stemming': s['temperament']['name'],
                       'kanaal': [m['channel'] for m in s['midi_mappings'] if m['division'] == division['name']],
                       'niveau 1': s['presets'], 'niveau 2': list(s.get('preset_niveaus', {}).get('2', {})),
                       'niveau 3': s.get('preset_niveaus', {}).get('3', {}),
                       'volgorde': s['remote_layout']['custom_stop_order'].get(division['name']) if s['remote_layout'] else None}
            verwacht = {'volume': -13.0, 'toonhoogte': 12.0, 'stemming': 'Vreemde stemming', 'kanaal': [6], 'niveau 1': {}, 'niveau 2': ['4'],
                        'niveau 3': {}, 'volgorde': volgorde}
            fout = {k: (gemeten[k], v) for k, v in verwacht.items() if gemeten[k] != v}
            assert not fout, f'{wanneer}: (gemeten, verwacht) {fout}'

        lees = f'(k => JSON.parse(localStorage.getItem(k) || "{{}}"))'
        antwoord('save_current_organ_settings', f'{{ presets: {lees}({sleutel(1)}), niveaus: {{ 2: {lees}({sleutel(2)}), 3: {lees}({sleutel(3)}) }} }}')
        controleer('na opslaan')
        live = antwoord('get_midi_mappings')
        assert [m['channel'] for m in live if m['division'] == division['name']] == [6], live
        assert page.evaluate('window.geladen') == 1
        assert page.evaluate('window.vragen.length') == (0 if opties.tegenproef else 2), 'onnodige vraag bij het eigen orgel'
        assert antwoord('get_orgel_vlaggen') == vlaggen, 'een ontbrekend vinkje is omgezet'
        page.function_key(2)
        page.wait_for('document.querySelector(".temperament-select")?.selectedOptions[0]?.textContent.trim() === "Vreemde stemming"', 6)
        page.wait_for('[...document.querySelectorAll(".swell-config-value")].some(e => e.textContent.trim().replace("+", "") === "12 ct")', 6)
        assert list((work / 'profile').glob('organ_library.json.voor-migratie-*.bak')), 'geen reservekopie'
        print('OK import geldt meteen, blijft na opslaan staan en er is een reservekopie', flush=True)

        # 4. Daarna bewaart de app gewone wijzigingen weer.
        get_json(port, '/midi/mapping', {'division': division['name'], 'channel': 9})
        antwoord('save_current_organ_settings', '{ presets: {}, niveaus: {} }')
        s = antwoord('get_organ_settings')
        assert [m['channel'] for m in s['midi_mappings'] if m['division'] == division['name']] == [9]
        print('OK opslaan werkt weer na de herlaad', flush=True)
        page.screenshot(work / 'eind.png')
        print('KLAAR', work)
    finally:
        if win32event.WaitForSingleObject(process, 0) != win32con.WAIT_OBJECT_0:
            win32process.TerminateProcess(process, 0)
            win32event.WaitForSingleObject(process, 10000)


if __name__ == '__main__':
    main()
