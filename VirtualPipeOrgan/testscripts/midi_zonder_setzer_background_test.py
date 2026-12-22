"""MIDI-registers, -koppels en -pistons werken ook zonder zichtbare setzerbalk (headless kind, geen interface)."""
import argparse
import json
from pathlib import Path
import sys
import time

from console_texture_background_test import Child


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', required=True, type=Path)
    parser.add_argument('--work-dir', required=True, type=Path)
    parser.add_argument('--organ', required=True, type=Path, help='Een orgel of Orgelbouwer-project met minstens één register')
    args = parser.parse_args()
    work = args.work_dir.resolve()
    (work / 'profiel').mkdir(parents=True, exist_ok=True)
    child = Child(args.exe.resolve(), work / 'profiel', work / 'run.log')
    try:
        child.api('/load_organ', {'path': str(args.organ.resolve())}, timeout=300)
        organ = child.api('/organ')
        stop = next(s for d in organ['divisions'] for s in d['stops'])
        child.api('/test/preset_bindings', {'bindings': [
            {'preset_num': stop['midi_action_code'], 'trigger_type': 'note', 'note': 30, 'channel': 15},
            {'preset_num': 3, 'trigger_type': 'note', 'note': 31, 'channel': 15}]})
        def getrokken():
            return next(s for d in child.api('/organ')['divisions'] for s in d['stops'] if s['id'] == stop['id'])['drawn']
        assert not getrokken(), 'register begint afgezet'
        child.api('/midi/inject?note=30&channel=15&on=1', {})
        child.api('/midi/inject?note=30&channel=15&on=0', {})
        for _ in range(40):
            if getrokken():
                break
            time.sleep(0.05)
        assert getrokken(), 'register reageert niet op MIDI zonder setzerbalk'
        print('OK register zonder setzerbalk')
        # Een cijfer van de setzer doet niets zonder balk, en blijft ook niet in de wachtrij hangen.
        child.api('/midi/inject?note=31&channel=15&on=1', {})
        time.sleep(0.3)
        assert child.api('/test/preset_triggers')['triggers'] == [], 'een setzeractie bleef in de wachtrij'
        assert getrokken(), 'een setzeractie veranderde de registratie'
        print('OK setzeractie vervalt zonder balk')
    finally:
        child.stop()


if __name__ == '__main__':
    main()
