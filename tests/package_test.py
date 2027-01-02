"""Run with python3 -B tests/package_test.py.

Set LSM_PACKAGE_TARGET_DIR to a Cargo target directory containing all six
release binaries to also check every OS and CPU combination against real files.
"""
import os
from pathlib import Path
import re
import shutil
import struct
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


class Packaging(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.out = self.root / 'dist'
        self.out.mkdir()
        for folder in ('.cargo', 'scripts', 'src/plugins', 'docs'):
            (self.root / folder).mkdir(parents=True)
        for file in ('.gitignore', '.cargo/config.toml', 'Cargo.lock', 'README.md', 'install.sh', 'install.ps1',
                     'scripts/install.ps1', 'scripts/install.sh',
                     'src/plugins/tools.json', 'docs/plugin-checks.json', 'docs/dependencies.json',
                     'docs/test-results.txt', 'docs/verification.md'):
            (self.root / file).write_text('fixture', encoding='utf-8')
        (self.root / 'Cargo.toml').write_text('version = "0.1.1"\n', encoding='utf-8')
        overrides = patch.multiple(package, OUT=self.out, ROOT=self.root,
                                   dependency_notices=lambda *args: None)
        overrides.start()
        self.addCleanup(overrides.stop)

    def test_reject_invalid_and_mismatched_binaries(self):
        binary = self.root / 'lsm.exe'
        for data in (b'', b'not a binary', b'MZ' + bytes(58) + b'\xff' * 4,
                     b'\x7fELF\x02\x01\x01' + bytes(57)):
            binary.write_bytes(data)
            with self.subTest(data=data), self.assertRaisesRegex(ValueError, 'target'):
                package.distribute('x86_64-pc-windows-msvc', binary)
        self.assertEqual(list(self.out.iterdir()), [])

    def test_reject_dynamic_libunwind(self):
        binary = self.root / 'lsm.exe'
        for arch, machine in [('x86_64', 0x8664), ('aarch64', 0xaa64)]:
            target = arch + '-pc-windows-gnullvm'
            header = b'MZ' + bytes(58) + struct.pack('<I4sH14xHHH', 64, b'PE\0\0', machine, 112, 2, 0x20b)
            binary.write_bytes(header + b'KERNEL32.dll\0')
            package.check_binary(binary, target)
            binary.write_bytes(header + b'LibUnwind.DLL\0')
            with self.assertRaisesRegex(ValueError, 'libunwind'):
                package.check_binary(binary, target)

    def test_keep_prior_version_checksums(self):
        script = self.root / 'scripts/package.py'
        shutil.copyfile(ROOT / 'scripts/package.py', script)
        old = self.out / 'lsm-0.1.0-aarch64-apple-darwin.tar.gz'
        old.write_bytes(b'old release')
        (self.out / 'SHA256SUMS').write_text(package.checksum(old), encoding='ascii')
        (self.out / 'other.zip').write_bytes(b'ignore')
        subprocess.run([sys.executable, '-B', script], cwd=self.root, check=True,
                       capture_output=True)
        new = self.out / 'language-sum-manager-0.1.1-source.zip'
        with zipfile.ZipFile(new) as archive:
            self.assertIn('language-sum-manager-0.1.1/.cargo/config.toml', archive.namelist())
        self.assertEqual((self.out / 'SHA256SUMS').read_text(encoding='ascii'),
                         package.checksum(new) + package.checksum(old))

    @patch.object(package, 'check_binary')
    def test_platform_specific_offline_guide(self, _check):
        docs = self.root / 'docs'
        (self.root / 'README.md').write_text(
            '# lsm\n## 一键安装\nhttps://example.org/download\n' + 'f'*64 + '\n## 第一次使用\n',
            encoding='utf-8')
        (docs / 'verification.md').write_text('# lsm 0.1.1 验证记录\n', encoding='utf-8')
        (docs / 'images').mkdir()
        (docs / 'images/terminal.png').write_bytes(b'terminal')
        for guide in ('usage.md', 'tools.md'):
            (docs / guide).write_text('[安装](../README.md)', encoding='utf-8')
        binary = self.root / 'lsm'
        binary.write_bytes(b'fixture')
        for target, cmd, image in (
            ('aarch64-apple-darwin', 'sh install.sh --setup zsh', 'terminal.png'),
            ('x86_64-unknown-linux-gnu', 'sh install.sh --setup bash', 'interactive.png'),
            ('aarch64-pc-windows-gnullvm', r'.\install.ps1 -Setup', 'interactive.png'),
        ):
            with self.subTest(target=target):
                (docs / 'images' / image).write_bytes(b'image')
                archive = package.distribute(target, binary)
                stem = f'lsm-{package.VERSION}-{target}/'
                if archive.suffix == '.zip':
                    with zipfile.ZipFile(archive) as src:
                        readme = src.read(stem + 'README.md').decode()
                        names = src.namelist()
                else:
                    with tarfile.open(archive) as src:
                        for member in src.getmembers():
                            self.assertEqual((member.uid, member.gid, member.uname, member.gname),
                                             (0, 0, 'root', 'root'))
                        readme = src.extractfile(stem + 'README.md').read().decode()
                        names = src.getnames()
                for expected in (f'lsm {package.VERSION}', target, cmd, 'lsm --version',
                                 'docs/usage.md', 'docs/tools.md', 'docs/images/' + image,
                                 'docs/verification.md', '历史', '0.1.1'):
                    self.assertIn(expected, readme)
                for unwanted in ('一键安装', 'https://example.org', 'f'*64, 'install-release'):
                    self.assertNotIn(unwanted, readme)
                for link in re.findall(r'\]\(([^)]+)\)', readme):
                    self.assertIn(stem + link, names)

    @unittest.skipUnless(os.environ.get('LSM_PACKAGE_TARGET_DIR'), 'six compiled targets required')
    def test_real_binaries(self):
        builds = Path(os.environ['LSM_PACKAGE_TARGET_DIR'])
        targets = [t for t in package.TARGETS if not t.endswith('-msvc')]
        self.assertEqual(len(targets), 6)
        for actual in targets:
            exe = 'lsm.exe' if 'windows' in actual else 'lsm'
            binary = builds / actual / 'release' / exe
            if not binary.exists() and actual == 'aarch64-apple-darwin':
                binary = builds / 'release' / exe
            self.assertTrue(binary.is_file(), str(binary))
            for target in targets:
                with self.subTest(actual=actual, target=target):
                    if actual == target:
                        package.check_binary(binary, target)
                    else:
                        with self.assertRaisesRegex(ValueError, 'target'):
                            package.check_binary(binary, target)
            if 'windows' in actual:
                package.check_binary(binary, actual.replace('gnullvm', 'msvc'))
        reports = ('install-results.json', 'platform-tests.txt', 'plugin-switch.md',
                   'switch-results.json', 'plugin-switch-v0.1.7.md', 'switch-results-v0.1.7.json',
                   'plugin-switch-v0.1.8.md', 'switch-results-v0.1.8.json',
                   'plugin-switch-v0.1.9.md', 'switch-results-v0.1.9.json',
                   'plugin-switch-v0.2.1.md', 'switch-results-v0.2.1.json',
                   'plugin-switch-v0.2.3.md', 'switch-results-v0.2.3.json')
        for report in reports:
            (self.root / 'docs' / report).write_bytes(b'results')
        target = 'x86_64-pc-windows-gnullvm'
        output = package.distribute(target, builds / target / 'release/lsm.exe')
        with zipfile.ZipFile(output) as archive:
            for report in reports:
                self.assertIn(f'{output.stem}/docs/{report}', archive.namelist())
                self.assertEqual(archive.read(f'{output.stem}/docs/{report}'), b'results')


if __name__ == '__main__':
    unittest.main(verbosity=2)
