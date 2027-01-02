"""Loopback download tests. Use LSM_BIN to select the executable under test."""
import hashlib
import json
import unittest

import cli


class Downloads(unittest.TestCase):
    def setUp(self):
        self.workspace = cli.Commands()
        self.addCleanup(self.workspace.doCleanups)
        self.workspace.setUp()
        self.workspace.fixture()
        self.run_cli = self.workspace.run_cli
        self.run_cli('use', 'demo@1.10.0')
        self.web = self.workspace.web
        self.archive = '/1.2.0.tar.gz'
        self.requests = []
        self.cache = self.workspace.root / 'cache/downloads/demo/1.2.0.lsm-download'

    def serve(self, respond):
        class Handler(cli.Fixture):
            def do_GET(handler):
                if handler.path != self.archive:
                    return super().do_GET()
                span = handler.headers.get('Range')
                self.requests.append(span)
                try:
                    respond(handler, span, self.web.files[self.archive])
                except (BrokenPipeError, ConnectionResetError):
                    # An unused full response is dropped when all ranges succeed.
                    pass

        self.web.RequestHandlerClass = Handler

    @staticmethod
    def interrupt(handler):
        # The stale prefix is longer than the complete replacement archive.
        handler.send_response(200)
        handler.send_header('Content-Length', '4096')
        handler.end_headers()
        handler.wfile.write(b'x' * 2048)

    def check_recovered(self):
        self.run_cli('use', 'demo@1.2.0', '--require-checksum')
        self.assertEqual('1.2.0', self.run_cli('local', 'demo', '-c'))
        self.assertEqual(self.web.files[self.archive], self.cache.read_bytes())

    def check_rejected(self):
        error = self.run_cli('use', 'demo@1.2.0', '--require-checksum', ok=False)
        self.assertEqual('1.10.0', self.run_cli('local', 'demo', '-c'))
        self.assertFalse(self.cache.exists())
        self.assertFalse((self.workspace.root / 'installed/demo/1.2.0').exists())
        self.assertEqual([], list(self.workspace.root.glob('.install-*')))
        return error

    def test_interrupted_body_restarts_cleanly(self):
        def respond(handler, span, data):
            if len(self.requests) == 1:
                self.interrupt(handler)
            else:
                cli.Fixture.do_GET(handler)

        self.serve(respond)
        self.check_recovered()
        self.assertEqual([None, None], self.requests)

    def serve_ranges(self, change_etag=False):
        self.run_cli('st', '2')
        # Two 2 MiB ranges have already been written when the last range fails.
        self.web.files[self.archive] += bytes(5 * 1024 * 1024)
        releases = json.loads(self.web.files['/list'])
        releases[0]['sha256'] = hashlib.sha256(self.web.files[self.archive]).hexdigest()
        self.web.files['/list'] = json.dumps(releases).encode()
        self.run_cli('search', 'demo', '--no-cache')

        last = f'bytes={4 * 1024 * 1024}-{len(self.web.files[self.archive]) - 1}'

        def respond(handler, span, data):
            fail = span == last and self.requests.count(last) == 1
            handler.send_response(206 if span else 200)
            handler.send_header('ETag', '"changed"' if fail and change_etag else '"immutable"')
            handler.send_header('Accept-Ranges', 'bytes')
            if span:
                start, end = map(int, span.removeprefix('bytes=').split('-'))
                handler.send_header('Content-Range', f'bytes {start}-{end}/{len(data)}')
                data = data[start:end + 1]
            handler.send_header('Content-Length', str(len(data)))
            handler.end_headers()
            handler.wfile.write(data[:16] if fail and not change_etag else data)

        self.serve(respond)
        return last

    def test_interrupted_later_range(self):
        last = self.serve_ranges()
        self.check_recovered()
        self.assertEqual(2, self.requests.count(last))
        self.assertEqual(1, self.requests.count(None))

    def test_resume_with_strong_etag(self):
        def respond(handler, span, data):
            start = int(span.split('=')[1].split('-')[0]) if span else 0
            handler.send_response(206 if span else 200)
            handler.send_header('ETag', '"stable"')
            handler.send_header('Accept-Ranges', 'bytes')
            if span:
                handler.send_header('Content-Range', f'bytes {start}-{len(data)-1}/{len(data)}')
                self.validator = handler.headers.get('If-Range')
            handler.send_header('Content-Length', str(len(data)-start))
            handler.end_headers()
            handler.wfile.write(data[start:start+16] if start < 48 else data[start:])

        self.serve(respond)
        self.check_recovered()
        self.assertEqual('"stable"', self.validator)
        self.assertEqual([None, 'bytes=16-', 'bytes=32-', 'bytes=48-'], self.requests)

    def test_interruption_before_first_resumed_byte(self):
        def respond(handler, span, data):
            handler.send_response(206 if span else 200)
            handler.send_header('ETag', '"stable"')
            handler.send_header('Accept-Ranges', 'bytes')
            if span:
                handler.send_header('Content-Range', f'bytes 16-{len(data)-1}/{len(data)}')
            handler.send_header('Content-Length', str(len(data) - (16 if span else 0)))
            handler.end_headers()
            if not span:
                handler.wfile.write(data[:16])
            elif len(self.requests) > 2:
                handler.wfile.write(data[16:])

        self.serve(respond)
        self.check_recovered()
        self.assertEqual([None, 'bytes=16-', 'bytes=16-'], self.requests)

    def test_resume_never_appends_a_changed_object(self):
        def respond(handler, span, data):
            handler.send_response(206 if span else 200)
            handler.send_header('ETag', '"changed"' if span else '"original"')
            handler.send_header('Accept-Ranges', 'bytes')
            if span:
                handler.send_header('Content-Range', f'bytes 16-{len(data)-1}/{len(data)}')
            handler.send_header('Content-Length', str(len(data) - (16 if span else 0)))
            handler.end_headers()
            handler.wfile.write(data[16:] if span else data[:16])

        self.serve(respond)
        self.assertIn('unexpected range response', self.check_rejected())
        self.assertEqual([None, 'bytes=16-'], self.requests)

    def test_resume_ignored_restarts_without_a_stale_prefix(self):
        def respond(handler, span, data):
            if len(self.requests) != 1:
                return cli.Fixture.do_GET(handler)
            handler.send_response(200)
            handler.send_header('ETag', '"original"')
            handler.send_header('Accept-Ranges', 'bytes')
            handler.send_header('Content-Length', '1024')
            handler.end_headers()
            handler.wfile.write(b'x' * 16)

        self.serve(respond)
        self.check_recovered()
        self.assertEqual([None, 'bytes=16-', None], self.requests)

    def test_retry_closed_connection_before_headers(self):
        def respond(handler, span, data):
            if len(self.requests) == 1:
                handler.close_connection = True
                return
            cli.Fixture.do_GET(handler)

        self.serve(respond)
        self.check_recovered()
        self.assertEqual([None, None], self.requests)

    def test_changed_range_etag_stops_download(self):
        last = self.serve_ranges(change_etag=True)
        self.assertIn('unexpected range response', self.check_rejected())
        self.assertEqual(1, self.requests.count(last))
        self.assertEqual(1, self.requests.count(None))

    def test_oversize_is_not_retried(self):
        def respond(handler, span, data):
            handler.send_response(200)
            handler.send_header('Content-Length', str((4 << 30) + 1))
            handler.end_headers()

        self.serve(respond)
        self.assertIn('exceeds 4 GiB', self.check_rejected())
        self.assertEqual([None], self.requests)

    def test_permanent_truncation_is_bounded(self):
        self.serve(lambda handler, span, data: self.interrupt(handler))
        self.check_rejected()
        self.assertEqual([None] * 3, self.requests)

    def test_http_failure_is_not_retried(self):
        self.serve(lambda handler, span, data: handler.send_error(404))
        self.assertIn('404', self.check_rejected())
        self.assertEqual([None], self.requests)

    def test_hash_mismatch_after_retry_is_final(self):
        def respond(handler, span, data):
            if len(self.requests) == 1:
                self.interrupt(handler)
            else:
                self.web.files[self.archive] = b'changed'
                cli.Fixture.do_GET(handler)

        self.serve(respond)
        self.assertIn('SHA-256 mismatch', self.check_rejected())
        self.assertEqual([None, None], self.requests)


if __name__ == '__main__':
    unittest.main()
