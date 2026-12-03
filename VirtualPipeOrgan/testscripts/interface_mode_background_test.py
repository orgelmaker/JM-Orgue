"""Verify interface preferences with independent, windowless JM-Orgue processes."""
import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import tempfile

from console_texture_background_test import Child
from organ_project_background_test import fixtures, stop_map


MODE = '/settings/interface_mode'
NORMAL = {'mode': 'normal', 'show_upgrade_hint': False}
PRO = {'mode': 'pro', 'show_upgrade_hint': False}
UPGRADED = {'mode': 'pro', 'show_upgrade_hint': True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--output', type=Path,
                        help='Parent directory for a fresh test run and its JSON result')
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    assert exe.is_file() and exe.name.lower() in ('vpo-app.exe', 'vpo-app')
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='interface-mode-', dir=args.output)).resolve()
    print(f'Test directory: {work}', flush=True)
    result = {'status': 'running', 'executable': str(exe), 'checks': [], 'processes': []}

    @contextmanager
    def run(profile):
        profile.mkdir(exist_ok=True)
        log = work / f'child-{len(result["processes"]) + 1}.log'
        child = Child(exe, profile, log)
        result['processes'].append({'pid': child.process.pid, 'profile': profile.name})
        try:
            yield child
        finally:
            child.stop()

    def check(name):
        result['checks'].append(name)
        print('OK', name, flush=True)

    fresh, upgraded, other = (work / name for name in ('fresh', 'upgraded', 'other'))
    try:
        with run(fresh) as child:
            assert child.api(MODE) == NORMAL
            check('fresh profile starts in Normal, without the upgrade hint')
            child.api(MODE, {'mode': 'bad'}, expected=400)
            assert child.api(MODE) == NORMAL
            check('invalid mode is rejected without changing the saved selection')
            lock_path = fresh / 'interface_mode.lock'
            lock_path.unlink()
            lock_path.mkdir()
            try:
                child.api(MODE, {'mode': 'pro'}, expected=500)
                assert child.api(MODE) == NORMAL
            finally:
                lock_path.rmdir()
            check('failed write leaves the previous durable selection intact')

            first, second, _ = fixtures(work / 'organs')
            child.load(first)
            organ = child.api('/organ')
            routing = child.api('/division_channels')['divisions']
            division = routing[0]['name']
            child.api('/division_channels', {
                'expected_organ_id': str(second), 'division': division, 'channels': [1],
            }, expected=409)
            assert child.api('/division_channels')['divisions'] == routing
            two_pairs = [0, 1, 2, 3]
            child.api('/division_channels', {
                'expected_organ_id': organ['id'], 'division': division, 'channels': two_pairs,
            })
            assert child.api('/division_channels')['divisions'][0]['channels'] == two_pairs
            check('stale organ identity rejects routing edits while the matching organ accepts its edit')
            stop_id = next(iter(stop_map(organ).values()))['id']
            drawn = child.api('/stops/set', {'ids': [stop_id]})
            assert stop_id in drawn['drawn_stops']
            midi = child.api('/midi/mapping')
            child.api('/midi/record/start', {})
            assert child.api(MODE, {'mode': 'pro'}) == PRO
            assert child.api('/organ')['id'] == organ['id']
            assert child.api('/stops/drawn') == drawn
            assert child.api('/midi/mapping') == midi
            assert child.api('/midi/record/status')['recording']
            child.api('/midi/record/stop', {})
            check('changing mode preserves the loaded organ, drawn stop, MIDI mapping and recording')
            child.api('/settings/save', {})
            child.load(second)
            assert child.api(MODE) == PRO
            check('selected mode also applies to a second organ in the same folder')
        with run(fresh) as child:
            assert child.api(MODE) == PRO
            check('Pro is retained after terminating and restarting the app')
            child.load(first)
            saved_routing = child.api('/settings/organ')['division_output_pairs']
            assert next(item for item in saved_routing if item['division'] == division)['channels'] == two_pairs
            check('two stereo pairs on one manual remain in its saved settings after a process restart')
            assert child.api(MODE, {'mode': 'normal'}) == NORMAL
            assert child.api(MODE + '/dismiss_hint', {}) == NORMAL
        with run(fresh) as child:
            assert child.api(MODE) == NORMAL
            check('Normal survives a second restart and a delayed hint dismissal')
        upgraded.mkdir()
        # A previous installation writes audio_config.json even when no organ
        # has been installed. Use actual preferences from the first child.
        old_audio = (fresh / 'audio_config.json').read_bytes()
        (upgraded / 'audio_config.json').write_bytes(old_audio)
        with run(upgraded) as child:
            assert child.api(MODE) == UPGRADED
            assert child.api(MODE) == UPGRADED
            check('existing configuration opens in Pro and reads do not consume its hint')
            assert child.api(MODE + '/dismiss_hint', {}) == PRO
        with run(upgraded) as child:
            assert child.api(MODE) == PRO
            check('upgrade notice remains acknowledged after process restart')
        with run(other) as child:
            assert child.api(MODE) == NORMAL
            assert child.api(MODE, {'mode': 'pro'}) == PRO
        with run(fresh) as child:
            assert child.api(MODE) == NORMAL
            check('independent user profiles can retain different modes')
        result['status'] = 'passed'
    except BaseException as error:
        result['status'] = 'failed'
        result['error'] = repr(error)
        raise
    finally:
        (work / 'result.json').write_text(json.dumps(result, indent=2), encoding='utf-8')


if __name__ == '__main__':
    main()
