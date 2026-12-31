"""CLI acceptance tests. No network except the loopback fixture, no real user state."""
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
import tarfile
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

BIN = str(Path(os.environ.get('LSM_BIN', 'target/debug/lsm')).resolve())

class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        body = self.server.files.get(self.path)
        if body is None:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

class Commands(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name).resolve()
        self.root = self.home / '.lsm'
        self.project = self.home / 'project'
        self.project.mkdir()
        (self.root / 'plugins').mkdir(parents=True)
        self.env = {**os.environ, 'HOME': str(self.home), 'USERPROFILE': str(self.home),
                    'LSM_HOME': str(self.root), 'NO_PROXY': '*', 'no_proxy': '*'}
        for k in ('LSM_SESSION', 'LSM_SHELL', 'LSM_ACTIVE', 'LSM_BIN'):
            self.env.pop(k, None)

    def run_cli(self, *args, ok=True):
        result = subprocess.run([BIN, *args], env=self.env, cwd=self.project, stdin=subprocess.DEVNULL,
                                capture_output=True, text=True, timeout=25)
        self.assertEqual(result.returncode == 0, ok, (args, result.stdout, result.stderr))
        return result.stdout.strip() if ok else result.stderr.strip()

    def test_identity(self):
        self.assertIn('Usage: lsm', self.run_cli('--help'))
        self.assertTrue(self.run_cli('--version').startswith('lsm '))
        for shell in ('bash', 'zsh', 'fish', 'powershell'):
            script = self.run_cli('init', shell)
            self.assertIn('lsm', script)
            self.assertNotIn('.vmr', script)
        self.assertFalse((self.home / '.vmr').exists())

    def test_catalog(self):
        rows = json.loads(self.run_cli('plugins', '--json'))
        self.assertEqual(83, len({row['id'] for row in rows}))
        self.assertIn('latest', self.run_cli('search', 'rustup'))
        self.assertIn('latest', self.run_cli('s', 'rustup', '--range', '0,0'))

    def test_reference_command_names_and_flags(self):
        aliases = {'version': ['v'], 'use': ['u', 'h'], 'show': ['S'], 'search': ['s'],
                   'local': ['l'], 'installed-sdks': ['in'], 'installed-info': ['ii', 'list'],
                   'uninstall': ['uni', 'r', 'remove'], 'add-completions': ['ac'],
                   'nested-sessions': ['ns'], 'is-session-mode': ['ism', 'session-mode'],
                   'install-self': ['i', 'is'], 'uninstall-self': ['Uins'],
                   'set-proxy': ['sp'], 'set-reverse-proxy': ['sr', 'srp'],
                   'set-download-threads': ['st', 'sdt'], 'toggle-customed-mirrors': ['tm', 'tcm']}
        for name, commands in aliases.items():
            help_text = self.run_cli(name, '--help')
            for command in commands:
                self.assertEqual(help_text, self.run_cli(command, '--help'))
        for flag in ('--install-by-conda', '--enable-locked-version', '--lock-version', '--session-only'):
            self.assertIn(flag, self.run_cli('u', '--help'))
        self.assertIn('--search-by-conda', self.run_cli('s', '--help'))
        self.assertIn('https://nodejs.org', self.run_cli('S'))
        self.assertIn('global mode', self.run_cli('ism'))
        self.assertEqual('enabled', self.run_cli('ns'))
        self.assertEqual('disabled', self.run_cli('nested'))
        self.assertEqual('', self.run_cli('h', '-E'))

    def test_reference_switch_and_inventory(self):
        self.fixture()
        self.assertIn('installer', self.run_cli('s', 'demo'))
        self.run_cli('u', 'demo@1.2.0')
        self.run_cli('h', 'demo@1.10.0', '--lock-version')
        self.assertIn('1.10.0<current>', self.run_cli('l', 'demo'))
        self.assertEqual('demo', self.run_cli('in'))
        self.assertEqual('demo', self.run_cli('local'))
        self.assertEqual(self.run_cli('ii'), self.run_cli('list'))
        self.assertIn(self.run_cli('ii'), ['demo: 1.10.0, 1.2.0', 'demo: 1.2.0, 1.10.0'])
        self.run_cli('remove', 'demo@1.2.0')
        self.run_cli('uni', 'demo@all')
        self.assertEqual('', self.run_cli('in'))

    def test_windows_only_github_tools_do_not_need_network_on_unix(self):
        self.fixture()
        self.run_cli('sp', f'http://127.0.0.1:{self.web.server_port}')
        for name in ('gsudo', 'git-win'):
            for target in ('linux-x64', 'macos-arm64'):
                with self.subTest(name=name, target=target):
                    error = self.run_cli('search', name, '--target', target, '--json', ok=False)
                    self.assertIn('no published package', error)
                    self.assertNotIn('github.com', error)

    def test_reference_network_configuration(self):
        self.run_cli('st', '3')
        self.run_cli('sp', 'http://127.0.0.1:1234')
        self.run_cli('srp', 'https://mirror.example.org/files/')
        self.run_cli('sr', 'http://insecure.invalid/', ok=False)
        self.run_cli('sp', 'http://user:password@example.org/', ok=False)
        self.assertIn('enabled', self.run_cli('tcm'))
        self.assertIn('disabled', self.run_cli('tm'))
        cfg = json.loads((self.root/'network.json').read_text())
        self.assertEqual(3, cfg['threads'])
        self.assertEqual('http://127.0.0.1:1234', cfg['proxy'])
        self.assertEqual('https://mirror.example.org/files/', cfg['reverse_proxy'])
        self.run_cli('sp', 'off')
        self.run_cli('sr', 'off')
        self.run_cli('sdt', '1')
        self.fixture()
        self.run_cli('u', 'demo@1.2.0')

    @unittest.skipUnless(os.name == 'posix', 'temporary Unix shell profile')
    def test_reference_self_install_and_completions(self):
        self.env.update(SHELL='/bin/zsh', ZDOTDIR=str(self.home/'zsh'))
        self.run_cli('i')
        exe = self.home/'.local/bin/lsm'
        self.assertTrue(exe.is_file())
        self.run_cli('ac')
        self.run_cli('add-completions')
        profile = self.home/'zsh/.zshrc'
        self.assertEqual(profile.read_text().count('lsm completion zsh'), 1)
        self.assertIn('lsm init zsh', profile.read_text())
        profile.write_text('export KEEP=1\n' + profile.read_text())
        self.fixture()
        self.run_cli('u','demo@1.2.0')
        (self.root/'cache'/'unmanaged.txt').write_text('keep')
        downloads = self.root/'cache/downloads/demo'
        (downloads/'notes.txt').write_text('keep')
        if sys.platform == 'darwin':
            self.env['SHELL'] = '/bin/bash'
        self.run_cli('Uins')
        self.assertFalse(exe.exists())
        self.assertEqual(profile.read_text().strip(), 'export KEEP=1')
        self.assertTrue((self.root/'plugins').is_dir())
        self.assertFalse((self.root/'installed/demo/1.2.0').exists())
        self.assertEqual([file.name for file in downloads.iterdir()], ['notes.txt'])
        self.assertEqual((self.root/'cache'/'unmanaged.txt').read_text(),'keep')

    def test_help_groups_update_and_noninteractive_output(self):
        help_text=self.run_cli('--help')
        self.assertIn('工具与版本',help_text)
        self.assertIn('lsm update',help_text)
        self.assertIn('--check',self.run_cli('update','--help'))
        self.assertNotIn('\x1b',help_text)
        self.assertIn('tool@version',self.run_cli('use','demo',ok=False))
        self.fixture()
        proc = subprocess.run([BIN,'u','demo@1.2.0'],env=self.env,cwd=self.project,
                              stdin=subprocess.DEVNULL,capture_output=True,check=True)
        self.assertNotIn(b'\x1b', proc.stdout + proc.stderr)
        self.assertNotIn('取消下载'.encode(), proc.stdout + proc.stderr)

    def test_parallel_download_and_range_fallback(self):
        self.fixture()
        self.run_cli('st','3')
        requests=[]
        bad=False
        class Parts(Fixture):
            def do_GET(handler):
                data=handler.server.files[handler.path]
                byte_range=handler.headers.get('Range')
                if byte_range:
                    requests.append(byte_range)
                if byte_range and not bad:
                    start,end=map(int,byte_range.split('=')[1].split('-'))
                    handler.send_response(206)
                    handler.send_header('Content-Range',f'bytes {start}-{end}/{len(data)}')
                    data=data[start:end+1]
                else:
                    handler.send_response(200)
                handler.send_header('ETag','"immutable"')
                handler.send_header('Accept-Ranges','bytes')
                handler.send_header('Content-Length',str(len(data)))
                handler.end_headers()
                try:
                    handler.wfile.write(data)
                except (BrokenPipeError,ConnectionResetError):
                    pass
        self.web.RequestHandlerClass=Parts
        releases=json.loads(self.web.files['/list'])
        for row in releases[:2]:
            path='/'+row['version']+'.tar.gz'
            self.web.files[path]+=b'\x00'*(3*1024*1024)
            row['sha256']=hashlib.sha256(self.web.files[path]).hexdigest()
        self.web.files['/list']=json.dumps(releases).encode()
        for bad,version in [(False,'1.2.0'),(True,'1.10.0')]:
            requests.clear()
            self.run_cli('u','demo@'+version)
            self.assertEqual(version,self.run_cli('l','demo','-c'))
            self.assertGreaterEqual(len(requests),1)

    def fixture(self):
        web = ThreadingHTTPServer(('127.0.0.1', 0), Fixture)
        web.files = {}
        self.web = web
        thread = threading.Thread(target=web.serve_forever, daemon=True)
        thread.start()
        self.addCleanup(web.server_close)
        self.addCleanup(web.shutdown)
        base = f'http://127.0.0.1:{web.server_port}'
        releases = []
        for ver in ('1.2.0', '1.10.0', '2.0.0-rc1', '0.0.1'):
            data = io.BytesIO()
            with tarfile.open(fileobj=data, mode='w:gz') as archive:
                info = tarfile.TarInfo('demo-' + ver + '/bin/demo')
                body = ('#!/bin/sh\necho ' + ver + '\n').encode()
                info.mode, info.size = 0o755, len(body)
                archive.addfile(info, io.BytesIO(body))
            path = '/' + ver + '.tar.gz'
            web.files[path] = data.getvalue()
            checksum = hashlib.sha256(web.files[path]).hexdigest() if ver!='0.0.1' else '0'*64
            releases.append({'version': ver, 'url':base+path, 'sha256':checksum})
        web.files['/list'] = json.dumps(releases).encode()
        (self.root / 'plugins/demo.json').write_text(json.dumps(
            {'id':'demo', 'name':'Demo', 'kind':'json', 'source':base+'/list'}))

    def test_flat_installation(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0', '--require-checksum')
        folder = self.root / 'installed/demo/1.2.0'
        self.assertTrue((folder / 'bin/demo').is_file(), 'expected executable directly under version/bin')
        self.assertEqual({'.installed.json', 'bin'}, {p.name for p in folder.iterdir()})
        self.assertEqual('flat', json.loads((folder / '.installed.json').read_text())['layout'])
        self.assertTrue((self.root / 'plugins/demo.json').is_file())
        self.assertIn(str(folder / 'bin'), json.loads(self.run_cli('env', '--json'))['PATH'].split(os.pathsep))
        self.assertNotIn('layout', json.loads(self.run_cli('local', '--json'))[0])

    def test_legacy_and_flat_versions_share_a_store(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        versions = self.root / 'installed/demo'
        old = versions / '1.10.0'
        old_bin = old / 'payload/demo-1.10.0/bin'
        old_bin.mkdir(parents=True)
        (old_bin / 'demo').write_text('existing installation')
        record = json.loads((versions / '1.2.0/.installed.json').read_text())
        for key in ('layout', 'verified', 'manual_env'):
            record.pop(key, None)
        record['version'] = old.name
        manifest = old / '.installed.json'
        manifest.write_text(json.dumps(record))
        before = manifest.read_bytes()
        self.web.files.clear()
        for version, bindir in [('1.10.0', old_bin), ('1.2.0', versions / '1.2.0/bin')]:
            self.run_cli('use', 'demo@' + version)
            self.assertIn(str(bindir), json.loads(self.run_cli('env', '--json'))['PATH'].split(os.pathsep))
        self.run_cli('export')
        self.run_cli('use', 'demo@1.10.0')
        self.run_cli('import')
        self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))
        self.assertEqual(before, manifest.read_bytes())
        self.run_cli('r', 'demo@1.2.0')
        self.assertFalse((versions / '1.2.0').exists())
        self.assertEqual('existing installation', (old_bin / 'demo').read_text())
        self.run_cli('r', 'demo@1.10.0')
        self.assertFalse(old.exists())

    def test_missing_legacy_payload_is_not_a_flat_installation(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        folder = self.root / 'installed/demo/1.2.0'
        manifest = folder / '.installed.json'
        record = json.loads(manifest.read_text())
        record.pop('layout', None)
        manifest.write_text(json.dumps(record))
        self.assertIn('invalid installation', self.run_cli('env', '--json', ok=False))
        (folder / 'payload').mkdir()
        (folder / 'payload/.DS_Store').touch()
        self.assertIn('empty installation', self.run_cli('use', 'demo@1.2.0', ok=False))
        record['layout'] = 'unknown'
        manifest.write_text(json.dumps(record))
        self.assertIn('invalid JSON', self.run_cli('env', '--json', ok=False))

    def test_conda_reports_the_selected_layout_after_mode_changes(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        folder = self.root / 'installed/demo/1.2.0'
        manifest = folder / '.installed.json'
        record = json.loads(manifest.read_text())
        record.update(pixi=True, source='conda-forge/demo')
        for legacy in (False, True):
            root = folder
            if legacy:
                record.pop('layout')
                root = folder / 'payload'
                root.mkdir()
                (folder / 'bin').rename(root / 'bin')
            manifest.write_text(json.dumps(record))
            self.assertIn(f'{root}，', self.run_cli('use', '-c', 'demo@1.2.0'))
            self.run_cli('use', '-p', 'demo@1.2.0')
            self.assertEqual(record.get('layout'), json.loads(manifest.read_text()).get('layout'))
            self.assertIn(str(root / 'bin'), json.loads(self.run_cli('env', '--json'))['PATH'].split(os.pathsep))

    @unittest.skipIf(os.name == 'nt', 'POSIX vendor installer fixture')
    def test_setup_uses_the_recorded_layout(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        demo = self.root / 'installed/demo/1.2.0'
        record = json.loads((demo / '.installed.json').read_text())
        script = b'mkdir -p "$3/bin" && touch "$3/bin/conda"\n'
        record.update(id='miniconda', verified=True, sha256=hashlib.sha256(script).hexdigest())
        for version in ('1', '2'):
            folder = self.root / 'installed/miniconda' / version
            root = folder
            if version == '2':
                record.pop('layout')
                root = folder / 'payload'
            root.mkdir(parents=True)
            (root / 'Miniconda3.sh').write_bytes(script)
            (folder / '.installed.json').write_text(json.dumps(dict(record, version=version)))
            self.run_cli('use', 'miniconda@' + version)
            self.run_cli('setup', 'miniconda')
            self.assertTrue((root / '.ready').is_file())
            self.assertTrue((root / 'runtime/bin/conda').is_file())
            paths = json.loads(self.run_cli('env', '--json'))['PATH'].split(os.pathsep)
            self.assertIn(str(root / 'runtime/bin'), paths)

    def test_export_import_restores_multiple_versions_in_fresh_home(self):
        self.fixture()
        self.run_cli('use','demo@1.10.0')
        self.run_cli('use','demo@1.2.0')
        self.run_cli('export')
        file = self.project/'lsm-export.json'
        raw = file.read_text()
        self.assertNotIn(str(self.home),raw)
        self.assertNotIn('http:',raw)
        rows = json.loads(raw)['tools']
        self.assertEqual({r['version']:r['selected'] for r in rows}, {'1.2.0':True, '1.10.0':False})
        self.run_cli('export',ok=False)
        self.run_cli('export','--force')
        self.assertEqual(file.read_text(),raw)
        target = self.home/'clean user'
        self.env['LSM_HOME'] = str(target)
        shutil.copytree(self.root/'plugins',target/'plugins')
        self.assertIn('demo@1.2.0', self.run_cli('import','--dry-run'))
        self.assertEqual([],json.loads(self.run_cli('local','--json')))
        self.run_cli('import','--require-checksum')
        self.assertEqual('1.2.0',self.run_cli('local','demo','-c'))
        self.assertEqual(2,len(json.loads(self.run_cli('local','--json'))))
        self.web.files.clear()
        self.run_cli('import')
        self.run_cli('export','copied file.json')
        self.assertEqual((self.project/'copied file.json').read_text(),raw)

    def test_import_checks_installed_backend_before_changing_anything(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        self.run_cli('export')
        path = self.project / 'lsm-export.json'
        inventory = json.loads(path.read_text())
        record = inventory['tools'][0]
        # A second machine already has the same ID/version via explicit Conda.
        manifest = self.root / 'installed/demo/1.2.0/.installed.json'
        local = json.loads(manifest.read_text())
        local.update(pixi=True, source='conda-forge/demo', manual_env=True)
        manifest.write_text(json.dumps(local))
        active = self.root / 'active.json'
        active.write_text('{}')
        original = manifest.read_bytes()
        inventory['tools'].insert(0, dict(record, version='1.10.0', selected=False))
        path.write_text(json.dumps(inventory))
        for flags in (('--dry-run',), ()):
            with self.subTest(flags=flags):
                message = self.run_cli('import', *flags, ok=False)
                self.assertIn('demo@1.2.0', message)
                self.assertFalse((self.root / 'installed/demo/1.10.0').exists())
                self.assertEqual(manifest.read_bytes(), original)
                self.assertEqual(active.read_text(), '{}')
        # Explicit pixi may reuse the same Conda package and switch PATH mode.
        inventory['tools'] = [dict(record, backend='pixi')]
        path.write_text(json.dumps(inventory))
        self.run_cli('import')
        self.assertFalse(json.loads(manifest.read_text())['manual_env'])
        self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))

    def test_import_checks_backend_after_latest_resolution(self):
        self.fixture()
        self.run_cli('use', 'demo@1.10.0')
        self.run_cli('use', 'demo@1.2.0')
        path = self.project / 'lsm-export.json'
        entry = dict(id='demo', version='latest', backend='plugin', selected=True)
        path.write_text(json.dumps(dict(schema=1, tools=[entry])))

        # The version resolved by latest is installed through a different backend.
        manifest = self.root / 'installed/demo/1.10.0/.installed.json'
        native = manifest.read_bytes()
        local = json.loads(native)
        local.update(pixi=True, source='conda-forge/demo', manual_env=True)
        manifest.write_text(json.dumps(local))
        original = manifest.read_bytes()
        self.run_cli('import', '--dry-run')
        message = self.run_cli('import', ok=False)
        self.assertIn('incompatible installation demo@1.10.0', message)
        self.assertEqual(manifest.read_bytes(), original)
        self.assertEqual(self.run_cli('local', 'demo', '-c'), '1.2.0')

        # A matching installation can be selected without fetching the archive again.
        manifest.write_bytes(native)
        self.web.files.clear()
        self.run_cli('import')
        self.assertEqual(self.run_cli('local', 'demo', '-c'), '1.10.0')

    def test_import_rejects_duplicate_after_resolution(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        path = self.project / 'lsm-export.json'
        alias = dict(id='demo', version='latest', backend='plugin', selected=True)
        exact = dict(alias, version='1.10.0', selected=False)
        for pair in ([alias, exact], [exact, alias]):
            with self.subTest(first=pair[0]['version']):
                path.write_text(json.dumps(dict(schema=1, tools=pair)))
                self.run_cli('import', '--dry-run')
                self.assertIn('duplicate version demo@1.10.0', self.run_cli('import', ok=False))
                self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))

        # A concrete version different from the resolved alias remains valid.
        path.write_text(json.dumps(dict(schema=1, tools=[alias, dict(exact, version='1.2.0')])))
        self.run_cli('import')
        self.assertEqual('1.10.0', self.run_cli('local', 'demo', '-c'))

    def test_pixi_alias_preserves_package_on_reuse(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        self.run_cli('use', 'demo@1.10.0')
        (self.root / 'plugins/demo.json').write_text(json.dumps(
            dict(id='demo', name='Demo', kind='pixi', source='lua')))
        for version in ('1.2.0', '1.10.0'):
            record = self.root / 'installed/demo' / version / '.installed.json'
            data = json.loads(record.read_text())
            record.write_text(json.dumps(dict(data, pixi=True, source='conda-forge/lua')))
        before = self.root / 'installed/demo/1.2.0/.installed.json'
        original = before.read_bytes()
        for flag in ('-p', '-c'):
            with self.subTest(flag=flag):
                self.assertIn('different', self.run_cli('use', 'demo@1.2.0', flag, ok=False))
                self.assertEqual(original, before.read_bytes())
                self.assertEqual('1.10.0', self.run_cli('local', 'demo', '-c'))
        self.run_cli('freeze', 'tools.txt')
        lines = (self.project / 'tools.txt').read_text().splitlines()
        self.assertEqual(['demo@1.2.0', 'demo@1.10.0'], lines)
        self.run_cli('use', '-f', 'tools.txt')
        self.run_cli('export')
        self.run_cli('import', '--dry-run')
        self.run_cli('import')
        self.assertEqual('1.10.0', self.run_cli('local', 'demo', '-c'))

    def test_export_alias_without_definition_preserves_plugin(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        manifest = self.root / 'installed/demo/1.2.0/.installed.json'
        data = json.loads(manifest.read_text())
        manifest.write_text(json.dumps(dict(data, pixi=True, source='conda-forge/lua')))
        definition = self.root / 'plugins/demo.json'
        definition.unlink()
        self.run_cli('export')
        path = self.project / 'lsm-export.json'
        self.assertEqual('plugin', json.loads(path.read_text())['tools'][0]['backend'])
        definition.write_text(json.dumps(dict(id='demo', name='Demo', kind='pixi', source='lua')))
        self.run_cli('import', '--dry-run')
        self.run_cli('import')
        self.run_cli('export', 'again.json')
        self.assertEqual(path.read_bytes(), (self.project / 'again.json').read_bytes())

    def test_finder_metadata_in_installation_tree(self):
        self.fixture()
        self.run_cli('use', 'demo@1.10.0')
        self.run_cli('use', 'demo@1.2.0')
        installed = self.root / 'installed'
        metadata = [installed / '.DS_Store', installed / 'demo/.DS_Store']
        for path in metadata:
            path.write_bytes(b'Finder')

        self.assertEqual(['1.10.0', '1.2.0<current>'], self.run_cli('l', 'demo').splitlines())
        self.assertEqual('1.2.0', self.run_cli('l', 'demo', '-c'))
        self.assertEqual('demo: 1.10.0, 1.2.0', self.run_cli('list'))
        self.run_cli('export')
        rows = json.loads((self.project / 'lsm-export.json').read_text())['tools']
        self.assertEqual([('demo', '1.10.0', False), ('demo', '1.2.0', True)],
                         [(r['id'], r['version'], r['selected']) for r in rows])
        self.run_cli('r', 'demo@all')
        self.assertEqual('', self.run_cli('l', 'demo'))
        self.assertEqual([], json.loads(self.run_cli('local', '--json')))
        for path in metadata:
            self.assertEqual(b'Finder', path.read_bytes())

    def test_finder_name_does_not_hide_unsafe_entries(self):
        self.run_cli('l', '.DS_Store', ok=False)
        directory = self.root / 'installed/jdk'
        directory.mkdir(parents=True, exist_ok=True)
        for name in ('.DS_Store', '.other'):
            path = directory / name
            path.mkdir()
            self.run_cli('l', 'jdk', ok=False)
            path.rmdir()
        (directory / '.other').touch()
        self.run_cli('list', ok=False)
        (directory / '.other').unlink()
        if os.name != 'nt':
            outside = self.home / 'outside'
            outside.write_text('untouched')
            (directory / '.DS_Store').symlink_to(outside)
            self.run_cli('l', 'jdk', ok=False)
            self.assertEqual('untouched', outside.read_text())

    def test_finder_only_installation_is_not_reusable(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        folder = self.root / 'installed/demo/1.2.0'
        shutil.rmtree(folder / 'bin')
        (folder / '.DS_Store').touch()
        self.assertIn('empty installation', self.run_cli('use', 'demo@1.2.0', ok=False))
        self.run_cli('r', 'demo@1.2.0')

    def test_project_activation_rejects_unusable_installations(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0', '-l')
        lock = self.project / '.lsm.lock'
        original = lock.read_bytes()
        folder = self.root / 'installed/demo/1.2.0'
        for problem in ('empty installation', 'wrong host'):
            self.assertEqual('demo@1.2.0 installed', self.run_cli('cdhook'))
            if problem == 'empty installation':
                shutil.rmtree(folder / 'bin')
                (folder / '.DS_Store').touch()
            else:
                record = folder / '.installed.json'
                data = json.loads(record.read_text())
                data['platform'] = 'other-platform'
                record.write_text(json.dumps(data))
            for args in [('cdhook',), ('cdhook', '--install'), ('use', '-E'),
                         ('env', '--json'), ('exec', '--', 'demo')]:
                error = self.run_cli(*args, ok=False)
                self.assertIn(problem, error)
                self.assertIn('demo@1.2.0', error)
            checks = json.loads(self.run_cli('doctor', '--json'))['checks']
            self.assertEqual('WARN', next(r['status'] for r in checks if r['check'] == 'demo'))
            self.assertEqual(original, lock.read_bytes())
            self.run_cli('r', 'demo@1.2.0')
            self.assertEqual('demo@1.2.0 missing', self.run_cli('cdhook'))
            self.run_cli('cdhook', '--install')
            self.assertEqual('1.2.0', self.run_cli('exec', '--', 'demo'))
            self.assertEqual(original, lock.read_bytes())

    def test_empty_installation_is_not_reused_and_can_be_repaired(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        self.run_cli('export')
        self.run_cli('use', 'demo@1.10.0')
        folder = self.root / 'installed/demo/1.2.0'
        shutil.rmtree(folder / 'bin')
        for args in [('import', '--dry-run'), ('import',), ('use', 'demo@1.2.0')]:
            with self.subTest(args=args):
                self.assertIn('demo@1.2.0', self.run_cli(*args, ok=False))
                self.assertEqual('1.10.0', self.run_cli('local', 'demo', '-c'))
        self.run_cli('r', 'demo@1.2.0')
        self.run_cli('import')
        self.assertTrue((folder / 'bin/demo').is_file())
        self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))

    def test_import_reuses_literal_latest_offline(self):
        self.fixture()
        release = json.loads(self.web.files['/list'])[0]
        self.web.files['/list'] = json.dumps([dict(release, version='latest')]).encode()
        self.run_cli('use', 'demo@latest')
        self.run_cli('export')
        shutil.rmtree(self.root / 'cache')
        self.web.files.clear()
        self.assertIn('复用 demo@latest', self.run_cli('import', '--dry-run'))
        self.run_cli('import')
        self.assertEqual('latest', self.run_cli('local', 'demo', '-c'))

    def test_export_import_project_selection_and_unselected_versions(self):
        self.fixture()
        self.run_cli('u','demo@1.2.0')
        self.run_cli('u','demo@1.10.0','-l')
        self.run_cli('export','project.json')
        lock=self.project/'.lsm.lock'
        self.run_cli('import','project.json')
        self.assertEqual({'demo':'1.10.0'},json.loads(lock.read_text()))
        lock.unlink()
        self.assertEqual('1.10.0',self.run_cli('local','demo','-c'))
        self.run_cli('r','demo@1.10.0')
        self.run_cli('export','unselected.json')
        self.run_cli('r','demo@all')
        self.run_cli('import','unselected.json')
        self.assertEqual('',self.run_cli('local','demo','-c'))
        self.assertIn('1.2.0',self.run_cli('local','demo'))
        self.run_cli('u','demo@1.10.0')
        self.run_cli('import','unselected.json')
        self.assertEqual('1.10.0',self.run_cli('local','demo','-c'))

    def test_import_rejects_invalid_data_and_preserves_active_on_failure(self):
        self.fixture()
        self.run_cli('export')
        self.run_cli('import')
        self.run_cli('u','demo@1.2.0')
        active=self.root/'active.json'
        original=active.read_bytes()
        self.run_cli('export','--force')
        path=self.project/'lsm-export.json'
        record=json.loads(path.read_text())['tools'][0]
        other=dict(record,version='1.10.0')
        for tools in [[other,record], [other,dict(other,selected=False)], [other,dict(record,id='../bad')],
                      [dict(record,version='all')],[dict(record,url='https://example.org')],
                      [dict(record,backend='unknown')]]:
            path.write_text(json.dumps({'schema':1,'tools':tools}))
            self.run_cli('import',ok=False)
            self.assertEqual(1,len(json.loads(self.run_cli('local','--json'))))
        for bad in ('{}','{','{"schema":2,"tools":[]}', 'x'*1048577):
            path.write_text(bad)
            self.run_cli('import',ok=False)
        for version in ('0.0.1','9.9.9'):
            path.write_text(json.dumps({'schema':1,'tools':[other,dict(record,version=version,selected=False)]}))
            self.run_cli('import',ok=False)
            self.assertEqual(active.read_bytes(),original)
        if os.name != 'nt':
            link=self.project/'link'
            link.symlink_to(path)
            self.run_cli('import','link',ok=False)
            self.run_cli('export','--force','link',ok=False)

    def test_switch_freeze_and_uninstall(self):
        self.fixture()
        self.run_cli('use','demo@latest')
        self.assertEqual('1.10.0', self.run_cli('local','demo','-c'))
        self.run_cli('use','demo@1.2.0')
        if os.name != 'nt':
            self.assertEqual('1.2.0', self.run_cli('exec','--','demo'))
        self.run_cli('freeze','tools.txt')
        self.run_cli('uninstall','demo@all')
        self.assertEqual('', self.run_cli('local','demo','-c'))
        self.run_cli('use','-f','tools.txt')
        self.assertEqual('1.2.0', self.run_cli('local','demo','-c'))
        self.assertIn('1.10.0', self.run_cli('local','demo'))
        self.run_cli('uninstall','demo@1.2.0')
        self.assertNotIn('1.2.0', self.run_cli('local','demo'))

    @unittest.skipIf(os.name == 'nt', 'fixture uses a POSIX shell executable')
    def test_matrix_installs_two_versions_and_switches_back(self):
        from install_matrix import sample, version_cycle
        self.fixture()
        self.root.rename(self.home / 'lsm')
        self.project.rename(self.home / 'work')
        self.env['LSM_HOME'] = str(self.home / 'lsm')
        self.assertEqual(('latest',), version_cycle(''))
        for pair in ('1.2.0,1.2.0', 'latest,1.2.0', '1,', '1,2,3'):
            with self.assertRaises(ValueError):
                version_cycle(pair)
        steps = version_cycle('1.2.0,1.10.0')
        records = [sample(Path(BIN), self.home, 'demo', step, self.env, None, True)
                   for step in steps]
        self.assertTrue(all(r['launched'] for r in records), records)
        self.assertEqual(['1.2.0', '1.10.0', '1.2.0'], [r['output'] for r in records])
        self.assertEqual(records[0]['sha256'], records[2]['sha256'])
        self.assertNotEqual(records[0]['sha256'], records[1]['sha256'])

    def test_matrix_inventory_installs_missing_and_restores_selection(self):
        from install_matrix import inventory_cycle
        self.fixture()
        self.root.rename(self.home / 'lsm')
        self.project.rename(self.home / 'work')
        self.env['LSM_HOME'] = str(self.home / 'lsm')
        steps = ('1.2.0', '1.10.0', '1.2.0')
        records = inventory_cycle(Path(BIN), self.home, 'demo', steps, self.env, None)
        self.assertEqual([r['output'] for r in records], list(steps))
        self.assertTrue(records[-1]['inventory_restored'])
        self.assertEqual([r['version'] for r in records], list(steps))

    def test_sha512_is_checked_before_installation(self):
        self.fixture()
        releases = json.loads(self.web.files['/list'])
        for row in releases:
            ver = row['version']
            body = self.web.files['/' + ver + '.tar.gz']
            del row['sha256']
            row['sha512'] = hashlib.sha512(body).hexdigest().upper()
        releases[1]['sha512'] = '0' * 128
        self.web.files['/list'] = json.dumps(releases).encode()
        self.run_cli('use', 'demo@1.2.0', '--require-checksum')
        self.assertIn('SHA-512', self.run_cli('use', 'demo@1.10.0', ok=False))
        self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))
        self.assertFalse((self.root/'installed'/'demo'/'1.10.0').exists())

    def test_lock_preserves_other_tools(self):
        self.fixture()
        lock = self.project / '.lsm.lock'
        lock.write_text('{"node":"20.11.0"}')
        self.run_cli('use','-l','demo@1.2.0')
        self.assertEqual({'node':'20.11.0','demo':'1.2.0'}, json.loads(lock.read_text()))
        self.assertFalse((self.project / '.vmr.lock').exists())

    def test_bad_checksum_leaves_active(self):
        self.fixture()
        self.run_cli('use','demo@1.2.0')
        self.assertIn('SHA-256', self.run_cli('use','demo@0.0.1',ok=False))
        self.assertEqual('1.2.0', self.run_cli('local','demo','-c'))
        self.assertNotIn('0.0.1', self.run_cli('local','demo'))

    def test_invalid_names(self):
        for spec in ('../outside@all','tool@..','tool/part@1','demo@a:b','demo@1/2','node@'):
            self.run_cli('uninstall',spec,ok=False)
        self.assertFalse((self.home / '.vmr').exists())

    def add_archive(self, name, data, digest=True):
        base = f'http://127.0.0.1:{self.web.server_port}'
        self.web.files['/' + name] = data
        record = {'version':'3.0', 'url':base+'/'+name}
        if digest:
            record['sha256'] = hashlib.sha256(data).hexdigest()
        self.web.files['/list'] = json.dumps([record]).encode()

    def test_bad_archive(self):
        self.fixture()
        for kind in ('parent', 'symlink', 'hardlink', 'zip', 'zip_windows'):
            content = io.BytesIO()
            if kind.startswith('zip'):
                with zipfile.ZipFile(content, 'w') as z:
                    z.writestr('normal','regular')
                    z.writestr('../outside' if kind=='zip' else '..\\outside','forbidden')
                name = 'bad.zip'
            else:
                with tarfile.open(fileobj=content, mode='w:gz') as ar:
                    normal=tarfile.TarInfo('normal')
                    normal.size=1
                    ar.addfile(normal,io.BytesIO(b'a'))
                    bad=tarfile.TarInfo('../outside' if kind=='parent' else 'link')
                    if kind!='parent':
                        bad.type=tarfile.SYMTYPE if kind=='symlink' else tarfile.LNKTYPE
                        bad.linkname='../../outside'
                    ar.addfile(bad)
                name = 'bad.tar.gz'
            self.add_archive(name,content.getvalue())
            self.run_cli('use','-n','demo@3.0',ok=False)
            self.assertFalse((self.root/'installed/demo/3.0').exists())
            self.assertFalse((self.root/'outside').exists())
            self.assertFalse(any(self.root.glob('.install-*')))

    def test_archive_preserves_tool_directories_and_bundles(self):
        self.fixture()
        folder = self.root / 'installed/demo/3.0'
        for name, expected in [
            ('demo-3.0/bin/demo', 'bin/demo'),
            ('jdk-3.jdk/bin/java', 'bin/java'),
            ('Contents/Home/bin/java', 'Contents/Home/bin/java'),
            ('Demo.app/Contents/Resources/app/bin/demo', 'Demo.app/Contents/Resources/app/bin/demo'),
            ('Demo.app/Contents/MacOS/demo', 'Demo.app/Contents/MacOS/demo'),
            ('demo.jdk/Contents/Home/bin/java', 'demo.jdk/Contents/Home/bin/java'),
            ('bin/demo', 'bin/demo'),
            ('Scripts/demo.exe', 'Scripts/demo.exe'),
            ('tools/bin/demo', 'tools/bin/demo'),
            ('demo', 'demo'),
        ]:
            with self.subTest(name=name):
                archive = io.BytesIO()
                with zipfile.ZipFile(archive, 'w') as z:
                    z.writestr(name, 'program')
                    z.writestr('.DS_Store', 'finder')
                    z.writestr('__MACOSX/._extra', 'metadata')
                self.add_archive('demo.zip', archive.getvalue())
                self.run_cli('use', '-n', 'demo@3.0')
                try:
                    self.assertEqual('program', (folder / expected).read_text())
                    paths = json.loads(self.run_cli('env', '--json'))['PATH'].split(os.pathsep)
                    self.assertIn(str((folder / expected).parent), paths)
                finally:
                    self.run_cli('r', 'demo@3.0')

    def test_archive_manifest_collisions_never_replace_the_selection(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        for path in ('.installed.json', 'demo-3/.installed.json'):
            archive = io.BytesIO()
            with zipfile.ZipFile(archive, 'w') as z:
                z.writestr(path, 'untrusted')
                z.writestr('demo-3/bin/demo', 'program')
            self.add_archive('demo.zip', archive.getvalue())
            self.assertIn('already exists', self.run_cli('use', '-n', 'demo@3.0', ok=False))
            self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))
            self.assertFalse((self.root / 'installed/demo/3.0').exists())
            self.assertFalse(any(self.root.glob('.install-*')))

    @unittest.skipIf(os.name == 'nt', 'Windows materializes file links as copies')
    def test_strip_wrapper_only_if_relative_links_stay_inside(self):
        self.fixture()
        folder = self.root / 'installed/demo/3.0'
        for target, expected in [('../lib/demo', folder), ('../../sdk/lib/demo', folder / 'sdk')]:
            data = io.BytesIO()
            with tarfile.open(fileobj=data, mode='w:gz') as ar:
                file = tarfile.TarInfo('sdk/lib/demo')
                file.size = 2
                ar.addfile(file, io.BytesIO(b'ok'))
                link = tarfile.TarInfo('sdk/bin/demo')
                link.type, link.linkname = tarfile.SYMTYPE, target
                ar.addfile(link)
            self.add_archive('demo.tar.gz', data.getvalue())
            self.run_cli('use', '-n', 'demo@3.0')
            self.assertEqual((expected / 'bin/demo').resolve(strict=True), expected / 'lib/demo')
            self.assertIn(str(expected / 'bin'), json.loads(self.run_cli('env', '--json'))['PATH'].split(os.pathsep))
            self.run_cli('r', 'demo@3.0')

    def test_unverified_and_existing_wrong_digest(self):
        self.fixture()
        data=io.BytesIO()
        with zipfile.ZipFile(data,'w') as z:
            z.writestr('demo/bin/demo','demo')
        self.add_archive('demo.zip',data.getvalue(),digest=False)
        self.assertIn('SHA-256',self.run_cli('use','demo@3.0','--require-checksum',ok=False))
        self.run_cli('use','demo@3.0')
        self.assertIn('unverified',self.run_cli('use','demo@3.0','--require-checksum',ok=False))
        self.assertEqual('3.0',self.run_cli('local','demo','-c'))

    def test_invalid_project_json(self):
        self.fixture()
        lock=self.project/'.lsm.lock'
        for raw in ('{','[]','{"node":"../etc"}','{"tool":"x@y"}'):
            lock.write_text(raw)
            self.run_cli('use','-l','demo@1.2.0',ok=False)
            self.assertEqual(raw,lock.read_text())
            self.assertFalse((self.root/'installed/demo/1.2.0').exists())

    def test_unmanaged_is_not_deleted(self):
        unmanaged=self.root/'installed/demo/1.2.0'
        unmanaged.mkdir(parents=True)
        marker=unmanaged/'user.txt'
        marker.write_text('keep')
        self.run_cli('uninstall','demo@all',ok=False)
        self.assertEqual('keep',marker.read_text())
        self.run_cli('uninstall','demo',ok=False)
        dst=self.project/'tools.txt'
        dst.write_text('keep')
        self.run_cli('freeze','tools.txt',ok=False)
        self.assertEqual('keep',dst.read_text())

    @unittest.skipIf(os.name=='nt','Windows symlinks require developer mode')
    def test_symlinks_in_managed_paths(self):
        self.fixture()
        outside=self.home/'outside'
        outside.mkdir()
        (self.root/'installed').mkdir(exist_ok=True)
        (self.root/'installed/demo').symlink_to(outside)
        self.run_cli('use','demo@1.2.0',ok=False)
        self.run_cli('uninstall','demo@all',ok=False)
        self.assertEqual([],list(outside.iterdir()))
        target=self.home/'important'
        target.write_text('{}')
        (self.project/'.lsm.lock').symlink_to(target)
        self.run_cli('use','-l','demo@1.2.0',ok=False)
        self.assertEqual('{}',target.read_text())

    def test_project_and_concurrent_activation(self):
        self.fixture()
        with ThreadPoolExecutor(2) as pool:
            calls=[pool.submit(self.run_cli,'use','demo@'+v) for v in ('1.2.0','1.10.0')]
            for job in calls:
                job.result()
        self.assertEqual(2,len(json.loads(self.run_cli('local','--json'))))
        self.run_cli('use','demo@1.2.0')
        self.run_cli('use','-l','demo@1.10.0')
        self.project=self.project/'sub'
        self.project.mkdir()
        self.assertEqual('1.10.0',self.run_cli('local','demo','-c'))
        self.project=self.home
        self.assertEqual('1.2.0',self.run_cli('local','demo','-c'))

    def test_mcp_readonly_by_default(self):
        data=[{'jsonrpc':'2.0','id':1,'method':'tools/list'},
              {'jsonrpc':'2.0','id':2,'method':'tools/call','params':{'name':'lsm_uninstall','arguments':{'spec':'node@all'}}}]
        response=subprocess.run([BIN,'mcp'],cwd=self.project,env=self.env,text=True,
            input=''.join(json.dumps(o)+'\n' for o in data),capture_output=True,check=True,timeout=10)
        r=[json.loads(row)['result'] for row in response.stdout.splitlines()]
        self.assertEqual(5,len(r[0]['tools']))
        self.assertTrue(r[1]['isError'])

    def test_freeze_replay_failure_keeps_selection(self):
        self.fixture()
        self.run_cli('use','demo@1.2.0')
        (self.project/'restore').write_text('demo@1.10.0\ndemo@0.0.1\n')
        self.run_cli('use','-f','restore',ok=False)
        self.assertEqual('1.2.0',self.run_cli('local','demo','-c'))

    def test_replay_keeps_path_mode_on_failure(self):
        self.fixture()
        self.run_cli('use', 'demo@1.2.0')
        manifest = self.root / 'installed/demo/1.2.0/.installed.json'
        data = json.loads(manifest.read_text())
        manifest.write_text(json.dumps(dict(data, pixi=True, source='conda-forge/demo', manual_env=False)))
        restore = self.project / 'restore'
        before = manifest.read_bytes()
        env = self.run_cli('env', '--json')
        restore.write_text('conda:demo@1.2.0\nunknown-tool@1.0.0\n')
        self.assertIn('unknown-tool', self.run_cli('use', '-f', 'restore', ok=False))
        self.assertFalse(json.loads(manifest.read_text())['manual_env'])
        self.assertEqual(before, manifest.read_bytes())
        self.assertEqual(env, self.run_cli('env', '--json'))
        self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))

        # An explicit mode may appear twice. Only the last request counts.
        for first, last in [('conda', 'pixi'), ('pixi', 'conda'), ('conda', 'pixi')]:
            restore.write_text(f'{first}:demo@1.2.0\n{last}:demo@1.2.0\n')
            self.run_cli('use', '-f', 'restore')
            self.assertEqual(last == 'conda', json.loads(manifest.read_text())['manual_env'])
        self.assertEqual(env, self.run_cli('env', '--json'))

    @unittest.skipIf(os.name=='nt','POSIX shell syntax')
    def test_shell_quoting_and_refresh(self):
        self.fixture()
        self.env['PATH']=self.env['PATH']+":/tmp/a b'$(exit 5)"
        for shell in ('bash','zsh'):
            if not shutil.which(shell):
                continue
            self.env['LSM_TEST_BIN']=BIN
            code='''set -e
eval "$("$LSM_TEST_BIN" init "$1")"
lsm use demo@1.2.0
test "$(demo)" = 1.2.0
lsm export "$1.json" --force
lsm use demo@1.10.0
test "$(demo)" = 1.10.0
lsm import "$1.json"
test "$(demo)" = 1.2.0
lsm uninstall demo@all
! command -v demo >/dev/null
'''
            result=subprocess.run([shell,'-c',code,'test',shell],cwd=self.project,env=self.env,capture_output=True,text=True,timeout=20)
            self.assertEqual(0,result.returncode,(shell,result.stdout,result.stderr))

    @unittest.skipIf(os.name=='nt','POSIX executable fixture')
    def test_dedicated_runtime_has_priority_over_bundled_python(self):
        self.fixture()
        self.run_cli('use','demo@1.2.0')
        demo=self.root/'installed/demo/1.2.0'
        record=json.loads((demo/'.installed.json').read_text())
        for name in ['python','miniconda']:
            folder=self.root/'installed'/name/'1'
            folder.mkdir(parents=True)
            (folder/'.installed.json').write_text(json.dumps(dict(record,id=name,version='1')))
            bindir=folder/'bin'
            bindir.mkdir(parents=True)
            executable=bindir/'python'
            executable.write_text('#!/bin/sh\necho '+name+'\n')
            executable.chmod(0o755)
        (self.root/'active.json').write_text('{"miniconda":"1","python":"1"}')
        self.assertEqual('python',self.run_cli('exec','--','python'))

    def test_native_windows_launcher_precedes_legacy_dotnet(self):
        self.fixture()
        self.run_cli('use','demo@1.2.0')
        payload = self.root/'installed/demo/1.2.0'
        for name in ('x64', 'arm64', 'net46-AnyCpu'):
            (payload/name).mkdir()
        dirs = json.loads(self.run_cli('env','--json'))['PATH'].split(os.pathsep)
        native = [str(payload/name) for name in ('x64','arm64') if str(payload/name) in dirs]
        self.assertEqual(1, len(native))
        self.assertLess(dirs.index(native[0]), dirs.index(str(payload/'net46-AnyCpu')))

    def test_migrate_and_doctor(self):
        self.env['ASDF_DATA_DIR']=str(self.home/'asdf')
        (self.home/'asdf/installs/nodejs/20.11.0').mkdir(parents=True)
        self.run_cli('migrate','--asdf')
        self.assertEqual('node@20.11.0',(self.project/'migration_from_asdf.txt').read_text().strip())
        self.assertEqual([],json.loads(self.run_cli('local','--json')))
        self.assertIn('warnings',json.loads(self.run_cli('doctor','--json')))

if __name__ == '__main__':
    unittest.main(verbosity=2)
