"""Run the piped installer in a real terminal with an offline, two-chunk release."""
import hashlib
import os
import re
import subprocess
import tarfile
import unittest

import release_test

if os.name == 'posix':
    import fcntl
    import pty
    import struct
    import termios


@unittest.skipUnless(os.name == 'posix', 'requires a PTY')
class InstallProgress(unittest.TestCase):
    def setUp(self):
        fixture = release_test.Release()
        self.addCleanup(fixture.doCleanups)
        fixture.setUp()
        self.lab = fixture.lab
        self.env = dict(fixture.env, TERM='xterm-256color')
        name = 'lsm-1.2.3-aarch64-apple-darwin'
        script = self.lab / 'setup'
        script.write_text('echo installed > "$HOME/result"\n')
        bundle = self.lab / 'release'
        with tarfile.open(bundle, 'w:gz') as archive:
            archive.add(script, arcname=name + '/install.sh')
        fixture.sums.write_text(hashlib.sha256(bundle.read_bytes()).hexdigest() + '  ' + name + '.tar.gz\n')
        fixture.stub('curl', r"""
headers=/dev/null
while [ "$#" -gt 1 ]; do
    case "$1" in
        --output) shift; file=$1;;
        --dump-header) shift; headers=$1;;
    esac
    shift
done
printf '%s\n' "$1" >> "$HOME/urls"
case "$1" in
    */SHA256SUMS) cp "$HOME/checksums" "$file";;
    */*.tar.gz)
        n=$(wc -c < "$HOME/release")
        printf 'HTTP/2 302\r\nContent-Length: 1234\r\n\r\nHTTP/2 200\r\n' > "$headers"
        if [ -z "${CHUNKED:-}" ]; then printf 'content-length: %d\r\n' "$n" >> "$headers"; fi
        printf '\r\n' >> "$headers"
        dd if="$HOME/release" of="$file" bs=$((n / 2)) count=1 2>/dev/null
        if [ -n "${BROKEN:-}" ]; then exit 18; fi
        if [ -n "${PAUSE:-}" ]; then sleep 0.55; fi
        cp "$HOME/release" "$file";;
    *) exit 1;;
esac
printf 200
""")

    def bootstrap(self, *, redirect=None, cols=85, **env):
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        self.addCleanup(os.close, slave)
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 24, cols, 0, 0))
        (self.lab / 'urls').unlink(missing_ok=True)
        result = subprocess.run(['sh'], cwd=self.lab, env=dict(self.env, **env),
                                input=(release_test.ROOT / 'install.sh').read_bytes(),
                                stdout=slave if redirect != 'stdout' else subprocess.PIPE,
                                stderr=slave if redirect != 'stderr' else subprocess.PIPE, timeout=15)
        os.set_blocking(master, False)
        output = bytearray((result.stdout or b'') + (result.stderr or b''))
        try:
            while chunk := os.read(master, 65536):
                output.extend(chunk)
        except BlockingIOError:
            pass
        self.assertEqual(2, len((self.lab / 'urls').read_text().splitlines()))
        self.assertFalse(list(self.lab.glob('lsm-release.*')))
        self.assertEqual(0 if not env.get('BROKEN') else 1, result.returncode, bytes(output))
        return bytes(output)

    def test_piped_download_displays_real_progress(self):
        output = self.bootstrap(PAUSE='1')
        self.assertIn(b'\x1b[48;5;29m', output)
        self.assertIn(b'\x1b[48;5;235m', output)
        self.assertRegex(output, rb'(49|50)%')
        self.assertIn(b'100%', output)
        self.assertIn(b'Verifying', output)
        self.assertIn(b'Extracting', output)
        self.assertTrue((self.lab / 'result').is_file())

    def test_chunked_plain_terminal(self):
        output = self.bootstrap(PAUSE='1', CHUNKED='1', NO_COLOR='1', cols=42)
        self.assertNotIn(b'\x1b', output)
        self.assertIn(b'###', output)
        self.assertNotIn(b'%', output)
        self.assertIn(b'MB', output)
        for line in re.split(rb'[\n\r]', output):
            if b'#' in line:
                self.assertLess(len(line), 42)

    def test_no_animation_for_pipes_or_automation(self):
        for args in ({'redirect': 'stdout'}, {'redirect': 'stderr'}, {'TERM': 'dumb'},
                     {'CI': '1'}, {'LSM_NONINTERACTIVE': '1'}):
            with self.subTest(args=args):
                output = self.bootstrap(**args)
                self.assertNotIn(b'\x1b', output)
                self.assertNotIn(b'MB', output)

    def test_failed_curl_cleans_up_without_claiming_success(self):
        output = self.bootstrap(BROKEN='1')
        self.assertIn(b'Download failed', output)
        self.assertNotIn(b'100%', output)
        self.assertFalse((self.lab / 'result').exists())
