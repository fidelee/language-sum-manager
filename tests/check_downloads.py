"""Opt-in full downloads using lsm's Rust client. No SDK is installed.

Run python3 tests/check_downloads.py [flutter ...] --jobs 4 --threads 1.
Allow enough bandwidth for several GiB when testing the entire catalog.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def run(sample, binary, tests, threads):
    name = sample['id']
    with tempfile.TemporaryDirectory() as home:
        env = dict(os.environ, LSM_HOME=home, LSM_CHECK_ID=name,
                   LSM_CHECK_TARGET=sample['platform'])
        try:
            subprocess.run([binary, 'st', str(threads)], env=env, check=True,
                           capture_output=True, text=True)
            result = subprocess.run([tests, 'online_download', '--ignored', '--nocapture'],
                                    env=env, check=True, capture_output=True, text=True)
            row = next(line for line in result.stdout.splitlines() if line.startswith('LSM_RESULT '))
            return dict(json.loads(row.split(' ', 1)[1]), platform=sample['platform'], threads=threads)
        except subprocess.CalledProcessError as error:
            return dict(id=name, error=error.stderr.strip() or error.stdout.strip())
        except StopIteration:
            return dict(id=name, error='Missing download result')


def build(command):
    output = subprocess.check_output(['cargo', command, '--locked', '--message-format=json']
                                     + (['--no-run'] if command == 'test' else []), cwd=ROOT)
    return next(row['executable'] for row in map(json.loads, output.splitlines())
                if row.get('executable') and row['target']['name'] == 'lsm')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('ids', nargs='*')
    parser.add_argument('--jobs', type=int, default=4, choices=range(1, 17))
    parser.add_argument('--threads', type=int, default=1, choices=range(1, 17))
    args = parser.parse_args()
    samples = json.loads((ROOT / 'docs/plugin-checks.json').read_text(encoding='utf-8'))
    catalog = json.loads((ROOT / 'src/plugins/tools.json').read_text(encoding='utf-8'))
    if sorted(s['id'] for s in samples) != sorted(t['id'] for t in catalog):
        parser.error('Sample list does not match the catalog')
    if set(args.ids) - {s['id'] for s in samples}:
        parser.error('Unknown tool ID')
    binary, tests = build('build'), build('test')
    with ThreadPoolExecutor(args.jobs) as pool:
        futures = [pool.submit(run, s, binary, tests, args.threads)
                   for s in samples if not args.ids or s['id'] in args.ids]
        records = [f.result() for f in futures]
    print(json.dumps(records, indent=2, ensure_ascii=False))
    raise SystemExit(int(any('error' in r for r in records)))
