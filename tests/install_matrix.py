"""Opt-in real downloads. Each group uses a private, disposable LSM_HOME.

Run with an unprivileged account in a disposable machine. Package binaries are
executed. On macOS the launch step has no network or writes outside the lab.
Use --only dotnet@10.0.405 garnet --keep to test Garnet with .NET 10.
Use --only node@22.14.0,20.19.0 to install both versions and return to 22.14.0.
Add --inventory to install the pair by import and verify an export/import round trip.
The java group starts with the JDK. Set TMPDIR on a volume with space for
both the Flutter archive and the unpacked SDK.
"""
import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
PREVIOUS = "bun clojure fd fzf github-cli lua miniconda ninja node python rustup zig".split()
GROUPS = {
    'small': 'agg asciinema deno gleam lazydocker lazygit neovim protoc redka ripgrep served tinymist tree-sitter typst-lsp typst-preview v-analyzer vhs wasmedge wasmer wasmtime zls',
    'medium': 'bazel cmake codon coursier crystal go goplus kubectl moonbit odin v',
    'java': 'jdk gradle groovy kotlin maven scala sdkmanager',
    'large': 'cangjie dotnet garnet julia llvm-mingw vscode flutter',
    'conda': 'erlang elixir clang gcc gxx nim perl php postgresql mongodb mysql typst thrift-compiler lfortran ruby pypy ffmpeg r rust',
    'linux': 'upx dlang',
    'windows': 'gsudo git-win cygwin msys2',
}
COMMANDS = {
    'asciinema':'acast --help','bazel':'bazel --version','cangjie':'cjc -v',
    'coursier':'cs version','cygwin':'setup-x86_64 --help','dlang':'dmd --version',
    'erlang':"erl -noshell -eval erlang:display(erlang:system_info(otp_release)),halt().",
    'flutter':'flutter --version --no-version-check','garnet':'GarnetServer --help',
    'gcc':'gcc --version','git-win':'git --version','go':'go version','goplus':'xgo version',
    'gxx':'g++ --version','jdk':'java -version','kotlin':'kotlinc -version',
    'kubectl':'kubectl version --client','llvm-mingw':'aarch64-w64-mingw32-clang --version',
    'maven':'mvn --version','mongodb':'mongod --version','moonbit':'moon version',
    'msys2':'msys2-installer --help','neovim':'nvim --version','odin':'odin version',
    'php':'php -v','postgresql':'psql --version','pypy':'pypy3 --version',
    'r':'R --version','redka':'redka --help','ripgrep':'rg --version',
    'rust':'rustc -V','scala':'scala -version','served':'serve-d --version',
    'thrift-compiler':'thrift --version','v':'v version','vscode':'code --version',
    'ffmpeg':'ffmpeg -version','github-cli':'gh --version','clojure':'clojure -Sdescribe',
    'lua':'lua -v','rustup':'rustup-init --version','zig':'zig version','miniconda':'conda --version',
}

@contextmanager
def launch_directories(name):
    """V checks for a fixed temp directory even when the command only prints a version."""
    created = None
    if sys.platform == 'darwin' and name in ('v-analyzer', 'v'):
        path = Path('/private/tmp') / f'v_{os.getuid()}'
        try:
            path.mkdir(mode=0o700)
        except FileExistsError:
            # Never grant sandbox writes to this path or remove a pre-existing directory.
            if path.is_symlink() or not path.is_dir() or path.stat().st_uid != os.getuid():
                raise RuntimeError('unexpected V temporary directory')
        else:
            created = path.stat()
    try:
        yield
    finally:
        if created is not None and path.exists() and os.path.samestat(created, path.lstat()):
            path.rmdir()

def run(args, env, work, timeout, launch=False):
    if sys.platform == 'darwin':
        base = str(work.parent.resolve())
        if any(c in base for c in '"\\\r\n'):
            raise ValueError('unsupported sandbox path')
        rules = ('(version 1)(allow default)(deny file-write*)'
                 f'(allow file-write* (subpath "{base}")(literal "/dev/null"))')
        if launch:
            rules += '(deny network*)'
        args = ['/usr/bin/sandbox-exec','-p',rules,*args]
    return subprocess.run(args,cwd=work,env=env,timeout=timeout,stdin=subprocess.DEVNULL,
                          stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,errors='replace')

def version_cycle(requested):
    """A pair requests a real A -> B -> A test in one private installation."""
    if ',' not in requested:
        return (requested or 'latest',)
    pair = requested.split(',')
    if len(pair) != 2 or pair[0] == pair[1] or any(v in ('', 'latest') for v in pair):
        raise ValueError('provide two distinct, explicit versions separated by a comma')
    return pair[0], pair[1], pair[0]

def sample(binary, base, name, requested, env, add, keep):
    home=base/'lsm'
    work=base/'work'
    target=platform.system().lower()+'-'+platform.machine().lower()
    record=dict(id=name,platform=target,requested=requested,installed=False,launched=False)
    def call(*args,timeout=720,launch=False):
        result=run([str(binary),*args],env,work,timeout,launch)
        if result.returncode:
            raise RuntimeError(f"{args[0]} exited {result.returncode}: "+(result.stderr or result.stdout)[-1300:])
        return result.stdout.strip()
    start=time.monotonic()
    try:
        if shutil.disk_usage(base).free < 1.5*(1<<30):
            raise RuntimeError('low disk space')
        if not keep and (home/'installed'/name).exists():
            listing=json.loads(call('local',name,'--json'))
            if listing:
                call('uninstall',name+'@all')
        call('use',name+'@'+requested,timeout=3600 if name=='flutter' else 720)
        v=call('local',name,'-c')
        if not v or requested not in (v,'latest'):
            raise RuntimeError('selection differs from installation')
        prefix=(home/'installed'/name/v).resolve()
        meta=json.loads((prefix/'.installed.json').read_text())
        payload=prefix if meta.get('layout') == 'flat' else prefix/'payload'
        if not payload.is_dir() or not any(p.name not in ('.installed.json', '.DS_Store', '__MACOSX')
                                           for p in payload.iterdir()):
            raise RuntimeError('empty installation')
        record.update(version=v,installed=True,verified=meta['verified'],sha256=meta.get('sha256'))
        if name in ('git-win','miniconda') and not (payload/'.ready').exists():
            call('setup',name)
        paths=json.loads(call('env','--json'))['PATH']
        cmd=(add or COMMANDS.get(name,name+' --version')).split()
        if os.name=='nt' and not add:
            if name=='clojure':
                cmd=['clojure','--version']
            elif name=='llvm-mingw':
                cmd=['clang','--version']
        if name=='sdkmanager' and not add:
            cmd.append('--sdk_root='+str(base/'home'/'android'))
        located=shutil.which(cmd[0],path=paths)
        if not located or not Path(located).resolve().is_relative_to(payload):
            options=[]
            for path in payload.rglob('*'):
                if path.is_file() and (os.access(path,os.X_OK) or path.suffix in ('.cmd','.exe','.bat')) and len(options)<32:
                    options.append(str(path.relative_to(payload)))
            raise RuntimeError('no managed '+cmd[0]+' in PATH: '+str(options))
        if os.name=='nt' and Path(located).suffix.lower() in ('.bat','.cmd'):
            cmd[0]=Path(located).name
        record.update(executable=str(Path(located).relative_to(payload)),command=cmd)
        with launch_directories(name):
            result=run([str(binary),'exec','--',*cmd],env,work,70,True)
        data=(result.stdout+'\n'+result.stderr).strip()
        record.update(exit_code=result.returncode,output=data[:460])
        if result.returncode:
            raise RuntimeError('launch failed: '+data[-640:])
        if name == 'asciinema' and ('unknown flag:' in data or 'Usage:' not in data):
            raise RuntimeError('acast did not display its help: '+data[-360:])
        record['launched']=True
    except (OSError,RuntimeError,ValueError,subprocess.SubprocessError) as ex:
        record['error']=str(ex)
    finally:
        if not keep and name not in ('jdk','erlang','go','node'):
            if record['installed']:
                try:
                    call('uninstall',name+'@all')
                    record['removed']=not prefix.exists()
                except RuntimeError as ex:
                    record['cleanup_error']=str(ex)
        record['seconds']=round(time.monotonic()-start,1)
    # Use the JSON-escaped form so Windows backslashes are also redacted.
    encoded=json.dumps(record)
    for location, token in ((base, '$LAB'), (Path.home(), '$HOME')):
        if location.parent != location:
            encoded=encoded.replace(json.dumps(str(location))[1:-1],token)
    return json.loads(encoded)

def inventory_cycle(binary, base, name, steps, env, command):
    """Import a previously absent pair, switch A/B/A, then recover A from B."""
    work = base / 'work'
    folder = base / 'lsm' / 'installed' / name
    a, b, _ = steps
    expected = [dict(id=name, version=v, selected=v == a, backend='plugin') for v in (a, b)]

    def call(*args):
        result = run([str(binary), *args], env, work, 3600)
        if result.returncode:
            raise RuntimeError(f'{args[0]} failed: ' + (result.stderr or result.stdout)[-500:])
        return result.stdout.strip()

    with tempfile.TemporaryDirectory(dir=work) as tmp:
        seed, exported, copy = (Path(tmp) / f'{file}.json' for file in ('seed', 'export', 'copy'))
        seed.write_text(json.dumps(dict(schema=1, tools=expected)), encoding='utf-8')
        if folder.exists() and any(folder.iterdir()):
            raise RuntimeError(f'{name} must start with no installed versions')
        call('import', str(seed), '--dry-run')
        if folder.exists() and any(folder.iterdir()):
            raise RuntimeError('preview installed a version')
        call('import', str(seed))
        if call('local', name, '-c') != a or not all((folder / v / '.installed.json').is_file()
                                                    for v in (a, b)):
            raise RuntimeError('initial import did not install and select the pair')
        records = [sample(binary, base, name, v, env, command, True) for v in steps]
        call('export', str(exported))
        rows = json.loads(exported.read_bytes())['tools']
        if [row for row in rows if row['id'] == name] not in (expected, expected[::-1]):
            raise RuntimeError('export did not preserve versions, backend and selection')
        call('use', f'{name}@{b}')
        call('import', str(exported), '--dry-run')
        if call('local', name, '-c') != b:
            raise RuntimeError('selection changed before import')
        call('import', str(exported))
        call('export', str(copy))
        if call('local', name, '-c') != a or copy.read_bytes() != exported.read_bytes():
            raise RuntimeError('selection or inventory changed after round trip')
        records[-1]['inventory_restored'] = True
        return records

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('group',choices=GROUPS)
    parser.add_argument('--bin',type=Path,default=Path(os.environ.get('LSM_BIN','target/release/lsm')))
    parser.add_argument('--only',nargs='+')
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--command')
    parser.add_argument('--keep',action='store_true')
    parser.add_argument('--inventory', action='store_true',
                        help='test manifest installation and restore with --only ID@A,B')
    args=parser.parse_args()
    catalog=json.loads((ROOT/'docs/plugin-checks.json').read_text(encoding='utf-8'))
    available={r['id'] for r in catalog}
    rest=[key for group in GROUPS.values() for key in group.split()]
    assert len(rest)==len(set(rest))==71 and available==set(PREVIOUS+rest)
    tools=args.only or GROUPS[args.group].split()
    # The current GarnetServer uses .NET 10 and cannot launch under .NET 11 alone.
    if args.group == 'large' and not args.only:
        tools[tools.index('dotnet')] = 'dotnet@10.0.405'
    binary=args.bin.resolve(strict=True)
    args.output.parent.mkdir(exist_ok=True,parents=True)
    failed=False
    with tempfile.TemporaryDirectory(prefix='lsm-run-') as tmp:
        base=Path(tmp).resolve()
        for d in ['lsm','work','home','tmp']:
            (base/d).mkdir()
        env={k:v for k,v in os.environ.items() if k.upper() in
             ('SYSTEMROOT','WINDIR','PROCESSOR_ARCHITECTURE','COMSPEC','PATHEXT','NUMBER_OF_PROCESSORS')}
        env.update(HOME=str(base/'home'),USERPROFILE=str(base/'home'),LSM_HOME=str(base/'lsm'),
                   TMPDIR=str(base/'tmp')+os.sep,TEMP=str(base/'tmp'),TMP=str(base/'tmp'),
                   LC_ALL='en_US.UTF-8',CI='1',TERM='dumb',DO_NOT_TRACK='1',FLUTTER_SUPPRESS_ANALYTICS='true',
                   DOTNET_CLI_TELEMETRY_OPTOUT='1',PATH=os.environ['PATH'] if os.name=='nt' else '/usr/bin:/bin:/usr/sbin:/sbin')
        env.update(XDG_CACHE_HOME=str(base/'home'/'.cache'),COURSIER_CACHE=str(base/'home'/'.coursier'),
                   SCALA_CLI_HOME=str(base/'home'/'.scala-cli'),
                   GRADLE_USER_HOME=str(base/'home'/'.gradle'),ANDROID_USER_HOME=str(base/'home'/'android'),
                   JAVA_TOOL_OPTIONS=f"-Duser.home={base/'home'} -Djava.io.tmpdir={base/'tmp'}")
        (base/'home'/'android').mkdir()
        if os.name=='nt':
            for key, name in [('APPDATA', 'Roaming'), ('LOCALAPPDATA', 'Local')]:
                location=base/'home'/'AppData'/name
                location.mkdir(parents=True)
                env[key]=str(location)
        for key in tools:
            name,_,version=key.partition('@')
            if name not in available:
                parser.error('unknown tool '+name)
            print('START',key,flush=True)
            try:
                steps=version_cycle(version)
                if args.inventory and len(steps) != 3:
                    parser.error('--inventory requires two explicit versions for every tool')
            except ValueError as exc:
                parser.error(str(exc))
            keep=args.keep or len(steps)>1 or (name=='dotnet' and 'garnet' in tools)
            if args.inventory:
                try:
                    records = inventory_cycle(binary, base, name, steps, env, args.command)
                except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
                    records = [dict(id=name, launched=False, inventory_restored=False,
                                    error=str(exc).replace(str(base), '$LAB'))]
            else:
                records = (sample(binary,base,name,step,env,args.command,keep) for step in steps)
            for index,r in enumerate(records,1):
                if len(steps)>1:
                    r.update(cycle=key,step=index)
                with args.output.open('a',encoding='utf-8') as log:
                    log.write(json.dumps(r,ensure_ascii=False)+'\n')
                passed=r['launched'] and r.get('removed', True) and 'cleanup_error' not in r
                failed |= not passed
                print('PASS' if passed else 'FAIL',name,r.get('version','-'),
                      (r.get('error') or r.get('cleanup_error') or '')[:190],flush=True)
            if args.group=='conda' and name not in ('erlang','elixir','gcc'):
                shutil.rmtree(base/'lsm/cache/packages',ignore_errors=True)
    return int(failed)
if __name__=='__main__':
    sys.exit(main())
