"""Black-box POSIX terminal tests. Run with LSM_BIN=... python3 tests/tui.py."""
import json
import os
import re
import select
import shutil
import struct
import subprocess
import threading
import time
import unittest
from unittest.mock import Mock

import cli

if os.name == 'posix':
    import fcntl
    import pty
    import termios

UP = b'\x1b[A'
DOWN = b'\x1b[B'
RIGHT = b'\x1b[C'
LEFT = b'\x1b[D'
PAGE_UP = b'\x1b[5~'
PAGE_DOWN = b'\x1b[6~'
ESC = b'\x1b'
CTRL_C = b'\x03'


@unittest.skipUnless(os.name == 'posix', 'requires a POSIX pseudo-terminal')
class Interactive(unittest.TestCase):
    def setUp(self):
        self.workspace = cli.Commands()
        self.addCleanup(self.workspace.doCleanups)
        self.workspace.setUp()
        self.workspace.env.update(TERM='xterm-256color', SHELL='/bin/sh',
                                  HTTPS_PROXY='http://127.0.0.1:1',
                                  https_proxy='http://127.0.0.1:1',
                                  NO_PROXY='127.0.0.1', no_proxy='127.0.0.1')
        self.workspace.env.pop('GITHUB_TOKEN', None)
        self.run_cli = self.workspace.run_cli
        self.lock = self.workspace.project / '.lsm.lock'
        self.active = self.workspace.root / 'active.json'

    def start(self, rows=28, cols=88, marker=b'agg', args=(), command=None):
        self.master, self.slave = pty.openpty()
        self.addCleanup(os.close, self.master)
        self.addCleanup(os.close, self.slave)
        fcntl.ioctl(self.slave, termios.TIOCSWINSZ, struct.pack('HHHH', rows, cols, 0, 0))
        self.original = self.terminal_modes()
        # Keep shell wrappers from taking ownership of the PTY and revoking it on exit.
        self.child = subprocess.Popen(
            command or [cli.BIN, *args], cwd=self.workspace.project, env=self.workspace.env,
            stdin=self.slave, stdout=self.slave, stderr=self.slave, start_new_session=command is None)
        self.addCleanup(self.child.wait)
        self.addCleanup(self.child.kill)
        screen = self.read_until(marker)
        if marker is None:
            self.assertEqual(self.original, self.terminal_modes())
            return screen
        self.assertFalse(termios.tcgetattr(self.slave)[3] & (termios.ECHO | termios.ICANON))
        return screen

    def send(self, keys):
        os.write(self.master, keys)

    def read_until(self, expected=None, *, stop_on=None):
        """Drain output up to a visible marker, or to process exit for the final read."""
        deadline = time.monotonic() + 10
        output = bytearray()
        while True:
            done = self.child.poll() is not None
            if select.select([self.master], [], [], 0 if done else 0.05)[0]:
                output.extend(os.read(self.master, 65536))
            elif done:
                break
            if expected is not None and expected in output:
                break
            if stop_on and stop_on in output:
                break
            if time.monotonic() >= deadline:
                self.fail(f'Timeout waiting for {expected or "exit"}: {output[-400:]!r}')
        self.raw_output = bytes(output)
        visible = re.sub(rb'\x1b\[[0-?]*[ -/]*[@-~]', b'', output)
        if expected is not None:
            self.assertIn(expected, visible, f'lsm did not display {expected!r}: {visible[-300:]!r}')
        return visible

    def terminal_modes(self):
        modes = termios.tcgetattr(self.slave)
        # macOS may set PENDIN transiently when raw input is restored.
        modes[3] &= ~getattr(termios, 'PENDIN', 0)
        return modes

    def finish(self):
        output = self.read_until()
        self.assertEqual(self.original, self.terminal_modes(), 'terminal modes changed')
        return output

    def versions(self):
        self.start()
        self.send(b'demo\rs')
        self.check_versions()

    def check_versions(self):
        screen = self.read_until(b'2.0.0-rc1', stop_on=b'invalid JSON')
        self.assertRegex(screen, rb'(?s)1\.10\.0.*1\.2\.0.*0\.0\.1.*2\.0\.0-rc1')

    def selected(self, version):
        output = self.finish()
        self.assertEqual(0, self.child.returncode, output[-400:])
        self.assertIn(f'selected demo@{version}'.encode(), output)
        self.assertEqual(version, self.run_cli('exec', '--', 'demo'))

    def test_piped_catalog(self):
        expected = self.run_cli('plugins')
        self.assertEqual(expected, self.run_cli())
        master, slave = pty.openpty()
        self.addCleanup(os.close, master)
        self.addCleanup(os.close, slave)
        redirected = subprocess.run(
            [cli.BIN], cwd=self.workspace.project, env=self.workspace.env,
            stdin=slave, capture_output=True, text=True, timeout=5, check=True)
        self.assertEqual(expected, redirected.stdout.strip())

    def test_cancel(self):
        ids = [row['id'].encode() for row in json.loads(self.run_cli('plugins', '--json'))]
        catalog = self.start(rows=len(ids) + 20, marker=ids[-1])
        for tool in ids:
            self.assertIn(tool, catalog)
        self.send(CTRL_C)
        self.finish()
        self.assertFalse(self.active.exists())
        self.assertFalse(self.lock.exists())

    def test_repeated_enter_and_cancel_never_query_versions(self):
        self.workspace.fixture()
        web = self.workspace.web
        web.files = Mock(wraps=web.files)
        self.start()
        self.send(b'demo\r\r\r' + CTRL_C)
        self.finish()
        web.files.get.assert_not_called()
        self.assertFalse(self.active.exists())
        self.assertFalse(self.lock.exists())

    def test_narrow_catalog_reaches_last_tool(self):
        last = json.loads(self.run_cli('plugins', '--json'))[-1]['id']
        self.start(rows=9, cols=24)
        self.send(b'\tG')
        self.read_until(last.encode())
        self.send(b'g')
        self.read_until(b'agg')
        self.send(ESC)
        self.finish()

    def test_only_s_in_plugin_table_opens_versions(self):
        self.workspace.fixture()
        web = self.workspace.web
        web.files = Mock(wraps=web.files)
        self.start()
        self.send(b'demos')
        self.read_until(b'demos')
        self.send(b'\x7f\t' + RIGHT + b' \rz')
        self.read_until(b'demoz', stop_on=b'2.0.0-rc1')
        web.files.get.assert_not_called()
        self.send(b'\x7f\rs')
        self.check_versions()
        self.send(ESC)
        self.finish()
        self.assertFalse(self.active.exists())

    def test_read_only_tables_and_prefix_search(self):
        self.workspace.fixture()
        self.run_cli('u', 'demo@1.2.0')
        for args, marker in [(('S',), b'sdkname'), (('local',), b'homepage'), (('s','demo'), b'1.10.0'),
                             (('l','demo'), b'<current>')]:
            self.start(args=args, marker=marker)
            self.send(b'\tiursy' + ESC)
            self.finish()
            self.assertEqual('1.2.0', self.run_cli('local','demo','-c'))
        self.start()
        self.send(b'emo\r')
        self.read_until('没有匹配项'.encode())
        self.send(b'\t\x7f\x7f\x7fdemo\rs')
        self.check_versions()
        self.send(ESC)
        self.finish()

    def test_local_browser_opens_installed_versions_offline(self):
        self.workspace.fixture()
        for version in ('1.10.0', '1.2.0'):
            self.run_cli('use', 'demo@' + version)
        before = self.active.read_bytes()
        self.workspace.web.files.clear()
        # An installed tool stays visible even if the plugin is no longer registered.
        (self.workspace.root / 'plugins/demo.json').unlink()
        frame = self.start(args=('l',), marker=b'homepage')
        self.assertIn(b'installed sdk', frame)
        self.assertNotIn(b'asciinema', frame)
        self.send(b'dem\r')
        self.read_until('查看本地版本'.encode())
        self.send(b'l')
        versions = self.read_until(b'<current>')
        self.assertIn(b'1.10.0', versions)
        self.assertIn(b'1.2.0', versions)
        self.send(b'\t1.10\r')
        self.read_until('列表  1/1'.encode())
        self.send(b'urscyb')
        back = self.read_until(b'installed sdk')
        self.assertIn('返回插件列表'.encode(), back)
        self.assertIn(b'dem', back)
        self.send(b'l')
        self.read_until(b'<current>')
        self.send(LEFT)
        self.read_until(b'installed sdk')
        self.send(ESC)
        self.finish()
        self.assertEqual(before, self.active.read_bytes())
        self.assertEqual('demo', self.run_cli('l'))
        self.assertEqual(2, len(json.loads(self.run_cli('l', '--json'))))

    def test_local_version_shortcuts(self):
        self.workspace.fixture()
        for version in ('1.2.0', '1.10.0'):
            self.run_cli('use', 'demo@' + version)
        self.workspace.web.files.clear()
        (self.workspace.root / 'plugins/demo.json').unlink()
        self.start(args=('l',), marker=b'installed sdk')
        self.send(b'dem\rl')
        frame = self.read_until(b'installed versions')
        self.send(DOWN + b'i' + ESC)
        output = self.finish()
        self.assertEqual('1.2.0', self.run_cli('l', 'demo', '-c'),
                         'local i did not switch the highlighted version')
        self.assertEqual(0, self.child.returncode)
        self.assertIn(b'selected demo@1.2.0', output)
        self.assertFalse(self.lock.exists())
        self.assertIn('列表  1/2'.encode(), frame)
        self.assertIn('切换用户默认版本'.encode(), frame + output)
        self.assertIn('锁定到当前项目'.encode(), frame + output)

        self.lock.write_text('{"node":"20.11.0"}')
        self.start(args=('local', 'demo'), marker=b'<current>')
        self.send(b'l')
        self.selected('1.10.0')
        self.assertEqual({'demo': '1.2.0'}, json.loads(self.active.read_text()))
        self.assertEqual({'node': '20.11.0', 'demo': '1.10.0'}, json.loads(self.lock.read_text()))

    def test_local_search_and_empty_selection_cannot_write(self):
        self.workspace.fixture()
        self.run_cli('use', 'demo@1.2.0')
        before = self.active.read_bytes()
        self.start(args=('l', 'demo'), marker=b'<current>')
        self.send(b'\til\r')
        self.read_until('没有匹配项'.encode())
        self.send(b'il' + ESC)
        self.assertNotIn(b'selected demo@', self.finish())
        self.assertEqual(0, self.child.returncode)
        self.start(args=('local', 'demo'), cols=6, marker=b'> 1.')
        self.send(b'il' + ESC)
        self.assertNotIn(b'selected demo@', self.finish())
        self.assertEqual(0, self.child.returncode)
        self.assertEqual(before, self.active.read_bytes())
        self.assertFalse(self.lock.exists())

    def test_local_selection_does_not_reinstall_removed_version(self):
        self.workspace.fixture()
        self.run_cli('use', 'demo@1.10.0')
        self.run_cli('use', 'demo@1.2.0')
        self.start(args=('l', 'demo'), marker=b'<current>')
        self.run_cli('r', 'demo@1.10.0')
        self.send(b'i')
        self.assertIn(b'demo@1.10.0 is no longer installed', self.finish())
        self.assertNotEqual(0, self.child.returncode)
        self.assertEqual('1.2.0<current>', self.run_cli('l', 'demo'))
        self.assertFalse(self.lock.exists())

    def test_manage_local_selection_does_not_reinstall_removed_version(self):
        self.workspace.fixture()
        self.workspace.env['SHELL'] = shutil.which('true') or '/bin/false'
        for key in (b'u', b'l', b's'):
            self.run_cli('use', 'demo@1.10.0')
            self.run_cli('use', 'demo@1.2.0')
            self.start()
            self.send(b'demo\rl')
            self.read_until(b'<current>')
            self.run_cli('r', 'demo@1.10.0')
            self.send(b'\t' + key)
            self.assertIn(b'demo@1.10.0 is no longer installed', self.finish())
            self.assertNotEqual(0, self.child.returncode)
            self.assertEqual('1.2.0<current>', self.run_cli('l', 'demo'))
            self.assertFalse(self.lock.exists())

    def test_manage_local_latest_is_literal_offline(self):
        self.workspace.fixture()
        row = json.loads(self.workspace.web.files['/list'])[0]
        self.workspace.web.files['/list'] = json.dumps([dict(row, version='latest')]).encode()
        self.run_cli('use', 'demo@latest')
        shutil.rmtree(self.workspace.root / 'cache')
        self.workspace.web.files.clear()
        self.start()
        self.send(b'demo\rl')
        self.read_until(b'<current>')
        self.send(b'\tu')
        self.assertIn(b'selected demo@latest', self.finish())
        self.assertEqual(0, self.child.returncode)
        self.assertEqual('latest', self.run_cli('local', 'demo', '-c'))
        self.assertEqual(row['version'], self.run_cli('exec', '--', 'demo'))

    def test_local_literal_latest_and_compact_shortcuts(self):
        self.workspace.fixture()
        row = json.loads(self.workspace.web.files['/list'])[0]
        self.workspace.web.files['/list'] = json.dumps([dict(row, version='latest')]).encode()
        self.run_cli('use', 'demo@latest')
        shutil.rmtree(self.workspace.root / 'cache')
        self.workspace.web.files.clear()
        self.start(args=('l',), rows=8, cols=32, marker=b'homepage')
        self.send(b'\tl')
        frame = self.read_until('l 锁定'.encode())
        self.assertIn('i 切换'.encode(), frame)
        self.send(b'l')
        self.assertIn(b'selected demo@latest', self.finish())
        self.assertEqual({'demo': 'latest'}, json.loads(self.lock.read_text()))

    def test_local_selection_refreshes_same_shell(self):
        self.workspace.fixture()
        for shell, alias in [('bash', 'l'), ('zsh', 'local')]:
            if not shutil.which(shell):
                continue
            for version in ('1.10.0', '1.2.0'):
                self.run_cli('use', 'demo@' + version)
            script = '''set -e
eval "$("$1" init "$2")"
test "$(demo)" = 1.2.0
lsm "$3" demo
echo "now $(demo)"'''
            self.start(command=[shell, '-c', script, 'test', cli.BIN, shell, alias], marker=b'<current>')
            self.send(b'i')
            self.assertIn(b'now 1.10.0', self.finish())
            self.assertEqual(0, self.child.returncode)

    def test_local_queries_preserve_shell_path(self):
        self.workspace.fixture()
        self.run_cli('use', 'demo@1.2.0')
        for shell in ('bash', 'zsh'):
            if not shutil.which(shell):
                continue
            script = '''set -e
eval "$("$1" init "$2")"
export PATH="/user-override:$PATH"
original=$PATH
lsm l demo -c
lsm local --json
lsm l demo >/dev/null
test "$original" = "$PATH" && echo PATH_PRESERVED'''
            frame = self.start(command=[shell, '-c', script, 'test', cli.BIN, shell], marker=None)
            self.assertIn(b'PATH_PRESERVED', frame)
            self.assertEqual(0, self.child.returncode)

    def test_local_browser_empty_installation(self):
        self.start(args=('local',), marker='暂无已安装工具'.encode())
        self.send(b'\tl' + ESC)
        self.finish()
        self.assertEqual(0, self.child.returncode)
        self.assertFalse(self.active.exists())

    def test_installed_filter_local_switch_and_confirmed_removal(self):
        self.workspace.fixture()
        for version in ['1.10.0','1.2.0']:
            self.run_cli('u', 'demo@'+version)
        self.start()
        self.send(b'\tw')
        self.read_until(b'installed sdk')
        self.send(b'l')
        self.read_until(b'<current>')
        self.send(b'\tu')
        self.selected('1.10.0')
        self.start()
        self.send(b'demo\rl\tr')
        self.read_until('确认卸载 demo@1.10.0'.encode())
        self.send(b'n' + ESC)
        self.finish()
        self.assertEqual('1.10.0', self.run_cli('l','demo','-c'))
        self.start()
        self.send(b'demo\rl\tr')
        self.read_until('确认卸载 demo@1.10.0'.encode())
        self.send(b'y')
        self.assertIn(b'removed demo@1.10.0', self.finish())
        self.assertEqual('1.2.0', self.run_cli('l','demo'))
        self.start()
        self.send(b'demo\rr')
        self.read_until('确认卸载 demo@all'.encode())
        self.send(b'\ry' + ESC)
        self.finish()
        self.assertEqual('1.2.0', self.run_cli('l','demo'))
        self.start()
        self.send(b'demo\rry')
        self.assertIn(b'removed demo@1.2.0', self.finish())
        self.assertEqual('', self.run_cli('in'))

    def test_cache_actions_do_not_uninstall(self):
        self.workspace.fixture()
        self.run_cli('u','demo@1.2.0')
        for keys in [b'demo\rl\tc', b'demo\rc']:
            self.start()
            self.send(keys)
            self.assertIn('已清理'.encode(), self.finish())
            self.assertEqual('1.2.0', self.run_cli('exec','--','demo'))
        self.assertFalse(list((self.workspace.root/'cache').glob('demo-*.json')))

    def test_locked_session_and_enable_locked_version(self):
        self.workspace.fixture()
        probe = self.workspace.home / 'locked-shell'
        probe.write_text('#!/bin/sh\nprintf "locked child: %s\\n" "$(demo)"\n')
        probe.chmod(0o700)
        self.workspace.env['SHELL'] = str(probe)
        self.versions()
        self.send(b'\tl')
        self.assertIn(b'locked child: 1.10.0',self.finish())
        self.assertIn(b'locked child: 1.10.0', subprocess.check_output(
            [cli.BIN, 'use', '-E'], stdin=self.slave,
            env=self.workspace.env, cwd=self.workspace.project))

    def test_arrow_selects_non_default_and_installs_globally(self):
        self.workspace.fixture()
        self.versions()
        self.send(DOWN + DOWN + UP + b'i')
        self.selected('1.2.0')
        self.assertEqual({'demo': '1.2.0'}, json.loads(self.active.read_text()))
        self.assertFalse(self.lock.exists())

    def test_key_map_has_aligned_columns_and_project_docs(self):
        self.workspace.fixture()
        frame = self.start(marker=b'github.com/fidelee/language-sum-manager')
        self.assertIn(b'key map', frame)
        self.assertIn('➜ enter'.encode(), frame)
        self.assertIn('➜ tab'.encode(), frame)
        self.send(b'demo\rs')
        self.check_versions()
        self.send(b'\t\t')
        frame = self.read_until(b'github.com/fidelee/language-sum-manager')
        self.assertIn('➜ i '.encode(), frame)
        self.assertIn('➜ b'.encode(), frame)
        self.send(ESC)
        self.finish()

    def test_q_cancels_stalled_download_without_switching(self):
        self.workspace.fixture()
        self.run_cli('use', 'demo@1.10.0')
        gate = threading.Event()
        self.addCleanup(gate.set)

        class Paused(cli.Fixture):
            def do_GET(handler):
                if handler.path != '/1.2.0.tar.gz':
                    return super().do_GET()
                handler.send_response(200)
                handler.send_header('Content-Length', '2000000')
                handler.end_headers()
                handler.wfile.write(b'x' * 100000)
                gate.wait(12)

        self.workspace.web.RequestHandlerClass = Paused
        self.start(marker=b'0.10/2.00 MB', args=('use', 'demo@1.2.0'))
        self.send(b'q')
        output = self.finish()
        self.assertIn('取消'.encode(), output)
        self.assertNotEqual(self.child.returncode, 0)
        self.assertEqual('1.10.0', self.run_cli('local', 'demo', '-c'))
        self.assertFalse((self.workspace.root/'installed/demo/1.2.0').exists())
        self.assertEqual([], list(self.workspace.root.glob('.install-*')))

    def test_install_progress_and_cached_archive(self):
        self.workspace.fixture()
        for key in ('CI', 'NO_COLOR', 'LSM_NONINTERACTIVE'):
            self.workspace.env.pop(key, None)
        args = ('install', 'demo@1.2.0')
        output = self.start(marker=None, args=args)
        self.assertIn(b'100%', output)
        self.assertIn(b'\x1b[48;5;29m', self.raw_output)
        self.assertNotIn(b'\x1b[48;5;135m', self.raw_output)
        self.assertIn('安装中'.encode(), output)
        self.assertIn('已安装'.encode(), output)
        self.assertEqual(0, self.child.returncode)

        self.run_cli('uninstall', 'demo@1.2.0')
        self.workspace.web.files.clear()
        self.workspace.env['NO_COLOR'] = '1'
        cached = self.start(cols=35, marker=None, args=('use', 'demo@1.2.0'))
        self.assertEqual(0, self.child.returncode)
        self.assertIn(b'###', cached)
        self.assertNotIn(b'\x1b[48;', self.raw_output)
        self.assertNotIn('取消下载'.encode(), cached)
        self.assertIn('已安装'.encode(), cached)

    def test_install_progress_does_not_claim_failed_or_scripted_installs(self):
        self.workspace.fixture()
        self.workspace.env.pop('CI', None)
        bad = self.start(marker=None, args=('install', 'demo@0.0.1'))
        self.assertNotEqual(0, self.child.returncode)
        self.assertIn(b'SHA-256 mismatch', bad)
        self.assertNotIn('已安装'.encode(), bad)
        self.workspace.env['LSM_NONINTERACTIVE'] = '1'
        plain = self.start(marker=None, args=('install', 'demo@1.2.0'))
        self.assertIn(b'selected demo@1.2.0', plain)
        self.assertNotIn(b'\x1b[', self.raw_output)
        self.assertNotIn('安装中'.encode(), plain)

    def test_menu_shows_filename_and_real_progress(self):
        self.workspace.fixture()
        for key in ('CI', 'NO_COLOR', 'LSM_NONINTERACTIVE'):
            self.workspace.env.pop(key, None)
        self.versions()
        self.send(b'\ti')
        output = self.finish()
        self.assertIn(b'1.10.0.tar.gz', output)
        self.assertIn(b'\x1b[48;5;29m', self.raw_output)
        self.assertIn('已安装'.encode(), output)
        self.assertIn('按 q 取消下载'.encode(), output)
        self.assertIn(b'selected demo@1.10.0', output)
        self.assertEqual({'demo': '1.10.0'}, json.loads(self.active.read_text()))
        self.assertFalse(self.lock.exists())

    def test_empty_search_and_enter_only_change_focus(self):
        self.workspace.fixture()
        self.start()
        # No matches, then recover with backspace. Enter twice returns to search.
        self.send(b'demox\rs\r\x7f\r\r\ts')
        self.check_versions()
        self.send(b'1.2.0i\ri\r\x7f\r\r\ti')
        self.selected('1.2.0')

    def test_pasted_shortcuts_do_not_install(self):
        self.workspace.fixture()
        self.versions()
        self.send(b'\x1b[200~\ti\x1b[201~' + ESC)
        self.finish()
        self.assertEqual('', self.run_cli('local', 'demo'))

    def test_project_lock_keeps_default(self):
        self.workspace.fixture()
        self.run_cli('use', 'demo@1.10.0')
        self.lock.write_text('{"node":"20.11.0"}')
        self.workspace.env['SHELL'] = '/usr/bin/true'
        self.versions()
        self.send(b'\t' + PAGE_DOWN + b'kkl')
        self.selected('1.2.0')
        self.assertEqual({'demo': '1.10.0'}, json.loads(self.active.read_text()))
        self.assertEqual({'node': '20.11.0', 'demo': '1.2.0'}, json.loads(self.lock.read_text()))

    def test_session_only_changes_child_shell(self):
        self.workspace.fixture()
        self.run_cli('use', 'demo@1.10.0')
        # Use a noninteractive shell probe to avoid reading any user startup scripts.
        probe = self.workspace.home / 'session-probe'
        probe.write_text('#!/bin/sh\nprintf "child: %s\\n" "$(demo)"\n')
        probe.chmod(0o700)
        self.workspace.env['SHELL'] = str(probe)
        self.versions()
        self.send(b'\rG' + PAGE_UP + b'jjjs')
        output = self.finish()
        self.assertEqual(0, self.child.returncode, output[-400:])
        self.assertIn(b'selected demo@2.0.0-rc1', output)
        self.assertIn(b'child: 2.0.0-rc1', output)
        self.assertEqual('1.10.0', self.run_cli('exec', '--', 'demo'))
        self.assertFalse(self.lock.exists())

    def test_back_preserves_selection_and_escape_exits(self):
        self.workspace.fixture()
        path = self.workspace.root / 'plugins/demo.json'
        plugin = json.loads(path.read_text())
        plugin['homepage'] = 'https://demo.invalid'
        path.write_text(json.dumps(plugin))
        self.versions()
        for back in (b'b', LEFT):
            self.send(b'\r\r\t' + back)
            self.read_until(b'https://demo.invalid')
            self.send(b's')
            self.check_versions()
        self.send(ESC)
        self.finish()
        self.assertEqual('', self.run_cli('local', 'demo'))

    def test_metadata_error_can_refresh(self):
        self.workspace.fixture()
        files = self.workspace.web.files
        releases = files.pop('/list')
        self.start()
        self.send(b'demo\rs')
        self.read_until(b'404')
        files['/list'] = releases
        self.send(b'\tR')
        self.check_versions()
        self.send(CTRL_C)
        self.finish()
        self.assertEqual('', self.run_cli('local', 'demo'))

    def test_refresh_keeps_selected_version_when_new_release_appears(self):
        self.workspace.fixture()
        self.versions()
        files = self.workspace.web.files
        releases = json.loads(files['/list'])
        releases.append({**releases[0], 'version': '1.11.0'})
        files['/list'] = json.dumps(releases).encode()
        self.send(b'\tjR')
        self.read_until(b'1.11.0')
        self.send(b'i')
        self.selected('1.2.0')

    def test_invalid_lock_still_allows_version_browsing(self):
        self.workspace.fixture()
        self.lock.write_text('{broken')
        self.versions()
        self.send(ESC)
        self.finish()
        self.assertEqual('{broken', self.lock.read_text())
        self.assertFalse(self.active.exists())

    def test_bad_checksum_keeps_default_and_restores_terminal(self):
        self.workspace.fixture()
        self.run_cli('use', 'demo@1.10.0')
        self.versions()
        self.send(b'0.0.1\ri')
        output = self.finish()
        self.assertNotEqual(0, self.child.returncode)
        self.assertIn(b'SHA-256', output)
        self.assertEqual('1.10.0', self.run_cli('exec', '--', 'demo'))
        self.assertNotIn('0.0.1', self.run_cli('local', 'demo'))


if __name__ == '__main__':
    unittest.main(verbosity=2)
