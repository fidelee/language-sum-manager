"""Exercise both Unix bootstrap entry points with offline GitHub release fixtures."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts'))
import package

REPO = 'https://github.com/fidelee/language-sum-manager'
LATEST = REPO + '/releases/latest/download/SHA256SUMS'
TAG = 'v12.34.56'  # Deliberately different from the source tree and current release.
MAC_BUNDLE = ROOT / 'dist' / f'lsm-{package.VERSION}-aarch64-apple-darwin.tar.gz'


class Release(unittest.TestCase):
    def setUp(self):
        lab = tempfile.TemporaryDirectory()
        self.addCleanup(lab.cleanup)
        self.lab = Path(lab.name)
        self.env = dict(HOME=str(self.lab), TMPDIR=str(self.lab), PATH=f'{self.lab}:/usr/bin:/bin',
                        LSM_HOME=str(self.lab/'state'), SHELL='/bin/zsh', OS='Darwin',
                        CPU='arm64', STATUS='200', BUNDLE=str(self.lab/'bad'), FAIL_AT='sum')
        (self.lab/'bad').write_bytes(b'not a real distribution')
        self.urls = self.lab/'urls'
        self.sums = self.lab/'checksums'
        self.stub('uname', 'case "$1" in -s) echo "$OS";; -m) echo "$CPU";; esac')
        self.stub('git', 'exit 8')
        self.stub('curl', r"""
test "$1" = -q
url=''
redirect=no
secure=no
while test "$#" -gt 0; do
  case "$1" in
    --output) shift; output=$1;;
    --netrc|-n|--header|-H|--location-trusted|--insecure|-k) exit 9;;
    --location|-L) redirect=yes;;
    --proto-redir) shift; test "$1" = '=https' && secure=yes;;
    http*://*) url=$1;;
  esac
  shift
done
printf '%s\n' "$url" >> "$HOME/urls"
test "$redirect" = yes && test "$secure" = yes || exit 10
case "$url" in
  */SHA256SUMS) cp "$HOME/checksums" "$output"; stage=sum;;
  *.tar.gz) cp "$BUNDLE" "$output"; stage=archive;;
  *) exit 8;;
esac
if test "$FAIL_AT" = "$stage"; then printf %s "$STATUS"; else printf 200; fi
""")

    def stub(self, name, body):
        path = self.lab/name
        path.write_text('#!/bin/sh\nset -eu\n'+body+'\n')
        path.chmod(0o755)

    def run_bootstrap(self, *args, wrapper=False):
        self.urls.unlink(missing_ok=True)
        if wrapper:
            cmd = ['/bin/sh', ROOT/'scripts/install-release.sh', *args]
            data = ''
        else:
            cmd = ['/bin/sh', '-s', '--', *args]
            data = (ROOT/'install.sh').read_text()
        result = subprocess.run(cmd, input=data, env=self.env, cwd=self.lab,
                                capture_output=True, text=True, timeout=30)
        self.assertFalse(list(self.lab.glob('lsm-release.*')))
        return result

    def test_targets_and_rejection(self):
        for system, target in [('Darwin', 'apple-darwin'), ('Linux', 'unknown-linux-gnu')]:
            for cpu, arch in [('arm64', 'aarch64'), ('x86_64', 'x86_64')]:
                self.env.update(OS=system, CPU=cpu)
                filename = f'lsm-{TAG[1:]}-{arch}-{target}.tar.gz'
                base = f'{REPO}/releases/download/{TAG}'
                self.sums.write_text('1'*64+'  extras.zip\n'+'0'*64+'  '+filename+'\r\n')
                for mode in (False, True):
                    with self.subTest(system=system, cpu=cpu, wrapper=mode):
                        result = self.run_bootstrap(wrapper=mode)
                        self.assertTrue(self.urls.exists(), 'installer failed to request a public manifest')
                        self.assertEqual(self.urls.read_text().splitlines(), [LATEST, base+'/'+filename])
                        self.assertNotEqual(result.returncode, 0)
                        self.assertIn('SHA-256', result.stderr)

    def test_automatic_setup_and_arguments(self):
        stem = f'lsm-{TAG[1:]}-x86_64-unknown-linux-gnu'
        script = self.lab/'install.sh'
        script.write_text('printf "%s\\n" "$@" > "$HOME/installed"\n')
        bundle = self.lab/'bundle'
        with tarfile.open(bundle, 'w:gz') as archive:
            archive.add(script, arcname=stem+'/install.sh')
        self.sums.write_text(hashlib.sha256(bundle.read_bytes()).hexdigest()+'  '+stem+'.tar.gz\n')
        self.env.update(BUNDLE=str(bundle), CPU='amd64', OS='Linux')
        for shell, args, expected in [
                ('/bin/unknown', [], ['--setup', 'bash']),
                ('/usr/bin/fish', [], ['--setup', 'fish']),
                ('/bin/bash', ['--bin-dir', '/path with spaces', '--force'],
                 ['--bin-dir', '/path with spaces', '--force'])]:
            self.env['SHELL'] = shell
            result = self.run_bootstrap(*args)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual((self.lab/'installed').read_text().splitlines(), expected)

    def test_require_exact_unique_checksum(self):
        name = f'lsm-{TAG[1:]}-aarch64-apple-darwin.tar.gz'
        valid = '0'*64+'  '+name+'\n'
        for contents in (valid.replace(name, name+'.sig'), valid+valid,
                         valid + valid.replace(TAG[1:], '0.0.1'), 'g'*64+'  '+name, '',
                         valid.replace(TAG[1:], '1.0.0-rc1'), valid.replace(TAG[1:], '../../tmp/x'),
                         valid.replace(TAG[1:], '1.2;false'), '<html>login</html>'):
            with self.subTest(data=contents[:100]):
                self.sums.write_text(contents)
                result = self.run_bootstrap()
                self.assertNotEqual(result.returncode, 0)
                self.assertIn('SHA-256', result.stderr)
                self.assertEqual(self.urls.read_text().splitlines(), [LATEST])

    def test_minimal_path_without_git_or_json_parser(self):
        for name in ('awk', 'cp', 'mktemp', 'rm', 'tar', 'wc'):
            (self.lab/name).symlink_to(shutil.which(name))
        (self.lab/'git').unlink()
        self.env['PATH'] = str(self.lab)
        self.sums.write_text('bad digest')
        result = self.run_bootstrap()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('SHA-256', result.stderr)
        self.assertEqual(self.urls.read_text().splitlines(), [LATEST])

    def test_readme_one_liners(self):
        readme = (ROOT/'README.md').read_text()
        section = readme.split('## 一键安装\n', 1)[1].split('\n## ', 1)[0]
        raw = 'https://raw.githubusercontent.com/fidelee/language-sum-manager/main'
        for line in (f'curl -fsSL {raw}/install.sh | sh', f'irm {raw}/install.ps1 | iex'):
            self.assertIn(line, section.splitlines())
        self.assertNotIn('git clone', section)
        self.assertNotRegex(section, r'\bv\d+\.\d+\.\d+\b')
        self.assertNotIn('netrc', readme)
        assets = re.findall(r'\]\((https?://[^)]+/releases/download/[^)]+)\)', readme)
        base = f'{REPO}/releases/download/v{package.VERSION}'
        expected = {f'{base}/SHA256SUMS'}
        for target in package.TARGETS:
            if target.endswith('-msvc'):
                continue
            extension = 'zip' if 'windows' in target else 'tar.gz'
            expected.add(f'{base}/lsm-{package.VERSION}-{target}.{extension}')
        self.assertEqual(len(expected), 7)
        self.assertCountEqual(assets, expected)

    def test_http_errors_and_wrong_cpu(self):
        self.sums.write_text('0'*64+f'  lsm-{TAG[1:]}-aarch64-apple-darwin.tar.gz\n')
        for stage in ('sum', 'archive'):
            for status in ('303', '404'):
                self.env.update(STATUS=status, FAIL_AT=stage)
                self.assertIn(status, self.run_bootstrap().stderr)
        self.env.update(CPU='i386', STATUS='200')
        self.assertNotEqual(self.run_bootstrap().returncode, 0)
        self.assertFalse(self.urls.exists())
        self.env.update(CPU='arm64', OS='Unsupported')
        self.assertNotEqual(self.run_bootstrap().returncode, 0)
        self.assertFalse(self.urls.exists())

    def test_real_mac_bundle(self):
        bundle = MAC_BUNDLE
        if not bundle.exists() or sys.platform != 'darwin' or os.uname().machine != 'arm64':
            self.skipTest('requires a matching release archive on Apple Silicon')
        self.sums.write_text(package.checksum(bundle))
        self.env['BUNDLE'] = str(bundle)
        for mode in (False, True):
            result = self.run_bootstrap('--setup', 'zsh', wrapper=mode)
            self.assertEqual(0, result.returncode, result.stderr)
        self.assertEqual(1, (self.lab/'.zshrc').read_text().count('>>> language-sum-manager'))
        installed = self.lab / '.local/bin/lsm'
        self.assertTrue(installed.is_file())
        self.assertEqual(subprocess.check_output([installed, '--version'], env=self.env, text=True).strip(),
                         f'lsm {package.VERSION}')

    def test_distributed_documentation(self):
        with patch.object(package, 'OUT', self.lab):
            with zipfile.ZipFile(package.source()) as src:
                for path in ('docs/images/banner.png', 'install.sh', 'install.ps1'):
                    self.assertIn(f'language-sum-manager-{package.VERSION}/{path}', src.namelist())
            mac = MAC_BUNDLE
            if mac.exists():
                binary = self.lab/'lsm'
                with tarfile.open(mac) as ar:
                    binary.write_bytes(ar.extractfile(mac.name[:-7]+'/lsm').read())
                with patch.object(package, 'dependency_notices', lambda *args: None):
                    with tarfile.open(package.distribute('aarch64-apple-darwin', binary)) as ar:
                        for doc in ['usage.md', 'tools.md', 'images/banner.png', 'images/terminal.png']:
                            self.assertTrue(any(n.endswith('/docs/'+doc) for n in ar.getnames()), doc)


if __name__ == '__main__':
    unittest.main(verbosity=2)
