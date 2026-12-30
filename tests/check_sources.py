"""Opt-in online regression. Query one native release per plugin and check its URL.

Example: LSM_BIN=target/release/lsm python3 tests/check_sources.py --fresh --links
Does not install tools. The optional --links check needs curl on PATH.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

ROOT=Path(__file__).resolve().parents[1]
BIN=os.environ.get('LSM_BIN','lsm')
SAMPLES=json.loads((ROOT/'docs/plugin-checks.json').read_text(encoding='utf-8'))

def check_link(url):
    cmd=['curl','-sSL','--proto','=https','--max-time','45','-o',os.devnull,'-w','%{http_code}']
    for flags in (['--head'],['--range','0-16','--max-filesize','2048']):
        response=subprocess.run(cmd+flags+[url],capture_output=True,text=True,timeout=50)
        if response.returncode==0 and response.stdout in ('200','206'):
            return int(response.stdout)
    raise ValueError('HTTP '+response.stdout+' '+response.stderr[:100])

def run(sample):
    name=sample['id']
    try:
        args=[BIN,'search',name,'--target',sample['platform'],'--range','0,0','--json']
        if options.fresh:
            args.append('-n')
        result=subprocess.run(args,capture_output=True,text=True,timeout=180)
        if result.returncode:
            raise ValueError(result.stderr.strip())
        item=json.loads(result.stdout)[0]
        if not item.get('version') or not item['url'].startswith('https://'):
            raise ValueError('expected a version and an HTTPS URL')
        status=check_link(item['url']) if options.links else 'not checked'
        return dict(id=name,platform=sample['platform'],version=item['version'],url=item['url'],http_status=status)
    except (KeyError,IndexError,ValueError,OSError,subprocess.TimeoutExpired) as error:
        return dict(id=name,error=str(error))

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--fresh',action='store_true')
    parser.add_argument('--links',action='store_true')
    options=parser.parse_args()
    with ThreadPoolExecutor(max_workers=3) as workers:
        records=list(workers.map(run,SAMPLES))
    print(json.dumps(records,ensure_ascii=False,indent=2))
    failed=[row['id'] for row in records if 'error' in row]
    print(f'{len(records)-len(failed)}/{len(records)} queried. Failed: {failed}',file=sys.stderr)
    sys.exit(int(bool(failed) or len(records)!=83))
