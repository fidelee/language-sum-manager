"""Offline and piped installer acceptance tests using only a disposable user home."""
import hashlib
import os
from pathlib import Path
import platform
import select
import shutil
import subprocess
import tempfile
import time
import unittest

if os.name == 'posix':
    import fcntl
    import pty
    import termios

ROOT = Path(__file__).resolve().parents[1]
BIN = Path(os.environ.get('LSM_BIN', ROOT/'target/debug/lsm')).resolve()


@unittest.skipUnless(os.name == 'posix', 'requires a POSIX pseudo-terminal')
class InstallHome(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name).resolve()
        self.bundle = self.home/'bundle'
        self.bundle.mkdir()
        self.data = self.home/'语言 tools'
        self.exe = self.home/'.local/bin/lsm'
        self.env = dict(HOME=str(self.home), TMPDIR=str(self.home),
                        SHELL='/bin/zsh', PATH='/usr/bin:/bin:/usr/sbin:/sbin',
                        ZDOTDIR=str(self.home/'zsh config'), TERM='xterm-256color')
        arch = 'aarch64' if platform.machine() in ('arm64','aarch64') else 'x86_64'
        os_id = 'apple-darwin' if platform.system() == 'Darwin' else 'unknown-linux-gnu'
        (self.bundle/'TARGET').write_text(f'{arch}-{os_id}\n')
        (self.bundle/'SHA256SUMS').write_text(f'{hashlib.sha256(BIN.read_bytes()).hexdigest()}  lsm\n')
        shutil.copy(BIN, self.bundle/'lsm')
        shutil.copy(ROOT/'scripts/install.sh', self.bundle/'install.sh')

    def interact(self, value):
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        self.addCleanup(os.close, slave)

        def terminal():
            os.setsid()
            fcntl.ioctl(1, termios.TIOCSCTTY, 0)

        # The bootstrap normally has a pipe for stdin, not a keyboard.
        proc = subprocess.Popen(['sh', 'install.sh'], cwd=self.bundle, env=self.env,
                                stdin=subprocess.PIPE, stdout=slave, stderr=slave,
                                preexec_fn=terminal)
        self.addCleanup(proc.wait)
        self.addCleanup(proc.kill)
        proc.stdin.close()
        deadline = time.monotonic() + 45
        data = bytearray()
        sent = False
        while time.monotonic() < deadline:
            if select.select([master], [], [], 0.1)[0]:
                data.extend(os.read(master, 8192))
                if not sent and '回车'.encode() in data:
                    os.write(master, value.encode() + b'\n')
                    sent = True
            elif proc.poll() is not None:
                break
        self.assertTrue(sent, data[-300:])
        self.assertEqual(0, proc.poll(), data[-300:])
        self.assertEqual(1+value.count('\n'), data.count('回车'.encode()))
        return data.decode()

    def plugins(self, **env):
        result = subprocess.run([self.exe, 'plugins'], env={**self.env, **env},
                                capture_output=True, text=True, check=True)
        self.assertIn('83 plugins', result.stdout)

    def test_piped_installer_saves_directory_and_preserves_on_enter(self):
        self.interact(str(self.data))
        self.plugins()
        self.assertTrue((self.data/'installed').is_dir())
        self.assertTrue((self.data/'cache').is_dir())
        self.assertFalse((self.home/'.lsm/installed').exists())
        self.assertIn(str(self.data), self.interact(''))
        self.plugins(LSM_HOME=str(self.home/'override'))
        self.assertTrue((self.home/'override/cache').is_dir())
        self.assertIn(str(self.data), self.interact(''))
        self.plugins()
        self.assertFalse((self.home/'.lsm/installed').exists())

    def test_empty_uses_default(self):
        self.interact('')
        self.plugins()
        self.assertTrue((self.home/'.lsm/installed').is_dir())

    def test_invalid_path_reprompts_and_zsh_profile_loads(self):
        profile = Path(self.env['ZDOTDIR'])/'.zshrc'
        profile.parent.mkdir()
        profile.write_text('export TEST_UNTOUCHED=ok\n')
        self.env.update(SHELL='/bin/bash')
        output=self.interact('relative/path\n'+str(self.data))
        self.assertIn('目录不可用',output)
        self.assertTrue((self.data/'installed').is_dir())
        if platform.system()=='Darwin':
            run=subprocess.run(['/bin/zsh','-ic','echo "$TEST_UNTOUCHED"; whence -w lsm; slsm; lsm --version'],
                               env=self.env, text=True, capture_output=True, check=True,timeout=30)
            self.assertIn('lsm: function',run.stdout)
            self.assertIn('ok',run.stdout)
            self.assertIn('lsm 0.',run.stdout)

    def test_noninteractive_and_zsh_setup(self):
        for args in ([], ['--force']):
            run = subprocess.run(['sh','install.sh',*args], cwd=self.bundle,
                                 env=self.env, text=True, capture_output=True,
                                 input=str(self.data)+'\n', timeout=45, check=True)
            self.assertNotIn('回车', run.stdout + run.stderr)
        self.plugins()
        self.assertFalse(self.data.exists())
        if platform.system() == 'Darwin':
            profile = Path(self.env['ZDOTDIR'])/'.zshrc'
            self.assertTrue(profile.is_file())
            self.assertEqual(1, profile.read_text().count('# >>> language-sum-manager >>>'))
            self.assertIn('lsm init zsh', profile.read_text())
            self.assertFalse((self.home/'.zshrc').exists())
