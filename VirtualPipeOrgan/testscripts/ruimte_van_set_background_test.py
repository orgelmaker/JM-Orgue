"""Ruimtelijke galm en schakelgeluiden van de set (JM-ACOUSTICS.json) meten in een draaiende JM-Orgue zonder venster.

Maakt een proeforgel met twee klavieren, een koppel, een tremulant en een vierkanaals impulsrespons die alleen uit
losse echo's bestaat. Zo is in de opname te zien welke route, welk kanaal en welke looptijd klinkt. Meet daarnaast de
klikken, de terugval bij onvolledige gegevens en of er na een orgelwissel niets achterblijft.

Gebruik:  python ruimte_van_set_background_test.py --exe <pad naar vpo-app.exe> [--output <map>]
Vereist ffmpeg en numpy.
"""
import argparse
import json
from pathlib import Path
import struct
import subprocess
import tempfile
import time

import numpy as np

from console_texture_background_test import Child
from eigen_koppel_background_test import RATE
from natuurlijke_uitklank_background_test import golf

TOON = {'I': 440.0, 'II': 660.0}
KLIK = {'koppel_aan': 1500.0, 'koppel_uit': 1900.0, 'trem_aan': 2300.0, 'trem_uit': 2700.0, 'trem_lus': 3300.0}
ECHO = {'LL': .5, 'LR': 1.0, 'RL': 1.5, 'RR': 2.0}


def impuls(pad):
    n = int(2.2 * RATE)
    x = np.zeros((n, 4), '<f4')
    for k, rol in enumerate(ECHO):
        x[int(ECHO[rol] * RATE), k] = .5
    data = x.tobytes()
    fmt = struct.pack('<HHIIHH', 3, 4, RATE, RATE * 16, 16, 32)
    pad.write_bytes(b'RIFF' + struct.pack('<I', 36 + len(data)) + b'WAVEfmt ' + struct.pack('<I', 16) + fmt
                    + b'data' + struct.pack('<I', len(data)) + data)


def orgel(map_, naam, wijzig=None, json_erbij=True):
    regels = ['[Organ]', f'ChurchName={naam}', 'HasPedals=N', 'NumberOfManuals=2', 'NumberOfWindchestGroups=2',
              'NumberOfRanks=2', 'NumberOfEnclosures=0', 'NumberOfTremulants=0']
    for m, (letter, hz) in enumerate(TOON.items(), 1):
        t = np.arange(RATE * 4) / RATE
        if not (map_ / f'{letter}.wav').exists():
            golf(map_ / f'{letter}.wav', 9000 * np.minimum(1, t / .01) * np.sin(2 * np.pi * hz * t))
        regels += [f'[WindchestGroup{m:03}]', f'Name={letter}', 'NumberOfEnclosures=0', 'NumberOfTremulants=0',
                   f'[Manual{m:03}]', f'Name=Klavier {letter}', 'NumberOfLogicalKeys=1', 'NumberOfAccessibleKeys=1',
                   'FirstAccessibleKeyMIDINoteNumber=69', 'NumberOfStops=1', f'NumberOfCouplers={2 - m}',
                   'NumberOfDivisionals=0', 'NumberOfTremulants=0', f'Stop001={m:03}'] + (['Coupler001=001'] if m == 1 else []) + [
                   f'[Stop{m:03}]', f'Name=Proef {letter} 8', 'NumberOfRanks=1', f'Rank001={m:03}',
                   'FirstAccessiblePipeLogicalKeyNumber=1', 'NumberOfAccessiblePipes=1',
                   f'[Rank{m:03}]', f'Name=Proef {letter} 8', f'WindchestGroup={m}', 'FirstMidiNoteNumber=69',
                   'NumberOfLogicalPipes=1', 'Percussive=N', 'HarmonicNumber=8', 'AmplitudeLevel=50', f'Pipe001={letter}.wav']
    regels += ['[Coupler001]', 'Name=II aan I', 'UnisonOff=N', 'DestinationManual=2', 'DestinationKeyshift=0',
               'CoupleToSubsequentUnisonIntermanualCouplers=N', 'CoupleToSubsequentUpwardIntermanualCouplers=N',
               'CoupleToSubsequentDownwardIntermanualCouplers=N', 'CoupleToSubsequentUpwardIntramanualCouplers=N',
               'CoupleToSubsequentDownwardIntramanualCouplers=N']
    if json_erbij:
        regels += ['[JMOrgueAcoustics]', 'Format=jm-orgue.acoustics', 'SchemaVersion=1', f'ConfigurationFile={naam}.json', 'Activation=ExportOnly']
        for k, hz in KLIK.items():
            t = np.arange(int(RATE * (1.0 if k == 'trem_lus' else .3))) / RATE
            golf(map_ / f'{k}.wav', 9000 * np.sin(2 * np.pi * hz * t))
        impuls(map_ / 'ir.wav')
        ingang = lambda g, gain, l=0, r=0: {'audio_group_id': g, 'gain': gain, 'delay_left_ms': l, 'delay_right_ms': r}
        c = {
            'format': 'jm-orgue.acoustics', 'schema_version': 1,
            'ranks': [{'id': f'R{m}', 'name': g, 'audio_group_id': g} for m, g in ((1, 'I'), (2, 'II'))],
            'audio_groups': [{'id': 'I', 'name': 'I'}, {'id': 'II', 'name': 'II'}],
            'impulse_responses': [{'id': 'IR', 'name': 'Ruimte', 'path': 'ir.wav', 'source_gain_db': 0.0,
                                   'wav': {'channels': 4, 'sample_rate_hz': RATE, 'frames': int(2.2 * RATE), 'channel_roles': 'LL,LR,RL,RR'}}],
            'mix_groups': [{'id': 'D', 'name': 'Droog', 'route': 'dry', 'inputs': []},
                           {'id': 'F', 'name': 'Voor', 'route': 'front', 'route_gain': 1.0, 'impulse_response_id': 'IR', 'inputs': [ingang('I', 1.0)]},
                           {'id': 'R', 'name': 'Achter', 'route': 'rear', 'route_gain': .5, 'impulse_response_id': 'IR', 'inputs': [ingang('II', 1.0, 100, 100)]}],
            'sound_assets': [{'id': k, 'name': k, 'path': f'{k}.wav', 'loop_regions_inclusive': [[0, RATE - 1]] if k == 'trem_lus' else []} for k in KLIK],
            'sound_switches': [
                {'id': 'K', 'name': 'Koppel', 'target': {'kind': 'coupler', 'section': 'Coupler001'}, 'on_sound_ids': ['koppel_aan'], 'off_sound_ids': ['koppel_uit']},
                {'id': 'T', 'name': 'Tremulant', 'target': {'kind': 'tremulant', 'section': 'Manual002'}, 'on_sound_ids': ['trem_aan', 'trem_lus'], 'off_sound_ids': ['trem_uit']}],
            'pipe_bindings': [{'stop_section': f'Stop{m:03}', 'logical_pipe': 1, 'source_rank_id': f'R{m}'} for m in (1, 2)],
        }
        if wijzig:
            wijzig(c)
        (map_ / f'{naam}.json').write_text(json.dumps(c), encoding='utf-8')
    pad = map_ / f'{naam}.organ'
    pad.write_text('\n'.join(regels) + '\n', encoding='utf-8')
    return pad


def stereo(pad):
    raw = subprocess.run(['ffmpeg', '-v', 'quiet', '-i', str(pad), '-ac', '2', '-ar', str(RATE), '-f', 's16le', '-'], capture_output=True).stdout
    return np.frombuffer(raw, np.int16).astype(float).reshape(-1, 2).T


def sterkte(x, hz, ms=40.0):
    n = int(RATE * ms / 1000)
    return np.abs(np.convolve(x * np.exp(-2j * np.pi * hz * np.arange(len(x)) / RATE), np.ones(n) / n, mode='same')) * 2


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='ruimte-', dir=args.output)).resolve()
    print(f'Testmap: {work}', flush=True)
    goed = orgel(work, 'Ruimte')
    onbekend = orgel(work, 'Onbevestigd', lambda c: c['impulse_responses'][0]['wav'].update(channel_roles='unverified'))
    gewoon = orgel(work, 'Gewoon', json_erbij=False)
    (work / 'profiel').mkdir()
    logpad = work / 'profiel' / 'jm-orgue.log'
    app = Child(args.exe.resolve(strict=True), work / 'profiel', work / 'app.log')
    fouten = []

    def ok(waar, tekst):
        print(('OK   ' if waar else 'FOUT ') + tekst, flush=True)
        if not waar:
            fouten.append(tekst)

    def laad(pad, **vlaggen):
        app.api('/orgel_vlaggen', {'path': str(pad), **vlaggen})
        app.api('/load_organ', {'path': str(pad)}, timeout=60)
        time.sleep(1)
        app.api('/settings/master?db=-9', {})
        app.api('/settings/wind?enabled=0', {})
        app.api('/reverb', {'mix': 0.0})
        organ = app.api('/organ')
        app.api('/stops/set', {'ids': [s['id'] for d in organ['divisions'] for s in d['stops']]})
        for i, d in enumerate(organ['divisions']):
            app.api('/midi/mapping', {'division': d['name'], 'channel': i})
        time.sleep(.3)

    def opname(doe, na):
        app.api('/record/start', {})
        time.sleep(.2)
        doe()
        time.sleep(na)
        return stereo(app.api('/record/stop', {})['path'])

    def noot(kanaal, mix, na=2.6):
        app.api('/reverb', {'mix': mix})
        time.sleep(.2)

        def speel():
            app.api(f'/midi/inject?note=69&channel={kanaal}&velocity=100&on=1', {})
            time.sleep(.2)
            app.api(f'/midi/inject?note=69&channel={kanaal}&velocity=100&on=0', {})
        x = opname(speel, na)
        hz = list(TOON.values())[kanaal]
        e = np.array([sterkte(k, hz) for k in x])
        begin = int(np.flatnonzero(e.max(0) > e.max() * .5)[0])
        # Per echotijd de sterkte links en rechts, tegenover de droge toon.
        plek = lambda t: e[:, begin + int((t + .1) * RATE)] / e.max()
        return e, begin, plek

    try:
        aan = dict(ruimte_van_set=True, schakelgeluiden_van_set=True)
        laad(goed, ruimte_van_set=False)
        droog, _, _ = noot(0, 0.0)
        laad(goed, **aan)
        e, _, plek = noot(0, 0.0)
        ok(abs(e.max() / droog.max() - 1) < .02 and plek(ECHO['LL']).max() < .02, 'galm 0%: alleen de opname, even sterk als zonder ruimte')
        e, _, plek = noot(0, 1.0)
        tabel = {rol: plek(t).round(3).tolist() for rol, t in ECHO.items()}
        print('     klavier I :', tabel)
        doel = {'LL': (.5, 0), 'LR': (0, .5), 'RL': (.5, 0), 'RR': (0, .5)}
        ok(all(np.allclose(plek(ECHO[r]), doel[r], atol=.06) for r in ECHO), 'klavier I: elk kanaal van de ruimte klinkt op zijn tijd aan de goede kant')
        _, _, plek = noot(1, 1.0)
        print('     klavier II:', {rol: plek(t + .1).round(3).tolist() for rol, t in ECHO.items()})
        ok(all(np.allclose(plek(ECHO[r] + .1), np.array(doel[r]) / 2, atol=.04) for r in ECHO), 'klavier II: achterste route op half niveau en 100 ms later')
        app.api('/swell', {'index': 1, 'gain': 0.0})
        time.sleep(.5)
        e, _, plek = noot(1, 1.0)
        verhouding = plek(ECHO['LL'] + .1)[0]
        ok(e.max() < droog.max() * .3 and abs(verhouding - .25) < .06, f'zwelkast dicht: opname en galm samen zachter (galm {verhouding:.2f} van de toon)')
        app.api('/swell', {'index': 1, 'gain': 1.0})
        # Terug naar 0% midden in de staart, dan weer open: de oude staart mag niet terugkomen.
        app.api('/midi/inject?note=69&channel=0&velocity=100&on=1', {})
        time.sleep(.2)
        app.api('/midi/inject?note=69&channel=0&velocity=100&on=0', {})
        app.api('/reverb', {'mix': 0.0})
        time.sleep(.15)
        app.api('/reverb', {'mix': 1.0})
        x = opname(lambda: None, 2.3)
        ok(max(sterkte(k, 440.0).max() for k in x) < droog.max() * .02, 'galm uit en weer aan: de oude staart is gewist')
        app.api('/reverb', {'mix': 0.0})

        def klikken(doe, na=.7):
            x = opname(doe, na).mean(0)
            return {k: float(sterkte(x, hz).max()) for k, hz in KLIK.items()}

        def alleen(m, *namen):
            return all((v > 300) == (k in namen) for k, v in m.items())
        schakel = lambda: app.api('/couplers/real_coupler_1/toggle', {})
        trem = lambda a: app.api(f'/tremulant?division=Klavier%20II&active={a}', {})
        ok(alleen(klikken(schakel), 'koppel_aan'), 'koppel aan: de aanklik')
        ok(alleen(klikken(schakel), 'koppel_uit'), 'koppel uit: de uitklik')
        ok(alleen(klikken(lambda: app.api('/couplers/set', {'ids': ['real_coupler_1']}))), 'combinatie oproepen: geen klik, net als bij registers')
        app.api('/couplers/set', {'ids': []})
        ok(alleen(klikken(lambda: trem(1)), 'trem_aan', 'trem_lus'), 'tremulant aan: klik en doorlopend geluid')
        ok(alleen(klikken(lambda: trem(1)), 'trem_lus'), 'nog eens aan: geen tweede klik')
        ok('trem_uit' in [k for k, v in klikken(lambda: trem(0)).items() if v > 300], 'tremulant uit: de uitklik')
        time.sleep(.5)
        ok(alleen(klikken(lambda: None)), 'daarna is het doorlopende geluid stil')
        laad(goed, ruimte_van_set=False)
        ok(alleen(klikken(lambda: (schakel(), trem(1)))), 'instelling uit: geen schakelgeluiden')

        laad(goed, **aan)
        app.api('/reverb', {'mix': 1.0})
        laad(gewoon, **aan)
        e, _, plek = noot(1, 0.0)
        ok(abs(e.max() / droog.max() - 1) < .05 and plek(ECHO['LL']).max() < .02, 'ander orgel erna: gewone klank, geen resten')
        ok(alleen(klikken(schakel)), 'ander orgel erna: geen klikken van het vorige')
        laad(onbekend, **aan)
        _, _, plek = noot(0, 0.0)
        ok(plek(ECHO['LL']).max() < .02, 'onbevestigde kanaalvolgorde: gewone klank')
        e, begin, _ = noot(0, 1.0)
        ok(e[:, begin + int(.3 * RATE)].max() > e.max() * .02, 'onbevestigde kanaalvolgorde: de gewone galm blijft werken')
        log = logpad.read_text(encoding='utf-8', errors='replace')
        ok('kanaalvolgorde van de impulsrespons is niet opgegeven' in log, 'de reden staat in het logboek')
    finally:
        app.stop()
    if fouten:
        raise SystemExit(f'{len(fouten)} controles mislukt')
    print('Klaar: alles in orde')


if __name__ == '__main__':
    main()
