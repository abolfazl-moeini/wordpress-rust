"""Differential parity suite for WordPress HTTP Client API (`wp_remote_*`,
`wp_safe_remote_*`, `wp_http_validate_url`, `WP_Http::make_absolute_url`,
`WP_Http::is_ip_address`) using an offline local HTTP fixture server."""

from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import subprocess
import threading


SUITE = 'http_client'


class _FixtureHandler(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'

    def log_message(self, format, *args):
        pass

    def _send(self, code, body=b'', headers=None):
        self.send_response(code)
        self.send_header('Content-Length', str(len(body)))
        self.send_header('Connection', 'close')
        if headers:
            for k, v in headers:
                self.send_header(k, v)
        self.end_headers()
        if self.command != 'HEAD' and body:
            self.wfile.write(body)

    def do_GET(self):
        if self.path == '/ok':
            self._send(200, b'hello-get', [('X-Test', 'alpha'), ('Set-Cookie', 'sid=xyz; Path=/')])
        elif self.path == '/final':
            cookie = self.headers.get('Cookie', '')
            self._send(200, f'final:{cookie}'.encode(), [('X-Final', '1')])
        elif self.path == '/redirect-1':
            self._send(302, b'', [('Location', '/final'), ('Set-Cookie', 'sid=r1; Path=/')])
        elif self.path == '/redirect-rel':
            self._send(302, b'', [('Location', '../final')])
        elif self.path == '/redirect-loop':
            self._send(302, b'', [('Location', '/redirect-loop')])
        elif self.path == '/redirect-unsafe':
            self._send(302, b'', [('Location', 'http://169.254.169.254/latest/meta-data/')])
        elif self.path == '/not-found':
            self._send(404, b'missing')
        elif self.path == '/oembed-page-json':
            host = self.headers.get('Host', '127.0.0.1')
            html = (
                f'<html><head><title>Json Page</title>'
                f'<link rel="alternate" type="application/json+oembed" href="http://{host}/oembed-endpoint?src=1" />'
                f'</head><body>hi</body></html>'
            ).encode()
            self._send(200, html, [('Content-Type', 'text/html')])
        elif self.path == '/oembed-page-xml':
            host = self.headers.get('Host', '127.0.0.1')
            html = (
                f'<html><head><title>Xml Page</title>'
                f'<link rel="alternate" type="text/xml+oembed" href="http://{host}/oembed-xml-endpoint" />'
                f'</head><body>hi</body></html>'
            ).encode()
            self._send(200, html, [('Content-Type', 'text/html')])
        elif self.path == '/oembed-page-link':
            host = self.headers.get('Host', '127.0.0.1')
            html = (
                f'<html><head><title>Link Page</title>'
                f'<link rel="alternate" type="application/json+oembed" href="http://{host}/oembed-link-endpoint" />'
                f'</head><body>hi</body></html>'
            ).encode()
            self._send(200, html, [('Content-Type', 'text/html')])
        elif self.path == '/oembed-page-rich-iframe':
            host = self.headers.get('Host', '127.0.0.1')
            html = (
                f'<html><head><title>Rich Iframe Page</title>'
                f'<link rel="alternate" type="application/json+oembed" href="http://{host}/oembed-rich-iframe-endpoint" />'
                f'</head><body>hi</body></html>'
            ).encode()
            self._send(200, html, [('Content-Type', 'text/html')])
        elif self.path.startswith('/oembed-rich-iframe-endpoint'):
            payload = json.dumps({
                'version': '1.0',
                'type': 'rich',
                'provider_name': 'Local',
                'title': 'Rich Embed',
                'width': 500,
                'height': 300,
                'html': '<blockquote><a href="https://example.org/post">Post</a></blockquote>\n<iframe src="https://example.org/embed"></iframe>',
            }).encode()
            self._send(200, payload, [('Content-Type', 'application/json')])
        elif self.path.startswith('/oembed-link-endpoint'):
            payload = json.dumps({
                'version': '1.0',
                'type': 'link',
                'title': 'Sample Link & More',
            }).encode()
            self._send(200, payload, [('Content-Type', 'application/json')])
        elif self.path.startswith('/oembed-endpoint'):
            payload = json.dumps({
                'version': '1.0',
                'type': 'rich',
                'provider_name': 'Local',
                'title': 'Test Embed',
                'width': 500,
                'height': 300,
                'html': '<iframe src="https://example.org/embed">\n</iframe>',
            }).encode()
            self._send(200, payload, [('Content-Type', 'application/json')])
        elif self.path.startswith('/oembed-xml-endpoint'):
            if 'format=json' in self.path:
                self._send(501, b'Not Implemented')
            else:
                xml = (
                    b'<?xml version="1.0" encoding="utf-8"?>'
                    b'<oembed>'
                    b'<version>1.0</version>'
                    b'<type>photo</type>'
                    b'<title>Sample Photo</title>'
                    b'<url>https://example.org/photo.jpg</url>'
                    b'<width>640</width>'
                    b'<height>480</height>'
                    b'</oembed>'
                )
                self._send(200, xml, [('Content-Type', 'text/xml')])
        else:
            self._send(200, f'path:{self.path}'.encode())

    def do_HEAD(self):
        self._send(200, b'ignored-body', [('X-Head', 'yes')])

    def do_POST(self):
        length = int(self.headers.get('Content-Length', '0') or '0')
        body = self.rfile.read(length) if length > 0 else b''
        if self.path == '/redirect-post':
            self._send(302, b'', [('Location', '/final')])
        else:
            hdr = self.headers.get('X-Custom', '')
            self._send(201, body + f'|{hdr}'.encode(), [('X-Echo', '1')])


def _normalize_http_result(res):
    if not isinstance(res, dict) or not res.get('ok'):
        return {'ok': False, 'code': res.get('code') if isinstance(res, dict) else None}
    headers = dict(res.get('headers') or {})
    # Ignore volatile Date / Server / hop-by-hop Connection headers
    headers.pop('date', None)
    headers.pop('server', None)
    headers.pop('connection', None)
    return {
        'ok': True,
        'code': res.get('code'),
        'message': res.get('message'),
        'body': res.get('body'),
        'headers': headers,
        'cookies': res.get('cookies', []),
    }


def cases(native, root, local, binary, config, selected, fetch):
    wanted_all = selected is None or selected == SUITE
    server = HTTPServer(('127.0.0.1', 0), _FixtureHandler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()

    try:
        base = f'http://127.0.0.1:{port}'
        raw_cases = [
            ('http_client:validate-public-ip', 'wp_http_validate_url', {'url': 'http://8.8.8.8:8080/ok', 'home': 'http://example.com'}),
            ('http_client:validate-loopback', 'wp_http_validate_url', {'url': 'http://127.0.0.1/ok', 'home': 'http://example.com'}),
            ('http_client:validate-same-host', 'wp_http_validate_url', {'url': f'{base}/ok', 'home': base}),
            ('http_client:validate-private-10', 'wp_http_validate_url', {'url': 'http://10.0.0.1/ok', 'home': 'http://example.com'}),
            ('http_client:validate-metadata', 'wp_http_validate_url', {'url': 'http://169.254.169.254/latest', 'home': 'http://example.com'}),
            ('http_client:validate-bad-port', 'wp_http_validate_url', {'url': 'http://8.8.8.8:81/ok', 'home': 'http://example.com'}),
            ('http_client:validate-creds', 'wp_http_validate_url', {'url': 'http://u:p@8.8.8.8/ok', 'home': 'http://example.com'}),
            ('http_client:validate-ftp', 'wp_http_validate_url', {'url': 'ftp://8.8.8.8/ok', 'home': 'http://example.com'}),
            ('http_client:make-abs-root', 'WP_Http::make_absolute_url', {'relative': '/ok?a=1', 'base': 'http://example.com/dir/page'}),
            ('http_client:make-abs-dotdot', 'WP_Http::make_absolute_url', {'relative': '../ok', 'base': 'http://example.com/a/b/c'}),
            ('http_client:make-abs-full', 'WP_Http::make_absolute_url', {'relative': 'https://other.test/x', 'base': 'http://example.com/'}),
            ('http_client:is-ip-v4', 'WP_Http::is_ip_address', {'ip': '192.0.2.1'}),
            ('http_client:is-ip-v6', 'WP_Http::is_ip_address', {'ip': '2001:db8::1'}),
            ('http_client:is-ip-host', 'WP_Http::is_ip_address', {'ip': 'example.com'}),
            ('http_client:remote-get-ok', 'wp_remote_request', {'url': f'{base}/ok', 'method': 'GET', 'home': base}),
            ('http_client:remote-post-echo', 'wp_remote_request', {'url': f'{base}/echo', 'method': 'POST', 'body': 'abc=123', 'headers': {'X-Custom': 'v1'}, 'home': base}),
            ('http_client:remote-head', 'wp_remote_request', {'url': f'{base}/head', 'method': 'HEAD', 'home': base}),
            ('http_client:remote-redirect-cookie', 'wp_remote_request', {'url': f'{base}/redirect-1', 'method': 'GET', 'home': base}),
            ('http_client:remote-redirect-rel', 'wp_remote_request', {'url': f'{base}/sub/redirect-rel', 'method': 'GET', 'home': base}),
            ('http_client:remote-redirect-post-to-get', 'wp_remote_request', {'url': f'{base}/redirect-post', 'method': 'POST', 'body': 'x=1', 'home': base}),
            ('http_client:remote-redirect-loop', 'wp_remote_request', {'url': f'{base}/redirect-loop', 'method': 'GET', 'redirection': 2, 'home': base}),
            ('http_client:remote-404', 'wp_remote_request', {'url': f'{base}/not-found', 'method': 'GET', 'home': base}),
            ('http_client:safe-get-same-host', 'wp_remote_request', {'url': f'{base}/ok', 'method': 'GET', 'safe': True, 'home': base}),
            ('http_client:safe-post-same-host', 'wp_remote_request', {'url': f'{base}/echo', 'method': 'POST', 'body': 'p=1', 'safe': True, 'home': base}),
            ('http_client:safe-head-same-host', 'wp_remote_request', {'url': f'{base}/head', 'method': 'HEAD', 'safe': True, 'home': base}),
            ('http_client:safe-rejects-loopback', 'wp_remote_request', {'url': f'{base}/ok', 'method': 'GET', 'safe': True, 'home': 'http://example.com'}),
            ('http_client:safe-rejects-unsafe-redirect', 'wp_remote_request', {'url': f'{base}/redirect-unsafe', 'method': 'GET', 'safe': True, 'home': base}),
            ('http_client:oembed-provider-youtube', 'WP_oEmbed::get_provider', {'url': 'https://www.youtube.com/watch?v=dQw4w9WgXcQ', 'discover': False}),
            ('http_client:oembed-provider-vimeo', 'WP_oEmbed::get_provider', {'url': 'https://vimeo.com/12345', 'discover': False}),
            ('http_client:oembed-provider-bluesky', 'WP_oEmbed::get_provider', {'url': 'https://bsky.app/profile/wp.org/post/123', 'discover': False}),
            ('http_client:oembed-provider-unknown', 'WP_oEmbed::get_provider', {'url': 'http://example.com/page', 'discover': False}),
            ('http_client:oembed-provider-discover-json', 'WP_oEmbed::get_provider', {'url': f'{base}/oembed-page-json', 'discover': True, 'home': base}),
            ('http_client:oembed-provider-discover-xml', 'WP_oEmbed::get_provider', {'url': f'{base}/oembed-page-xml', 'discover': True, 'home': base}),
            ('http_client:oembed-get-data-json', 'WP_oEmbed::get_data', {'url': f'{base}/oembed-page-json', 'discover': True, 'home': base}),
            ('http_client:oembed-get-data-xml', 'WP_oEmbed::get_data', {'url': f'{base}/oembed-page-xml', 'discover': True, 'home': base}),
            ('http_client:oembed-get-html-link', 'WP_oEmbed::get_html', {'url': f'{base}/oembed-page-link', 'discover': True, 'home': base}),
            ('http_client:oembed-get-html-photo', 'WP_oEmbed::get_html', {'url': f'{base}/oembed-page-xml', 'discover': True, 'home': base}),
            ('http_client:oembed-get-html-rich', 'WP_oEmbed::get_html', {'url': f'{base}/oembed-page-json', 'discover': True, 'home': base}),
            ('http_client:oembed-get-html-rich-iframe', 'WP_oEmbed::get_html', {'url': f'{base}/oembed-page-rich-iframe', 'discover': True, 'home': base}),
            ('http_client:oembed-ensure-format-json', 'wp_oembed_ensure_format', {'format': 'json'}),
            ('http_client:oembed-ensure-format-xml', 'wp_oembed_ensure_format', {'format': 'xml'}),
            ('http_client:oembed-ensure-format-invalid', 'wp_oembed_ensure_format', {'format': 'yaml'}),
            ('http_client:proxy-send-external', 'WP_HTTP_Proxy', {
                'url': 'https://example.com/resource',
                'home': 'http://mysite.test',
                'proxy_host': '127.0.0.1',
                'proxy_port': 8080,
                'proxy_username': 'alice',
                'proxy_password': 'secret',
                'proxy_bypass_hosts': 'bypass.example, *.internal.test',
            }),
            ('http_client:proxy-bypass-localhost', 'WP_HTTP_Proxy', {
                'url': 'http://localhost/wp-cron.php',
                'home': 'http://mysite.test',
                'proxy_host': '127.0.0.1',
                'proxy_port': 8080,
                'proxy_username': 'alice',
                'proxy_password': 'secret',
                'proxy_bypass_hosts': 'bypass.example, *.internal.test',
            }),
            ('http_client:proxy-bypass-siteurl', 'WP_HTTP_Proxy', {
                'url': 'http://mysite.test/wp-json/',
                'home': 'http://mysite.test',
                'proxy_host': '127.0.0.1',
                'proxy_port': 8080,
                'proxy_username': 'alice',
                'proxy_password': 'secret',
                'proxy_bypass_hosts': 'bypass.example, *.internal.test',
            }),
            ('http_client:proxy-bypass-exact', 'WP_HTTP_Proxy', {
                'url': 'http://bypass.example/api',
                'home': 'http://mysite.test',
                'proxy_host': '127.0.0.1',
                'proxy_port': 8080,
                'proxy_username': 'alice',
                'proxy_password': 'secret',
                'proxy_bypass_hosts': 'bypass.example, *.internal.test',
            }),
            ('http_client:proxy-bypass-wildcard', 'WP_HTTP_Proxy', {
                'url': 'https://sub.INTERNAL.test/ok',
                'home': 'http://mysite.test',
                'proxy_host': '127.0.0.1',
                'proxy_port': 8080,
                'proxy_username': 'alice',
                'proxy_password': 'secret',
                'proxy_bypass_hosts': 'bypass.example, *.internal.test',
            }),
            ('http_client:remote-fopen-ok', 'wp_remote_fopen', {
                'url': f'{base}/ok',
                'home': base,
            }),
            ('http_client:remote-fopen-unsafe', 'wp_remote_fopen', {
                'url': f'{base}/ok',
                'home': 'http://example.com',
            }),
            ('http_client:remote-retrieve-cookie-found', 'wp_remote_retrieve_cookie', {
                'url': f'{base}/ok',
                'cookie_name': 'sid',
            }),
            ('http_client:remote-retrieve-cookie-missing', 'wp_remote_retrieve_cookie', {
                'url': f'{base}/ok',
                'cookie_name': 'missing_cookie',
            }),
            ('http_client:remote-retrieve-cookie-value-found', 'wp_remote_retrieve_cookie_value', {
                'url': f'{base}/ok',
                'cookie_name': 'sid',
            }),
            ('http_client:remote-retrieve-cookie-value-missing', 'wp_remote_retrieve_cookie_value', {
                'url': f'{base}/ok',
                'cookie_name': 'missing_cookie',
            }),
            ('http_client:oembed-add-provider-wildcard', 'wp_oembed_add_provider', {
                'format': 'https://custom.example.com/watch/*',
                'provider': 'https://custom.example.com/oembed',
                'regex': False,
                'url': 'https://custom.example.com/watch/abc123',
            }),
            ('http_client:oembed-add-provider-regex', 'wp_oembed_add_provider', {
                'format': '#https?://regex\\.example\\.org/video/.*#i',
                'provider': 'https://regex.example.org/oembed',
                'regex': True,
                'url': 'https://regex.example.org/video/42',
            }),
            ('http_client:oembed-remove-provider', 'wp_oembed_remove_provider', {
                'format': '#https?://((m|www)\\.)?youtube\\.com/watch.*#i',
                'url': 'https://www.youtube.com/watch?v=dQw4w9WgXcQ',
            }),
            ('http_client:oembed-get-json', 'wp_oembed_get', {
                'url': f'{base}/oembed-page-link',
                'discover': True,
                'home': base,
            }),
            ('http_client:oembed-get-xml', 'wp_oembed_get', {
                'url': f'{base}/oembed-page-xml',
                'discover': True,
                'home': base,
            }),
            ('http_client:oembed-get-unknown', 'wp_oembed_get', {
                'url': 'http://example.com/no-oembed',
                'discover': False,
            }),
        ]

        selected_cases = [
            {'id': cid, 'function': fn, 'input': inp}
            for cid, fn, inp in raw_cases
            if wanted_all or selected == cid
        ]
        if not selected_cases:
            return []

        in_path = local / 'http-client-inputs.json'
        out_path = local / 'http-client-oracle.json'
        in_path.write_text(json.dumps({'cases': selected_cases}))
        native.wp('eval-file', str(root / 'harness/php/http-client-vectors.php'), str(in_path), str(out_path))
        oracle_rows = {row['id']: row['result'] for row in json.loads(out_path.read_text())}

        # Run Rust vectors grouped by function
        by_fn = {}
        for c in selected_cases:
            by_fn.setdefault(c['function'], []).append(c)

        rust_rows = {}
        for fn, fn_cases in by_fn.items():
            stdin_lines = '\n'.join(json.dumps(c['input']) for c in fn_cases) + '\n'
            proc = subprocess.run(
                [str(binary), 'vectors', fn],
                input=stdin_lines,
                text=True,
                capture_output=True,
                check=True,
            )
            lines = [line for line in proc.stdout.splitlines() if line.strip()]
            if len(lines) != len(fn_cases):
                raise RuntimeError(f'wprs vectors {fn} returned {len(lines)} lines for {len(fn_cases)} cases')
            for c, line in zip(fn_cases, lines):
                rust_rows[c['id']] = json.loads(line)

        results = []
        for c in selected_cases:
            cid = c['id']
            fn = c['function']
            exp = oracle_rows[cid]
            got = rust_rows[cid]
            if fn == 'wp_remote_request':
                exp_cmp = _normalize_http_result(exp)
                got_cmp = _normalize_http_result(got)
            elif cid in ('http_client:oembed-get-html-rich', 'http_client:oembed-get-html-rich-iframe'):
                import re
                norm = lambda s: re.sub(r'(#\?secret=|data-secret=")[A-Za-z0-9]{10}', r'\1<SECRET>', s) if isinstance(s, str) else s
                exp_cmp = norm(exp)
                got_cmp = norm(got)
            else:
                exp_cmp = exp
                got_cmp = got
            ok = exp_cmp == got_cmp
            detail = '' if ok else f'expected={json.dumps(exp_cmp)} got={json.dumps(got_cmp)}'
            results.append({'id': cid, 'kind': 'http-client', 'suite': SUITE, 'passed': ok, 'detail': detail})
        return results
    finally:
        server.shutdown()
        server.server_close()
