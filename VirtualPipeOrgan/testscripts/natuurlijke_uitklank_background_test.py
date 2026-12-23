"""Uitklank na korte noten en galm per projectbron meten in een draaiende JM-Orgue zonder venster.

Maakt een proeforgel met een loslaat-opname die precies 60 dB in 4 s daalt, speelt noten van verschillende duur en
meet in de opname hoe snel de galm daalt en hoe luid hij begint: met en zonder natuurlijke uitklank. Daarna een
Orgelbouwer-project met twee bronnen, waarvan er één zo droog mogelijk staat.

Gebruik:  python natuurlijke_uitklank_background_test.py --exe <pad naar vpo-app.exe> [--output <map>]
Vereist ffmpeg en numpy.
"""
import argparse
import io
import json
from pathlib import Path
import tempfile
import time
import wave

import numpy as np

from console_texture_background_test import Child
from eigen_koppel_background_test import pcm, omhullende, RATE
from organ_project_background_test import organ_text, project_for, write_fixture

T60 = 4.0


def golf(pad, x):
    uit = io.BytesIO()
    with wave.open(uit, 'wb') as w:
        w.setparams((1, 2, RATE, 0, 'NONE', 'not compressed'))
        w.writeframes(np.round(x).astype('<i2').tobytes())
    write_fixture(pad, uit.getvalue())


def orgel(map_, letter, hz):
    """Eén pijp (MIDI 69): zeven seconden toon en een loslaat-opname van T60 seconden."""
    t = np.arange(RATE * 7) / RATE
    golf(map_ / f'{letter}-toon.wav', 9000 * np.minimum(1, t / .02) * np.sin(2 * np.pi * hz * t))
    t = np.arange(int(RATE * T60)) / RATE
    golf(map_ / f'{letter}-los.wav', 9000 * 10 ** (-3 * t / T60) * np.sin(2 * np.pi * hz * t))
    tekst = organ_text(letter, ['Proef 8'], [f'{letter}-toon.wav']).decode()
    tekst += f'Pipe001LoadRelease=N\nPipe001ReleaseCount=1\nPipe001Release001={letter}-los.wav\n'
    pad = map_ / f'Bron {letter}.organ'
    write_fixture(pad, tekst.encode())
    return pad


def staart(x, hz):
    """(daling in dB/s, niveau in dB bij het begin) van de staart, vanaf 0,3 s na het loslaten."""
    e = omhullende(x, hz, 40.0)
    db = 20 * np.log10(e + 1e-3)
    los = np.flatnonzero(e > e.max() * .7)[-1]
    a, b = los + int(.3 * RATE), los + int(1.5 * RATE)
    helling, begin = np.polyfit(np.arange(b - a) / RATE, db[a:b], 1)
    return round(float(helling), 1), round(float(begin), 1), round(float(db[los + int(2.2 * RATE)]), 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='uitklank-', dir=args.output)).resolve()
    print(f'Testmap: {work}', flush=True)
    a, b = orgel(work, 'A', 440.0), orgel(work, 'B', 660.0)
    (work / 'profiel').mkdir()
    app = Child(args.exe.resolve(strict=True), work / 'profiel', work / 'app.log')
    fouten, uitkomst = [], {}

    def ok(goed, tekst):
        print(('OK   ' if goed else 'FOUT ') + tekst, flush=True)
        if not goed:
            fouten.append(tekst)

    def laad(pad, natuurlijk):
        # Zelfde notatie als de app zelf gebruikt, anders vindt de geforceerde vlag het orgel niet.
        app.api('/orgel_vlaggen', {'path': str(pad), 'natuurlijke_uitklank': natuurlijk})
        app.api('/load_organ', {'path': str(pad)}, timeout=120)
        time.sleep(1.2)
        app.api('/settings/master?db=-6', {})
        app.api('/reverb', {'mix': 0.0})
        app.api('/settings/wind?enabled=0', {})
        organ = app.api('/organ')
        app.api('/stops/set', {'ids': [s['id'] for d in organ['divisions'] for s in d['stops']]})
        for i, d in enumerate(organ['divisions']):
            app.api('/midi/mapping', {'division': d['name'], 'channel': i})
        time.sleep(.3)
        return organ

    def speel(ms, kanalen=(0,)):
        app.api('/record/start', {})
        time.sleep(.2)
        for aan in (1, 0):
            for k in kanalen:
                app.api(f'/midi/inject?note=69&channel={k}&velocity=100&on={aan}', {})
            if aan:
                time.sleep(ms / 1000)
        time.sleep(2.8)
        x = pcm(app.api('/record/stop', {})['path'])
        app.api('/panic', {})
        time.sleep(.3)
        return x

    try:
        for natuurlijk in (False, True):
            laad(a, natuurlijk)
            rij = {ms: staart(speel(ms), 440.0) for ms in (60, 120, 200, 320, 900)}
            uitkomst['natuurlijk' if natuurlijk else 'oud'] = rij
            for ms, (helling, begin, laat) in rij.items():
                print(f'     {"natuurlijk" if natuurlijk else "oud":10} {ms:4} ms: {helling:6.1f} dB/s, begin {begin:5.1f} dB, na 2,2 s {laat:6.1f} dB')
        nieuw, oud = uitkomst['natuurlijk'], uitkomst['oud']
        echt = -60 / T60
        ok(all(abs(h - echt) < 1.5 for h, _, _ in nieuw.values()), f'natuurlijk: elke nootduur daalt met de snelheid van de ruimte ({echt:.0f} dB/s)')
        ok(oud[60][0] < echt - 5, 'tegenproef: zonder de instelling valt de galm van een korte noot sneller weg')
        begin = [nieuw[ms][1] for ms in sorted(nieuw)]
        ok(all(x <= y + .5 for x, y in zip(begin, begin[1:])), 'natuurlijk: hoe korter de noot, hoe zachter de galm')
        ok(abs(nieuw[900][1] - oud[900][1]) < 1.0, 'een lange noot klinkt met en zonder de instelling gelijk')

        catalogi = [app.api('/project/source', {'path': str(p), 'package_root': None}) for p in (a, b)]
        project = project_for((a, b), catalogi)
        project['stops'] = [s for s in project['stops'] if s['id'] != 102]
        for bron in project['sources']:
            bron['tuning_policy'] = 'original'
        project['sources'][0]['tail_ms'] = 200
        pad = work / 'Droog en nat.jmorgan'
        app.api('/project/save', {'path': str(pad), 'project': project})
        laad(pad, False)
        x = speel(900, (0, 1))
        # 50 ms is een geheel aantal perioden van het toonverschil: de bronnen lekken niet in elkaars meting.
        droog, nat = (omhullende(x, hz, 50.0) for hz in (440.0, 660.0))
        los = np.flatnonzero(nat > nat.max() * .7)[-1]
        i = los + int(.6 * RATE)
        d, n = (20 * np.log10(e[i] / e.max() + 1e-6) for e in (droog, nat))
        uitkomst['project'] = {'droog': float(d), 'nat': float(n)}
        ok(d < -50 and n > -16, f'project: 0,6 s na het loslaten staat de droge bron op {d:.0f} dB, de andere op {n:.0f} dB')
    finally:
        app.stop()
        (work / 'uitkomst.json').write_text(json.dumps(uitkomst, indent=1), encoding='utf-8')
    if fouten:
        raise SystemExit(f'{len(fouten)} controles mislukt')
    print('Klaar: alles in orde')


if __name__ == '__main__':
    main()
