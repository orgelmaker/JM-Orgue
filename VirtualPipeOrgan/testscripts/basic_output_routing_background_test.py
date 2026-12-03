"""Verify per-division outputs with a real headless JM-Orgue backend and its production frontend."""
import argparse
from pathlib import Path
import subprocess
import tempfile

from console_texture_background_test import Child
from organ_project_background_test import make_wave, organ_text


def build_organ(directory):
    sample = directory / 'routing.wav'
    make_wave(sample, 44100, 220, True)
    definition = organ_text('Routing', ['Subbas', 'Prestant', 'Fluit'], [sample.name] * 3).decode()
    header, rest = definition.split('[Manual001]', 1)
    _, ranks = rest.split('[Stop001]', 1)
    header = header.replace('HasPedals=N', 'HasPedals=Y').replace('NumberOfManuals=1', 'NumberOfManuals=2')
    manuals = []
    for index, name in enumerate(('Pedaal', 'Manuaal', 'Positief')):
        manuals.extend([f'[Manual{index:03}]', f'Name={name}', 'NumberOfLogicalKeys=1',
                        'NumberOfAccessibleKeys=1', 'FirstAccessibleKeyMIDINoteNumber=69',
                        'NumberOfStops=1', 'NumberOfCouplers=0', 'NumberOfDivisionals=0',
                        'NumberOfTremulants=0', f'Stop001={index + 1:03}'])
    organ = directory / 'Routing.organ'
    organ.write_text(header + '\n'.join(manuals) + '\n[Stop001]' + ranks, encoding='utf-8')
    return organ


def channels(child):
    return {entry['name']: entry['channels'] for entry in child.api('/division_channels')['divisions']}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--exe', type=Path, required=True)
    parser.add_argument('--playwright', type=Path)
    parser.add_argument('--chrome', type=Path)
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    if args.output:
        args.output.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='basic-output-routing-', dir=args.output)).resolve()
    print(f'Test directory: {work}', flush=True)
    profile = work / 'profile'
    profile.mkdir()
    organ = build_organ(work)
    initial = {'Pedaal': [2, 4, 7], 'Manuaal': [0, 1], 'Positief': [5]}
    expected = {'Pedaal': [0], 'Manuaal': [0, 1, 2, 3], 'Positief': [5]}
    for attempt in (1, 2):
        child = Child(exe, profile, work / f'backend-{attempt}.log')
        try:
            child.load(organ)
            if attempt == 1:
                for division, selected in initial.items():
                    child.api('/division_channels', {'division': division, 'channels': selected})
                assert channels(child) == initial, channels(child)
                child.api('/settings/save', {})
            else:
                saved = child.api('/settings/organ')['division_output_pairs']
                assert {entry['division']: entry['channels'] for entry in saved} == expected, saved
                print('OK new native process read the three saved routes from disk', flush=True)
            script = Path(__file__).with_name('basic_output_routing_ui_test.mjs')
            command = ['node', str(script), '--port', str(child.port), '--pid', str(child.process.pid),
                       '--profile', str(profile), '--organ', str(organ), '--attempt', str(attempt)]
            for name in ('playwright', 'chrome'):
                if getattr(args, name):
                    command.extend(['--' + name, str(getattr(args, name).resolve(strict=True))])
            subprocess.run(command, check=True)
            assert channels(child) == expected, channels(child)
            saved = child.api('/settings/organ')['division_output_pairs']
            assert {entry['division']: entry['channels'] for entry in saved} == expected, saved
        finally:
            child.stop()


if __name__ == '__main__':
    main()
