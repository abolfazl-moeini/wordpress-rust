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
            content = [element.text or '']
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
    if 'json' in content_type:
        body = json.loads(body)
    elif 'html' in content_type:
        body = html_body(body)
    elif 'xml' in content_type or 'rss' in content_type or 'atom' in content_type:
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
