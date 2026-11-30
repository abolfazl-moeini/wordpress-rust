"""Loopback-only HTTP fixture shared by PHP and Rust SimplePie vectors."""

from http.server import BaseHTTPRequestHandler, HTTPServer


ETAG = '"simplepie-fixture"'
LAST_MODIFIED = 'Tue, 14 Nov 2023 22:13:20 GMT'
RSS = '<rss version="2.0"><channel><title>Café &amp; tea</title></channel></rss>'
ACCEPT = 'application/atom+xml, application/rss+xml, application/rdf+xml;q=0.9'


class Handler(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'

    def log_message(self, format, *args):
        pass

    def do_GET(self):
        body = b''
        headers = {}
        if not self.headers.get('Accept', '').startswith(ACCEPT):
            code = 400
        elif self.path == '/redirect':
            code = 301
            headers['location'] = '/rss'
        elif self.path == '/missing':
            code = 404
        elif self.path == '/partial':
            code = 206
        elif self.path in ('/rss', '/latin', '/refresh'):
            conditional = (
                self.headers.get('If-None-Match') == ETAG
                and self.headers.get('If-Modified-Since') == LAST_MODIFIED
            )
            if conditional and self.path != '/refresh':
                code = 304
            else:
                code = 200
                if self.path == '/latin':
                    headers['content-type'] = 'text/xml; charset=iso-8859-1'
                    body = RSS.encode('latin-1')
                else:
                    headers['content-type'] = 'application/rss+xml; charset=UTF-8'
                    title = RSS.replace('Café', 'Refreshed') if conditional else RSS
                    body = title.encode()
                headers.update(etag=ETAG, **{'last-modified': LAST_MODIFIED})
        else:
            code = 500

        headers.update(connection='close', **{'content-length': str(len(body))})
        self.send_response_only(code)
        for key, value in sorted(headers.items()):
            self.send_header(key, value)
        self.end_headers()
        if body:
            self.wfile.write(body)


if __name__ == '__main__':
    with HTTPServer(('127.0.0.1', 0), Handler) as server:
        print(server.server_port, flush=True)
        server.serve_forever()
