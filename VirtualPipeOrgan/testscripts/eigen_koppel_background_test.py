"""Eigen koppels (vrij interval en pizzicato) meten in een draaiende JM-Orgue zonder venster.

Start een eigen app met een tijdelijk profiel, maakt het CODM-proeforgel (twee orgeldefinities in één
map, elk klavier met een eigen harmonische) en meet in de opname wat er klinkt en hoe lang.

Gebruik:  python eigen_koppel_background_test.py --exe <pad naar vpo-app.exe> [--output <map>]
Vereist ffmpeg en numpy.
"""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

import numpy as np

from console_texture_background_test import Child
from organ_project_background_test import fixtures, project_for

RATE = 48000
HARM = {'Ped': 3, 'Gt': 5, 'Sw': 7}
KANAAL = {'Pedal': 0, 'Great': 1, 'Swell': 2}


def freq(noot):
    return 440.0 * 2 ** ((noot - 69) / 12.0)


def pcm(pad):
    raw = subprocess.run(['ffmpeg', '-v', 'quiet', '-i', str(pad), '-ac', '1', '-ar', str(RATE), '-f', 's16le', '-'],
                         capture_output=True).stdout
    return np.frombuffer(raw, np.int16).astype(float)


def omhullende(x, hz, venster_ms=8.0):
    """Sterkte van één frequentie in de tijd (complexe demodulatie, voortschrijdend gemiddelde)."""
    t = np.arange(len(x)) / RATE
    n = int(RATE * venster_ms / 1000)
    return np.abs(np.convolve(x * np.exp(-2j * np.pi * hz * t), np.ones(n) / n, mode='same')) * 2


def sterkte(x, werk, noot):
    """Grootste sterkte van de kenmerkende harmonische van `werk` op `noot` (smal venster: buren tellen niet mee)."""
    return float(omhullende(x, HARM[werk] * freq(noot), 25.0).max())


def zwijgt(x, werk, noot, bron_werk, bron_noot):
    """Klinkt `werk` op `noot` niet, vergeleken met de toon die er zeker wel is?"""
    return sterkte(x, werk, noot) < 0.2 * sterkte(x, bron_werk, bron_noot)


def tonen(x, werk, noot, drempel=0.35, venster_ms=8.0):
    """Lijst van (begin_ms, duur_ms) waarin de kenmerkende harmonische van `werk` op `noot` klinkt."""
    e = omhullende(x, HARM[werk] * freq(noot), venster_ms)
    top = e.max()
    if top < 150:      # niets hoorbaars (16-bits schaal)
        return []
    aan = e > top * drempel
    randen = np.flatnonzero(np.diff(aan.astype(int)))
    grenzen = ([0] if aan[0] else []) + list(randen + 1) + ([len(aan)] if aan[-1] else [])
    stukken = [(a * 1000 / RATE, (b - a) * 1000 / RATE) for a, b in zip(grenzen[::2], grenzen[1::2])]
    return [(round(a), round(d)) for a, d in stukken if d >= 12]


def klinkende_noten(x, werk):
    """Welke noten van `werk` klinken in het hele signaal? Smalle piektoets per kenmerkende harmonische,
    zodat een harmonische van een ander klavier die er vlak naast ligt niet meetelt."""
    n = len(x) * 4
    sp = np.abs(np.fft.rfft(x * np.hanning(len(x)), n))
    fr = np.fft.rfftfreq(n, 1 / RATE)
    stap = fr[1]
    uit = []
    for noot in range(36, 97):
        f = HARM[werk] * freq(noot)
        if f > 5500:
            continue
        i = int(round(f / stap))
        marge = max(2, int(1.5 / stap))
        piek = sp[i - marge:i + marge + 1].max()
        vloer = np.median(sp[(fr > f - 60) & (fr < f + 60)]) + 1e-9
        if piek / vloer > 60 and piek > sp.max() * 0.02:
            uit.append(noot)
    return uit


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='eigen-koppel-', dir=args.output)).resolve()
    print(f'Testmap: {work}', flush=True)
    hier = Path(__file__).resolve().parent
    subprocess.run([sys.executable, str(hier / 'maak_codm_koppeltest.py'), str(work / 'orgel')], check=True, capture_output=True)
    orgel_a = work / 'orgel' / 'OrganDefinitions' / 'Koppel.CustomOrgan_Hauptwerk_xml'
    orgel_b = work / 'orgel' / 'OrganDefinitions' / 'Schakel.CustomOrgan_Hauptwerk_xml'
    profiel = work / 'profiel'
    profiel.mkdir()
    uitkomst = {'status': 'bezig', 'exe': str(exe), 'controles': [], 'metingen': {}}
    fouten = []

    def ok(voorwaarde, tekst):
        uitkomst['controles'].append({'ok': bool(voorwaarde), 'tekst': tekst})
        print(('OK   ' if voorwaarde else 'FOUT ') + tekst, flush=True)
        if not voorwaarde:
            fouten.append(tekst)

    def start(nummer):
        return Child(exe, profiel, work / f'app-{nummer}.log')

    app = start(1)
    try:
        post = lambda route, body=None: app.api(route, {} if body is None else body)

        def laad(pad):
            app.api('/load_organ', {'path': str(pad).replace('\\', '/')}, timeout=600)
            time.sleep(2.5)
            post('/motor', {'on': True})
            time.sleep(0.8)
            for werk, kanaal in KANAAL.items():
                post('/midi/mapping', {'division': werk, 'channel': kanaal})
            return app.api('/organ')

        def toets(werk, noot, aan=True):
            app.api(f'/midi/inject?note={noot}&channel={KANAAL[werk]}&velocity=100&on={1 if aan else 0}', {})

        def stil(max_s=10):
            t0 = time.time()
            while time.time() - t0 < max_s:
                if app.api('/status')['voice_count'] == 0:
                    return True
                time.sleep(0.2)
            return False

        def bewaar(naam, bron, doel, afstand, pizzicato=False, puls=100, nummer=0):
            return post('/eigen_koppels/bewaar', {'nummer': nummer, 'name': naam, 'source_division': bron,
                                                 'destination_division': doel, 'keyshift': afstand,
                                                 'pizzicato': pizzicato, 'pulse_ms': puls})

        def opname(handeling, na=0.9):
            """Neemt op terwijl `handeling()` de toetsen bedient; geeft het signaal terug."""
            post('/record/start')
            time.sleep(0.25)
            handeling()
            time.sleep(na)
            pad = post('/record/stop')['path']
            return pcm(pad)

        org = laad(orgel_a)
        registers = {s['name']: s['id'] for d in org['divisions'] for s in d['stops']}
        werken = [d['name'] for d in org['divisions']]
        ok({'Pedal', 'Great', 'Swell'} <= set(werken), f'proeforgel geladen met werken {werken}')
        basis_koppels = {c['id'] for c in org['couplers']}

        def opnieuw(koppels):
            post('/panic')
            time.sleep(0.6)
            post('/stops/set', {'ids': list(registers.values())})
            post('/couplers/set', {'ids': koppels})
            time.sleep(0.3)

        # ---------------------------------------------------------------- 1. interval, aangehouden
        k = bewaar('Proef', 'Great', 'Swell', 7)
        eigen_id, nummer = k['id'], k['koppel']['nummer']
        org = app.api('/organ')
        dto = next(c for c in org['couplers'] if c['id'] == eigen_id)
        ok(dto['coupler_type'] == 'eigen' and dto['pitch_offset'] == 7 and basis_koppels < {c['id'] for c in org['couplers']},
           f'eigen koppel staat in de koppellijst naast de bestaande ({eigen_id}, actiecode {dto["midi_action_code"]})')
        actiecode = dto['midi_action_code']

        def aangehouden(afstand, bron_noot, verwacht_doel, titel):
            bewaar('Proef', 'Great', 'Swell', afstand, nummer=nummer)
            opnieuw([eigen_id])
            def speel():
                toets('Great', bron_noot)
                time.sleep(0.7)
                toets('Great', bron_noot, False)
            x = opname(speel)
            eigen = tonen(x, 'Gt', bron_noot, venster_ms=25.0)
            mee = klinkende_noten(x, 'Sw')
            ok(len(eigen) == 1 and mee == ([verwacht_doel] if verwacht_doel else []),
               f'{titel}: Great {bron_noot} klinkt, Swell klinkt op {mee or "niets"}')
            if mee:
                duur = max(d for _, d in tonen(x, 'Sw', mee[0], venster_ms=25.0))
                ok(600 <= duur <= 900, f'{titel}: de gekoppelde toon klinkt zolang de toets vastgehouden is ({duur} ms bij 700 ms)')
            ok(stil(), f'{titel}: na loslaten blijft niets hangen')

        aangehouden(0, 60, 60, 'afstand 0')
        aangehouden(7, 60, 67, 'afstand +7')
        aangehouden(-7, 60, 53, 'afstand -7')
        aangehouden(25, 48, 73, 'afstand +25')
        aangehouden(-7, 38, None, 'onderrand (38 - 7 bestaat niet)')
        aangehouden(25, 90, None, 'bovenrand (90 + 25 bestaat niet)')

        # ---------------------------------------------------------------- 2. pizzicato: duur
        duren = {}
        for puls in (50, 100, 250):
            bewaar('Proef', 'Great', 'Swell', 0, True, puls, nummer)
            opnieuw([eigen_id])
            def speel():
                toets('Great', 60)
                time.sleep(0.8)
                toets('Great', 60, False)
            x = opname(speel)
            sw, gt = tonen(x, 'Sw', 60), tonen(x, 'Gt', 60)
            duren[puls] = sw[0][1] if len(sw) == 1 else None
            ok(len(sw) == 1 and len(gt) == 1 and gt[0][1] >= 650,
               f'pizzicato {puls} ms: één kort accent op Swell ({sw}), Great klinkt door ({gt[0][1] if gt else 0} ms)')
            ok(stil(), f'pizzicato {puls} ms: niets blijft hangen')
        uitkomst['metingen']['pulsduur_ms'] = duren
        if all(duren.values()):
            ok(abs((duren[100] - duren[50]) - 50) <= 15 and abs((duren[250] - duren[100]) - 150) <= 15,
               f'pulsduur volgt de instelling: 50/100/250 ms geeft {duren[50]}/{duren[100]}/{duren[250]} ms hoorbaar')
            ok(all(p <= duren[p] <= p + 120 for p in duren), 'de hoorbare duur is de puls plus de uitklank van de pijp')

        # eerder loslaten
        bewaar('Proef', 'Great', 'Swell', 0, True, 250, nummer)
        opnieuw([eigen_id])
        def kort():
            toets('Great', 60)
            time.sleep(0.07)
            toets('Great', 60, False)
        x = opname(kort)
        sw = tonen(x, 'Sw', 60)
        ok(len(sw) == 1 and duren.get(250) and sw[0][1] < duren[250] - 80,
           f'eerder loslaten kort de puls in: {sw[0][1] if sw else None} ms in plaats van {duren.get(250)} ms')
        ok(stil(), 'eerder loslaten: niets blijft hangen')

        # akkoord waarvan de tonen na elkaar inzetten
        bewaar('Proef', 'Great', 'Swell', 0, True, 100, nummer)
        opnieuw([eigen_id])
        def akkoord():
            toets('Great', 60)
            time.sleep(0.35)
            toets('Great', 64)
            time.sleep(0.6)
            toets('Great', 60, False)
            toets('Great', 64, False)
        x = opname(akkoord)
        a, b = tonen(x, 'Sw', 60), tonen(x, 'Sw', 64)
        ok(len(a) == 1 and len(b) == 1 and 250 <= b[0][0] - a[0][0] <= 480 and abs(a[0][1] - b[0][1]) <= 20,
           f'akkoord na elkaar: elke toets krijgt een eigen puls die afzonderlijk eindigt ({a} en {b})')

        # pizzicato met interval
        bewaar('Proef', 'Great', 'Swell', 7, True, 100, nummer)
        opnieuw([eigen_id])
        def kwint():
            toets('Great', 60)
            time.sleep(0.6)
            toets('Great', 60, False)
        x = opname(kwint)
        ok(len(tonen(x, 'Sw', 67)) == 1 and zwijgt(x, 'Sw', 60, 'Gt', 60) and tonen(x, 'Gt', 60)[0][1] >= 450,
           f'pizzicato +7: korte G op Swell ({tonen(x, "Sw", 67)}), de C op Great speelt door')

        # ---------------------------------------------------------------- 3. gedeelde pijp en herhaling
        bewaar('Proef', 'Great', 'Swell', 0, True, 100, nummer)
        opnieuw([eigen_id])
        def gedeeld():
            toets('Swell', 60)                    # de pijp klinkt rechtstreeks en blijft ingedrukt
            time.sleep(0.3)
            for _ in range(3):
                toets('Great', 60)
                time.sleep(0.2)
                toets('Great', 60, False)
                time.sleep(0.1)
            time.sleep(0.3)
            toets('Swell', 60, False)
        x = opname(gedeeld)
        sw = tonen(x, 'Sw', 60)
        ok(len(sw) == 1 and sw[0][1] >= 1300,
           f'gedeelde pijp: de rechtstreeks gespeelde toon loopt door tijdens drie pizzicato-aanslagen ({sw})')
        ok(stil(), 'gedeelde pijp: na loslaten blijft niets hangen')

        tweede = bewaar('Proef twee', 'Pedal', 'Swell', 0, True, 100)
        opnieuw([eigen_id, tweede['id']])
        def herhaling():
            toets('Pedal', 60)
            time.sleep(0.06)
            toets('Great', 60)                    # nieuwe aanslag op dezelfde pijp vóór het einde van de eerste
            time.sleep(0.6)
            toets('Pedal', 60, False)
            toets('Great', 60, False)
        x = opname(herhaling)
        sw = tonen(x, 'Sw', 60)
        enkel = duren.get(100) or 0
        ok(len(sw) == 1 and sw[0][1] >= enkel + 35,
           f'herhaling: het oude einde kapt de nieuwe aanslag niet af ({sw[0][1] if sw else None} ms tegen {enkel} ms voor één puls)')
        ok(stil(), 'herhaling: niets blijft hangen')
        post('/eigen_koppels/verwijder', {'nummer': tweede['koppel']['nummer']})

        # ---------------------------------------------------------------- 4. schakelen en opruimen
        opnieuw([])
        def inschakelen():
            toets('Great', 60)
            time.sleep(0.3)
            post('/couplers/set', {'ids': [eigen_id]})     # wipper aan bij een al ingedrukte toets
            time.sleep(0.4)
            toets('Great', 64)                              # pas een nieuwe aanslag geeft een accent
            time.sleep(0.4)
            toets('Great', 60, False)
            toets('Great', 64, False)
        x = opname(inschakelen)
        ok(zwijgt(x, 'Sw', 60, 'Gt', 60) and len(tonen(x, 'Sw', 64)) == 1,
           f'inschakelen bij een ingedrukte toets geeft geen accent; de volgende aanslag wel ({tonen(x, "Sw", 64)})')

        bewaar('Proef', 'Great', 'Swell', 0, True, 250, nummer)
        opnieuw([eigen_id])
        toets('Great', 60)
        time.sleep(0.05)
        post('/couplers/set', {'ids': []})                  # uitschakelen tijdens de puls
        time.sleep(0.5)
        toets('Great', 60, False)
        ok(stil(), 'uitschakelen tijdens een puls: niets blijft hangen')

        opnieuw([eigen_id])
        toets('Great', 60)
        time.sleep(0.05)
        post('/panic')                                      # paniek tijdens de puls
        ok(stil(), 'paniek tijdens een puls: alles stil')
        post('/settings/save')                              # orgel A bewaren vóór de wissel
        toets('Great', 62)
        time.sleep(0.05)
        org_b = laad(orgel_b)                               # orgelwissel tijdens de puls
        time.sleep(0.6)
        ok(app.api('/status')['voice_count'] == 0 and not app.api('/eigen_koppels')['koppels'],
           'ander orgel geladen tijdens een puls: geen stemmen, en het andere orgel heeft geen eigen koppels van het eerste')
        toets('Great', 62, False)

        # ---------------------------------------------------------------- 5. opslag per orgeldefinitie, identiteit
        b = bewaar('Fluit kort', 'Great', 'Swell', -5, True, 150)
        post('/settings/save')
        org = laad(orgel_a)
        a_lijst = app.api('/eigen_koppels')['koppels']
        ok(len(a_lijst) == 1 and a_lijst[0]['nummer'] == nummer, 'terug naar orgel A: zijn eigen koppel staat er nog')
        bewaar('Fluit kort', 'Great', 'Swell', 7, True, 100, nummer)        # hernoemen en andere waarden
        ander = bewaar('Kwint', 'Pedal', 'Great', 7)
        post('/eigen_koppels/verwijder', {'nummer': ander['koppel']['nummer']})   # een ánder koppel verwijderen
        dto = next(c for c in app.api('/organ')['couplers'] if c['id'] == eigen_id)
        ok(dto['name'] == 'Fluit kort' and dto['midi_action_code'] == actiecode and dto['pitch_offset'] == 7,
           'na hernoemen en het verwijderen van een ander koppel: zelfde id en zelfde actiecode')
        post('/couplers/set', {'ids': [eigen_id]})
        post('/settings/save')
        app.stop()

        app = start(2)                                      # herstart
        post = lambda route, body=None: app.api(route, {} if body is None else body)
        laad(orgel_b)
        lijst_b = app.api('/eigen_koppels')['koppels']
        laad(orgel_a)
        lijst_a = app.api('/eigen_koppels')['koppels']
        ok(len(lijst_b) == 1 and (lijst_b[0]['keyshift'], lijst_b[0]['pulse_ms']) == (-5, 150)
           and len(lijst_a) == 1 and (lijst_a[0]['keyshift'], lijst_a[0]['pulse_ms'], lijst_a[0]['nummer']) == (7, 100, nummer),
           f'na herstart: twee orgeldefinities in één map houden elk hun eigen "Fluit kort" (A {lijst_a}, B {lijst_b})')
        dto = next((c for c in app.api('/organ')['couplers'] if c['id'] == eigen_id), None)
        ok(dto is not None and dto['midi_action_code'] == actiecode and dto['puls_ms'] == 100,
           'na herstart: het koppel van A heeft dezelfde id en actiecode')
        weiger = app.api('/eigen_koppels/bewaar', {'nummer': 0, 'name': 'Fout', 'source_division': 'Great',
                                                   'destination_division': 'Bestaat niet', 'keyshift': 0}, expected=409)
        ok('werk' in json.dumps(weiger, ensure_ascii=False), 'een koppel naar een onbekend werk wordt geweigerd')

        # ---------------------------------------------------------------- 6. Orgelbouwer-project
        bron = work / 'project'
        a, b, _ = fixtures(bron)
        catalogi = [app.api('/project/source', {'path': str(p), 'package_root': None}) for p in (a, b)]
        project = project_for([a, b], catalogi)
        pad = bron / 'Hybride.jmorgan'
        app.api('/project/save', {'path': str(pad), 'project': project})
        app.api('/load_organ', {'path': pad.as_posix()}, timeout=600)
        time.sleep(2.5)
        org = app.api('/organ')
        standaard = [c['id'] for c in org['couplers']]
        ok(len(standaard) >= 1 and not app.api('/eigen_koppels')['koppels'],
           f'project zonder koppellijst heeft zijn standaardkoppels ({len(standaard)}) en nog geen eigen koppels')
        pk = bewaar('Fluit kort', 'Hoofdwerk', 'Zwelwerk', 7, True, 100)
        op_schijf = json.loads(pad.read_text(encoding='utf-8'))
        ok(op_schijf.get('custom_couplers') == [{'number': pk['koppel']['nummer'], 'name': 'Fluit kort', 'source_division_id': 1,
                                                 'destination_division_id': 2, 'keyshift': 7, 'pizzicato': True, 'pulse_ms': 100}],
           'het eigen koppel staat in het projectbestand, met de blijvende ID van elk werk')
        ok(op_schijf['couplers'] == [] and set(standaard) < {c['id'] for c in app.api('/organ')['couplers']},
           'de eerste eigen koppel vult de bestaande dispositie aan: de standaardkoppels blijven')
        ok(not Path(op_schijf['sources'][0]['path']).is_absolute(), 'de bronpaden in het project blijven relatief (verhuisbaar)')
        # De Orgelbouwer slaat het project op met een kopie zonder eigen koppels, en hernoemt een werk.
        project['divisions'][1]['name'] = 'Bovenwerk'
        app.api('/project/save', {'path': str(pad), 'project': project})
        app.api('/load_organ', {'path': pad.as_posix()}, timeout=600)
        time.sleep(2.5)
        lijst = app.api('/eigen_koppels')['koppels']
        ok(len(lijst) == 1 and lijst[0]['destination_division'] == 'Bovenwerk' and lijst[0]['nummer'] == pk['koppel']['nummer'],
           f'na opslaan uit de Orgelbouwer en hernoemen van het werk bestaat het koppel nog en wijst het naar het hernoemde werk ({lijst})')
        # Verhuizen: de hele projectmap naar een andere plek, met de bronsets erbij.
        verhuisd = work / 'verhuisd'
        shutil.copytree(bron, verhuisd)
        app.api('/load_organ', {'path': (verhuisd / 'Hybride.jmorgan').as_posix()}, timeout=600)
        time.sleep(2.5)
        lijst = app.api('/eigen_koppels')['koppels']
        dto = [c for c in app.api('/organ')['couplers'] if c['id'] == pk['id']]
        ok(len(lijst) == 1 and len(dto) == 1 and dto[0]['coupler_type'] == 'pizzicato' and dto[0]['pitch_offset'] == 7,
           'het project op een andere locatie brengt zijn eigen koppel mee, met dezelfde id')
        uitkomst['status'] = 'geslaagd' if not fouten else 'mislukt'
    except BaseException as fout:
        uitkomst['status'] = 'afgebroken'
        uitkomst['fout'] = repr(fout)
        raise
    finally:
        app.stop()
        (work / 'uitkomst.json').write_text(json.dumps(uitkomst, indent=2, ensure_ascii=False), encoding='utf-8')
        print(f'\n{len(uitkomst["controles"])} controles, {len(fouten)} mislukt. Verslag: {work / "uitkomst.json"}')
    sys.exit(1 if fouten else 0)


if __name__ == '__main__':
    main()
