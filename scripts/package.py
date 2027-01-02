"""Create installable archives using only the Python standard library."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tarfile
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'dist'
CARGO = (ROOT / 'Cargo.toml').read_text()
VERSION = re.search(r'^version = "([^"]+)"', CARGO, re.M)[1]
TARGETS = [cpu + '-' + os_name for cpu in ('x86_64','aarch64')
           for os_name in ('apple-darwin','unknown-linux-gnu','pc-windows-msvc','pc-windows-gnullvm')]

def check_binary(path, target):
    """Check OS family and CPU without running a cross-compiled binary.

    MSVC and GNU LLVM both produce PE images. This check cannot identify the
    compiler or prove that all runtime dependencies will be available.
    """
    cpu, _, platform = target.partition('-')
    valid = False
    with path.open('rb') as stream:
        header = stream.read(64)
        if len(header) == 64 and platform == 'apple-darwin':
            # Thin little-endian Mach-O 64, MH_EXECUTE.
            magic, machine, _, kind = struct.unpack_from('<IIII', header)
            valid = (magic == 0xfeedfacf and kind == 2 and
                     machine == {'x86_64': 0x01000007, 'aarch64': 0x0100000c}.get(cpu))
        elif len(header) == 64 and platform == 'unknown-linux-gnu':
            # ELF64, little-endian, executable or position-independent executable.
            kind, machine, _, entry = struct.unpack_from('<HHIQ', header, 16)
            valid = (header.startswith(b'\x7fELF\x02\x01\x01') and kind in (2, 3)
                     and entry != 0 and machine == {'x86_64': 62, 'aarch64': 183}.get(cpu))
        elif (len(header) == 64 and header.startswith(b'MZ') and
              platform in ('pc-windows-msvc', 'pc-windows-gnullvm')):
            offset, = struct.unpack_from('<I', header, 60)
            stream.seek(offset)
            pe = stream.read(26)
            if len(pe) == 26 and pe.startswith(b'PE\0\0'):
                machine, = struct.unpack_from('<H', pe, 4)
                size, flags, magic = struct.unpack_from('<HHH', pe, 20)
                # PE32+ executable image, excluding DLLs.
                valid = (size >= 112 and flags & 0x2002 == 2 and magic == 0x20b
                         and machine == {'x86_64': 0x8664, 'aarch64': 0xaa64}.get(cpu))
                # Reject the DLL name even when the build host happens to provide it.
                if valid and b'libunwind.dll\0' in path.read_bytes().lower():
                    raise ValueError('Windows releases must link libunwind statically')
    if not valid:
        raise ValueError(f'Invalid executable or target mismatch for {target}')

def checksum(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()+'  '+path.name+'\n'

def dependency_notices(folder,target):
    graph=json.loads(subprocess.check_output(
        ['cargo','metadata','--format-version','1','--locked','--filter-platform',target],cwd=ROOT))
    notices=folder/'notices'
    notices.mkdir()
    rows=[]
    for package in graph['packages']:
        if not package['source']:
            continue
        name=package['name']+'-'+package['version']
        rows.append(f"{name}  {package['license'] or 'see upstream'}  https://crates.io/crates/{package['name']}/{package['version']}")
        root=Path(package['manifest_path']).parent
        for f in root.iterdir():
            if f.is_file() and f.name.upper().startswith(('LICENSE','COPYING','NOTICE','UNLICENSE')):
                (notices/name).mkdir(exist_ok=True)
                shutil.copyfile(f,notices/name/f.name)
    (folder/'THIRD_PARTY.txt').write_text('\n'.join(sorted(rows))+'\n',encoding='utf-8')

def binary_readme(target, docs):
    """Keep release URLs and archive digests out of the archives they describe."""
    cpu = 'ARM64' if target.startswith('aarch64') else 'x64'
    if 'windows' in target:
        system, shell, command = 'Windows', 'powershell', r'.\install.ps1 -Setup'
        options = '脚本会配置当前用户的 PATH 和 PowerShell 配置文件。仅复制程序可用 `.\\install.ps1 -NoPath`。'
        force = '-Force'
    else:
        system, profile = ('macOS', 'zsh') if 'apple' in target else ('Linux', 'bash')
        shell, command = 'sh', f'sh install.sh --setup {profile}'
        options = f'脚本会在 {profile} 启动文件中配置 PATH 和版本切换。仅复制程序可用 `sh install.sh`。'
        force = '--force'
    links = [f'[{title}](docs/{name})' for name, title in (
        ('usage.md', '使用手册'), ('tools.md', '工具速查表'), ('tools.json', '内置工具定义')
    ) if (docs / name).is_file()]
    image = ''
    for name, caption in [('interactive.png', '交互菜单'), ('terminal.png', '终端命令示例')]:
        if (docs / 'images' / name).is_file():
            image = f'\n![{caption}](docs/images/{name})\n'
            break
    return f"""# lsm {VERSION} · {system} {cpu}

## 本地安装

核对可信来源提供的压缩包 SHA-256，完整解压后进入含 `TARGET` 的目录。本包目标为 `{target}`。在终端中运行以下命令。

```{shell}
{command}
```

默认安装到当前用户的 `.local/bin`。{options} 如已有不同版本，请先确认允许覆盖，再在命令末尾添加 `{force}`。

## 第一次使用

重新打开终端，运行 `lsm --version`，预期输出 `lsm {VERSION}`。运行 `lsm plugins` 可列出可用工具。

直接输入 `lsm` 打开交互菜单。搜索工具后按 `Enter` 将焦点移到表格，按 `s` 查看版本。再按 `Enter` 切到版本表格，用 `↑`、`↓` 选择版本。按 `i` 安装并设为用户默认版本，按 `Esc` 退出。下载时按 `q` 取消。本地版本按 `l` 查看，卸载须按 `r` 再按 `y`。

首次安装的数据目录默认为 `~/.lsm`。可在提示时输入独立目录。联网时可用 `lsm update` 更新 lsm 本身。

在原机器上运行 `lsm export`。将生成的 `lsm-export.json` 复制到新机器，运行 `lsm import` 即可补装工具并恢复版本选择。用 `lsm import --dry-run` 预览。
{image}
{' · '.join(links)}

## 验证记录

请按[验证报告](docs/verification.md)各节标注的版本查看结果。0.1.1 的实装和平台测试属于历史记录。本包程序的 SHA-256 见 [SHA256SUMS](SHA256SUMS)。
"""

def public_owner(member):
    """Do not publish the build account or its local user and group IDs."""
    member.uid = member.gid = 0
    member.uname = member.gname = 'root'
    return member

def distribute(target,binary):
    windows='windows' in target
    stem=f'lsm-{VERSION}-{target}'
    with tempfile.TemporaryDirectory() as work:
        folder=Path(work)/stem
        folder.mkdir()
        dst=folder/('lsm.exe' if windows else 'lsm')
        shutil.copyfile(binary,dst)
        check_binary(dst, target)
        dst.chmod(0o755)
        installer='install.ps1' if windows else 'install.sh'
        shutil.copy2(ROOT/'scripts'/installer,folder/installer)
        (folder/'docs').mkdir()
        shutil.copy2(ROOT/'src/plugins/tools.json',folder/'docs/tools.json')
        for rel in ('plugin-checks.json','dependencies.json','test-results.txt'):
            shutil.copy2(ROOT/'docs'/rel,folder/'docs'/rel)
        for rel in ('downloads-v0.2.6.json', 'install-results.json', 'platform-tests.txt', 'tools.md', 'usage.md',
                    'plugin-switch.md', 'switch-results.json',
                    'plugin-switch-v0.1.5.md', 'switch-results-v0.1.5.json',
                    'plugin-switch-v0.1.7.md', 'switch-results-v0.1.7.json',
                    'plugin-switch-v0.1.8.md', 'switch-results-v0.1.8.json',
                    'plugin-switch-v0.1.9.md', 'switch-results-v0.1.9.json',
                    'plugin-switch-v0.2.1.md', 'switch-results-v0.2.1.json',
                    'plugin-switch-v0.2.3.md', 'switch-results-v0.2.3.json'):
            if (ROOT/'docs'/rel).is_file():
                shutil.copy2(ROOT/'docs'/rel,folder/'docs'/rel)
        images = ROOT/'docs/images'
        if images.is_dir():
            (folder/'docs/images').mkdir()
            for image in images.glob('*.png'):
                if image.is_file() and not image.is_symlink():
                    shutil.copy2(image,folder/'docs/images'/image.name)
        report=(ROOT/'docs/verification.md').read_text(encoding='utf-8')
        report=report.replace('](../src/plugins/tools.json)','](tools.json)')
        report=re.sub(r'\[([^\]]+)\]\(\.\./[^)]+\)',r'\1（见源码包）',report)
        (folder/'docs/verification.md').write_text(report,encoding='utf-8')
        (folder/'README.md').write_text(binary_readme(target, folder/'docs'), encoding='utf-8')
        (folder/'SHA256SUMS').write_text(checksum(dst),encoding='ascii')
        (folder/'TARGET').write_text(target+'\n',encoding='ascii')
        dependency_notices(folder,target)
        if windows:
            output=OUT/(stem+'.zip')
            with zipfile.ZipFile(output,'w',zipfile.ZIP_DEFLATED) as ar:
                for f in sorted(folder.rglob('*')):
                    if f.is_file():
                        ar.write(f,f.relative_to(work))
        else:
            output=OUT/(stem+'.tar.gz')
            with tarfile.open(output,'w:gz') as ar:
                ar.add(folder,arcname=stem,filter=public_owner)
    return output

def source():
    stem='language-sum-manager-'+VERSION
    output=OUT/(stem+'-source.zip')
    files=[ROOT/name for name in ['.gitignore','.cargo/config.toml','Cargo.toml','Cargo.lock','README.md','install.sh','install.ps1']]
    for directory in ('src','scripts','tests','docs','.github/workflows'):
        files.extend(f for f in (ROOT/directory).rglob('*') if f.is_file() and
                     f.suffix in ('.py','.rs','.md','.sh','.ps1','.json','.yml','.yaml','.txt','.png','.svg'))
    with zipfile.ZipFile(output,'w',zipfile.ZIP_DEFLATED) as ar:
        for f in sorted(files):
            ar.write(f,Path(stem)/f.relative_to(ROOT))
    return output

if __name__=='__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('--target',choices=TARGETS)
    parser.add_argument('--bin',type=Path)
    args=parser.parse_args()
    OUT.mkdir(exist_ok=True)
    if bool(args.bin)!=bool(args.target):
        parser.error('pass --target and --bin together, or neither for a source archive')
    try:
        path=distribute(args.target,args.bin) if args.target else source()
    except ValueError as error:
        parser.error(str(error))
    release = re.compile(r'(?:lsm|language-sum-manager)-\d+\.\d+\.\d+-[A-Za-z0-9_.+-]+\.(?:tar\.gz|zip)')
    files=sorted(f for f in OUT.iterdir() if release.fullmatch(f.name) and not f.is_symlink() and f.is_file())
    (OUT/'SHA256SUMS').write_text(''.join(checksum(f) for f in files),encoding='ascii')
    print(path)
