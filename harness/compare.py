"""Strict response comparison. Behavioral normalization lives in NORMALISE.md."""
import difflib
import json
import re
import xml.etree.ElementTree as ET

import html5lib
import tinycss2

HEADER_NAMES = {
    'content-type', 'location', 'link', 'x-robots-tag', 'cache-control', 'expires',
    'pragma', 'last-modified', 'etag', 'allow', 'set-cookie',
}


def css_tokens(tokens):
    result = []
    for token in tokens:
        if token.type == 'comment':
            continue
        if token.type == 'whitespace':
            if result and result[-1] != ['whitespace']:
                result.append(['whitespace'])
            continue
        if token.type == 'function':
            result.append(['function', token.name, css_tokens(token.arguments)])
        elif hasattr(token, 'content'):
            result.append([token.type, css_tokens(token.content)])
        else:
            result.append([token.type, tinycss2.serialize([token])])
    if result and result[-1] == ['whitespace']:
        result.pop()
    return result


def css_nodes(nodes):
    result = []
    for node in nodes:
        if node.type in ('comment', 'whitespace'):
            continue
        if node.type == 'qualified-rule':
            result.append(['rule', css_tokens(node.prelude), css_nodes(tinycss2.parse_blocks_contents(node.content))])
        elif node.type == 'declaration':
            result.append(['declaration', node.lower_name, css_tokens(node.value), node.important])
        elif node.type == 'at-rule':
            result.append(['at-rule', node.lower_at_keyword, css_tokens(node.prelude),
                           None if node.content is None else css_nodes(tinycss2.parse_blocks_contents(node.content))])
        else:
            # Invalid CSS must stay observable, not disappear as a parser error.
            result.append(['unparsed', getattr(node, 'kind', ''), getattr(node, 'message', '')])
    return result



def parsed_css(source, declarations=False):
    nodes = tinycss2.parse_declaration_list(source) if declarations else tinycss2.parse_stylesheet(source)
    parsed = css_nodes(nodes)
    def has_error(value):
        return isinstance(value, list) and (bool(value) and value[0] == 'unparsed' or any(has_error(v) for v in value))
    # Preserve malformed CSS verbatim; parser errors must not hide a difference.
    return ['invalid-css', source] if has_error(parsed) else parsed


# NORMALISE.md, "Site Health runtime tests": these Site Health test results
# describe the server runtime (PHP, its extensions and limits, the disk), which
# wprs reports as its own facts (docs/DEVIATIONS.md). Their structure, test
# name, status and badge stay exact; only the human text is set aside.
SITE_HEALTH_RUNTIME_TESTS = {
    'php_version', 'php_extensions', 'php_default_timezone', 'php_sessions', 'ssl_support',
    'file_uploads', 'opcode_cache', 'available_updates_disk_space', 'update_temp_backup_writable',
    'autoloaded_options', 'dotorg_communication', 'background_updates', 'page_cache',
}
SITE_HEALTH_TEXT = ('label', 'description', 'actions')


SITE_HEALTH_SIZE_STATES = ('directory not found', 'not accessible', 'timeout while calculating size',
                           'not available')


def site_health_sizes(value):
    """NORMALISE.md, "Site Health directory sizes": byte counts of each
    server's own install are runtime facts; the entries and their states stay."""
    out = {}
    for key, entry in value.items():
        if isinstance(entry, dict):
            state = entry.get('debug') in SITE_HEALTH_SIZE_STATES
            out[key] = {k: (v if state else '{runtime}') for k, v in entry.items() if k != 'raw'}
        else:
            out[key] = entry
    return out


def site_health_result(value):
    """A Site Health test result (or wp_send_json_success() of one) with its
    runtime text set aside."""
    if isinstance(value, dict) and value.keys() == {'success', 'data'} and isinstance(value['success'], bool):
        return {'success': value['success'], 'data': site_health_result(value['data'])}
    if isinstance(value, dict) and {'raw', 'wordpress_size', 'database_size'} <= value.keys():
        return site_health_sizes(value)
    if (isinstance(value, dict) and value.get('test') in SITE_HEALTH_RUNTIME_TESTS
            and {'label', 'status', 'badge', 'description'} <= value.keys()):
        return {k: ('{runtime}' if k in SITE_HEALTH_TEXT else v) for k, v in value.items()}
    return value


# NORMALISE.md, "Site Health Info runtime fields": the PHP, server and image
# runtime sections and the database driver, account and memory-limit fields
# of the Info tab (site-health.php?tab=debug), in its tables and in its
# clipboard text. Section headings, row labels and every other value stay
# exact.
SITE_HEALTH_INFO_SECTIONS = ('wp-media', 'wp-server')
SITE_HEALTH_INFO_ROWS = {
    'wp-core': ('Communication with WordPress.org',),
    'wp-database': ('Database Extension', 'Client version', 'Database username', 'Database host',
                    'Database name'),
    'wp-constants': ('WP_HOME', 'WP_SITEURL', 'WP_MEMORY_LIMIT', 'WP_MAX_MEMORY_LIMIT'),
}
SITE_HEALTH_INFO_KEYS = ('extension', 'client_version', 'WP_HOME', 'WP_SITEURL', 'WP_MEMORY_LIMIT',
                         'WP_MAX_MEMORY_LIMIT')


def site_health_info(body):
    """The Info tab with its runtime sections and fields set aside."""
    if 'id="health-check-accordion-block-' not in body or 'data-clipboard-text="' not in body:
        return body

    def block(match):
        section, inner = match.group(2), match.group(3)
        if section in SITE_HEALTH_INFO_SECTIONS:
            inner = re.sub(r'(<tbody>).*(</tbody>)', r'\1{runtime}\2', inner, flags=re.S)
        for label in SITE_HEALTH_INFO_ROWS.get(section, ()):
            inner = re.sub(r'(<tr><th scope="row">%s</th><td[^>]*>).*?(</td></tr>)' % re.escape(label),
                           r'\1{runtime}\2', inner, flags=re.S)
        return match.group(1) + inner + match.group(4)

    body = re.sub(r'(<div id="health-check-accordion-block-([\w-]+)"[^>]*>)(.*?)(</table>)', block, body,
                  flags=re.S)

    def clipboard(match):
        text = match.group(2)
        for section in SITE_HEALTH_INFO_SECTIONS:
            text = re.sub(r'(### %s ###\n\n).*?(\n\n)' % re.escape(section), r'\1{runtime}\2', text, flags=re.S)
        for key in SITE_HEALTH_INFO_KEYS:
            text = re.sub(r'^(%s: ).*$' % re.escape(key), r'\1{runtime}', text, flags=re.M)
        return match.group(1) + text + match.group(3)

    return re.sub(r'(data-clipboard-text=")([^"]*)(")', clipboard, body)


# NORMALISE.md, "Theme file editor tree": a wprs theme directory is the Rust
# crate equivalent of the PHP theme (SPEC 8.1), so theme-editor.php's file
# tree lists different files by construction. Only the tree's items are set
# aside; the heading, the selected file and its content stay exact.
def theme_editor_tree(body):
    if 'aria-labelledby="theme-files-label"' not in body:
        return body
    return re.sub(r'(<ul role="tree" aria-labelledby="theme-files-label">).*?(</ul>\s*</div>)',
                  r'\1{theme files}\2', body, count=1, flags=re.S)


def site_health_script(text):
    """`var SiteHealth = {...};` with the direct runtime results set aside."""
    match = re.search(r'^var SiteHealth = (\{.*\});$', text, re.M)
    if not match:
        return text
    data = json.loads(match.group(1))
    direct = data.get('site_status', {}).get('direct') if isinstance(data.get('site_status'), dict) else None
    if not isinstance(direct, list):
        return text
    masked = [site_health_result(result) for result in direct]
    if masked == direct:
        return text
    data['site_status']['direct'] = masked
    return text[:match.start(1)] + json.dumps(data, ensure_ascii=False) + text[match.end(1):]


def html_body(body):
    document = html5lib.parse(body, treebuilder='etree', namespaceHTMLElements=False)

    def node(element):
        if not isinstance(element.tag, str):
            return ['comment', element.text or '']
        attrs = []
        for name, value in sorted(element.attrib.items()):
            if name == 'style':
                value = parsed_css(value, declarations=True)
            attrs.append([name, value])
        if element.tag == 'style':
            content = parsed_css(element.text or '')
        elif element.tag == 'script' and element.attrib.get('type', '').lower() in ('application/json', 'application/ld+json', 'importmap', 'speculationrules'):
            content = ['json', json.loads(element.text or '')]
        elif element.tag in ('pre', 'textarea', 'script'):
            content = [site_health_script(element.text or '') if element.tag == 'script' else element.text or '']
            for child in element:
                content.extend([node(child), child.tail or ''])
        else:
            content = []
            def text(value):
                if value and value.strip():
                    content.append(re.sub(r'\s+', ' ', value))
            text(element.text)
            for child in element:
                content.append(node(child))
                text(child.tail)
        return [element.tag, attrs, content]
    return node(document)


# NORMALISE.md, "Install paths": each server's own installation directory
# (the reference site's ABSPATH, wprs's --root) reads as one token.
def install_roots():
    try:
        import instance
    except ImportError:
        return []
    roots = {str(instance.SITE.resolve()), str(instance.ROOT.resolve())}
    return sorted((root for root in roots if len(root) > 1), key=len, reverse=True)


EMBED_RAND = re.compile(r'(wp-embed-share-(?:tab|description)-(?:wordpress|html)-[0-9]+-)[0-9]+')
MAIL_STRINGS = re.compile(
    r'(Here are three random strings you could use: )(?:<kbd>[A-Za-z0-9]{8}</kbd>(?:, |\.)){3}')
EMBED_SECRET = re.compile(r'((?:data-secret=(?:&quot;|\\?")|[#?&](?:amp;)?secret=))[A-Za-z0-9]{10}(?![A-Za-z0-9])')


def normalized(response):
    headers = {}
    for name, value in response['headers']:
        name = name.lower()
        if name in HEADER_NAMES or name.startswith('x-wp-'):
            headers.setdefault(name, []).append(value.strip())
    content_type = next(iter(headers.get('content-type', [''])), '').lower()
    body = response['body']
    if isinstance(body, str):
        for root in install_roots():
            body = body.replace(root, '{ABSPATH}')
    if isinstance(body, str) and any(t in content_type for t in ('html', 'json', 'xml')) and 'wp-embed' in body:
        # Integrator decision 2026-11-20 (NORMALISE.md): the post embed
        # template's per-request randoms, wp_rand() in the sharing dialog ids
        # and wp_generate_password( 10 ) in the embed code's secret.
        body = EMBED_RAND.sub(r'\1{rand}', body)
        body = EMBED_SECRET.sub(r'\1{secret}', body)
    if isinstance(body, str) and 'html' in content_type and 'random strings you could use' in body:
        # Integrator decision 2026-11-21 (NORMALISE.md): options-writing.php's
        # three wp_generate_password( 8, false ) post-by-email examples.
        body = MAIL_STRINGS.sub(r'\1<kbd>{random}</kbd>, <kbd>{random}</kbd>, <kbd>{random}</kbd>.', body)
    if isinstance(body, str) and 'xml' in content_type and '<wp_ajax>' in body:
        # Owner-delegated decision 2026-11-21 (NORMALISE.md): antispambot()
        # randomly encodes characters of mailto: links in comment list rows as
        # decimal entities. HTML responses decode them via html5lib; XML
        # <response_data> CDATA does not.
        def _decode_mailto(m):
            dec = lambda s: re.sub(
                r'&#(\d{2,3});',
                lambda e: chr(int(e.group(1))) if 32 <= int(e.group(1)) <= 126 else e.group(0),
                s,
            )
            return f'<a href="mailto:{dec(m.group(1))}">{dec(m.group(2))}</a>'
        body = re.sub(r'<a href="mailto:([^"]+)">([^<]+)</a>', _decode_mailto, body)
    if 'json' in content_type:
        body = site_health_result(json.loads(body))
    elif 'html' in content_type:
        body = html_body(theme_editor_tree(site_health_info(body)))
    elif body and ('xml' in content_type or 'rss' in content_type or 'atom' in content_type):
        # Only a non-empty XML body is canonicalised. An empty one (a 304 or a
        # redirect) is compared as the empty string, so both sides must match.
        body = ET.canonicalize(body, with_comments=True)
    return {'status': response['status'], 'headers': headers, 'body': body}


def differences(expected, actual):
    result = []
    for key in ('status', 'headers', 'body'):
        if json.dumps(expected[key], sort_keys=True) != json.dumps(actual[key], sort_keys=True):
            before = json.dumps(expected[key], ensure_ascii=False, indent=2, sort_keys=True).splitlines()
            after = json.dumps(actual[key], ensure_ascii=False, indent=2, sort_keys=True).splitlines()
            result.append({'field': key, 'diff': '\n'.join(difflib.unified_diff(before, after, fromfile='reference', tofile='wprs', lineterm=''))})
    return result
