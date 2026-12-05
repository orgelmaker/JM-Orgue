"""Nagalm inkorten meten in een draaiende JM-Orgue zonder venster.

Maakt een eigen proeforgel waarvan de loslaat-opname vijf seconden nagalm bevat (gesynthetiseerd, geen
commerciële samples), start een app met een tijdelijk profiel en meet in de opname hoe lang een losgelaten
toon nog klinkt bij verschillende instellingen. Controleert ook de opslag per orgel na een herstart.

Gebruik:  python uitklank_background_test.py --exe <pad naar vpo-app.exe> [--output <map>]
Vereist ffmpeg en numpy.
"""
import argparse
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import numpy as np

from console_texture_background_test import Child
from maak_codm_koppeltest import schrijf_wav
from organ_project_background_test import organ_text

RATE = 48000
NAGALM_S = 5.0          # de opname zakt in deze tijd 60 dB


def maak_orgel(map_, naam):
    map_.mkdir(parents=True, exist_ok=True)
    hz, houd, staart = 440.0, 2.0, NAGALM_S
    samples = []
    for i in range(int((houd + staart) * RATE)):
        t = i / RATE
        sterkte = 0.5 if t < houd else 0.5 * 10 ** (-3.0 * (t - houd) / staart)
        samples.append(sterkte * math.sin(2 * math.pi * hz * t))
    lus = (int(0.5 * RATE), int(0.5 * RATE) + int(RATE / hz) * 440 - 1)     # hele perioden: geen lustik
    schrijf_wav(str(map_ / 'pijp.wav'), samples, 69, [lus], [int(houd * RATE)])
    pad = map_ / f'{naam}.organ'
    pad.write_bytes(organ_text(naam, ['Prestant 8'], ['pijp.wav']))
    return pad


def pcm(pad):
    raw = subprocess.run(['ffmpeg', '-v', 'quiet', '-i', str(pad), '-ac', '1', '-ar', str(RATE), '-f', 's16le', '-'],
                         capture_output=True).stdout
    return np.frombuffer(raw, np.int16).astype(float)


def klinkduur(x, drempel=0.01):
    """Seconden waarin het signaal sterker is dan `drempel` maal de piek (−40 dB), van eerste tot laatste keer."""
    n = RATE // 50
    blokken = np.sqrt(np.mean(x[:len(x) // n * n].reshape(-1, n) ** 2, axis=1))
    luid = np.flatnonzero(blokken > blokken.max() * drempel)
    return (luid[-1] - luid[0] + 1) * n / RATE if len(luid) else 0.0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='uitklank-', dir=args.output)).resolve()
    print(f'Testmap: {work}', flush=True)
    orgel_a = maak_orgel(work / 'orgel-a', 'Galm A')
    orgel_b = maak_orgel(work / 'orgel-b', 'Galm B')
    profiel = work / 'profiel'
    profiel.mkdir()
    uitkomst = {'status': 'bezig', 'exe': str(exe), 'controles': [], 'metingen': {}}
    fouten = []

    def ok(voorwaarde, tekst):
        uitkomst['controles'].append({'ok': bool(voorwaarde), 'tekst': tekst})
        print(('OK   ' if voorwaarde else 'FOUT ') + tekst, flush=True)
        if not voorwaarde:
            fouten.append(tekst)

    app = Child(exe, profiel, work / 'app-1.log')
    try:
        post = lambda route, body=None: app.api(route, {} if body is None else body)

        def laad(pad):
            app.api('/load_organ', {'path': pad.as_posix()}, timeout=600)
            time.sleep(2.5)
            post('/motor', {'on': True})
            org = app.api('/organ')
            post('/midi/mapping', {'division': org['divisions'][0]['name'], 'channel': 0})
            post('/stops/set', {'ids': [s['id'] for d in org['divisions'] for s in d['stops']]})
            time.sleep(0.5)
            return org

        def toets(aan):
            app.api(f'/midi/inject?note=69&channel=0&velocity=100&on={1 if aan else 0}', {})

        def meet(ms, houd=0.8):
            """Naklinktijd in seconden na het loslaten, bij uitklanklengte `ms` (0 = uit)."""
            ok(post('/uitklank', {'ms': ms})['ms'] == ms, f'instelling {ms} ms aangenomen')
            post('/record/start')
            time.sleep(0.3)
            t0 = time.perf_counter()
            toets(True)
            time.sleep(houd)
            toets(False)
            gehouden = time.perf_counter() - t0
            time.sleep(NAGALM_S + 0.8 if ms == 0 else ms / 1000 + 1.2)
            x = pcm(post('/record/stop')['path'])
            time.sleep(0.5)
            return round(klinkduur(x) - gehouden, 2)

        laad(orgel_a)
        ok(app.api('/uitklank')['ms'] == 0, 'een nieuw orgel begint met nagalm inkorten uit')
        vol = meet(0)
        # −40 dB wordt bij 5 s nagalm na 3,3 s bereikt.
        ok(3.0 <= vol <= 3.7, f'uit: de opname klinkt voluit na ({vol} s tot −40 dB, verwacht ongeveer 3,3 s)')
        duren = {0: vol}
        for ms in (2000, 1000, 500, 200):
            duren[ms] = meet(ms)
            ok(0.35 * ms / 1000 <= duren[ms] <= ms / 1000 + 0.12,
               f'{ms} ms: de toon is binnen de ingestelde tijd weg ({duren[ms]} s tot −40 dB)')
        ok(duren[2000] > duren[1000] > duren[500] > duren[200], f'korter instellen geeft korter naklinken: {duren}')
        uitkomst['metingen']['naklinktijd_s'] = {str(k): v for k, v in duren.items()}
        opnieuw = meet(0)
        ok(abs(opnieuw - vol) <= 0.15, f'weer uit: de opname klinkt weer voluit ({opnieuw} s, eerder {vol} s)')
        ok(post('/uitklank', {'ms': 50})['ms'] == 200 and post('/uitklank', {'ms': 99999})['ms'] == 8000,
           'waarden buiten het bereik worden begrensd op 200 en 8000 ms')

        # Opslag per orgel, na een herstart.
        post('/uitklank', {'ms': 1500})
        post('/settings/save')
        laad(orgel_b)
        ok(app.api('/uitklank')['ms'] == 0, 'een ander orgel neemt de instelling niet over')
        post('/uitklank', {'ms': 700})
        post('/settings/save')
        app.stop()
        app = Child(exe, profiel, work / 'app-2.log')
        post = lambda route, body=None: app.api(route, {} if body is None else body)
        laad(orgel_a)
        a = app.api('/uitklank')['ms']
        laad(orgel_b)
        b = app.api('/uitklank')['ms']
        ok((a, b) == (1500, 700), f'na herstart heeft elk orgel zijn eigen instelling terug (A {a} ms, B {b} ms)')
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
