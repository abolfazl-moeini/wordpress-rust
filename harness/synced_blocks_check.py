"""Synced pattern (core/block) and footnotes parity probes (state suite).
The smoke fixture has no wp_block posts and no post with footnotes meta, so
this suite saves a checkpoint, inserts fixed-ID probe posts
(harness/php/probe-posts.php), transfers that state, compares the renderers
exactly against the pinned PHP and restores the checkpoint, even on failure."""
import json
import subprocess
import time

import instance
import theme_check
from compare import differences, normalized

SUITE = 'synced_blocks_check'
FOOTNOTES_CASE = SUITE + ':footnotes'
EMBED_CASE = SUITE + ':embed'


def block(name, attrs=None):
    return f'<!-- wp:{name} ' + json.dumps(attrs) + ' /-->' if attrs else f'<!-- wp:{name} /-->'


PATTERNS = {
    90001: ('publish', '', '<!-- wp:paragraph --><p>Synced paragraph.</p><!-- /wp:paragraph -->\n<!-- wp:post-title /-->'),
    90002: ('draft', '', '<!-- wp:paragraph --><p>Draft pattern.</p><!-- /wp:paragraph -->'),
    90003: ('publish', 'secret', '<!-- wp:paragraph --><p>Protected pattern.</p><!-- /wp:paragraph -->'),
    90004: ('publish', '', '<!-- wp:paragraph --><p>Recursive.</p><!-- /wp:paragraph --><!-- wp:block {"ref":90004} /-->'),
    90005: ('publish', '', 'Classic pattern text\n\nwith two paragraphs.'),
    90006: ('publish', '', '<!-- wp:block {"ref":90001} /--><!-- wp:block {"ref":90004} /-->'),
    90007: ('publish', '', '<!-- wp:group {"layout":{"type":"constrained"}} --><div class="wp-block-group"><!-- wp:heading --><h2 class="wp-block-heading">Grouped</h2><!-- /wp:heading --><!-- wp:latest-posts {"postsToShow":2} /--></div><!-- /wp:group -->'),
    90008: ('publish', '', '<!-- wp:paragraph {"style":{"color":{"text":"#123456"}}} --><p class="has-text-color" style="color:#123456">Styled [gallery ids="1"] text.</p><!-- /wp:paragraph -->'),
}
ROWS = {id: ['wp_block', *row] for id, row in PATTERNS.items()}
FOOTNOTES = [
    {'id': 'fn-1', 'content': 'See <a href="https://example.com" onclick="evil()">source</a> &amp; <em>note</em><script>x</script>'},
    {'id': 'fn-2', 'content': 'Plain &amp; entity &mdash; &#8212; back\\slash'},
]


def slashed(value):
    # probe-posts.php stores meta with add_post_meta(), which unslashes it.
    return json.dumps(value).replace('\\', '\\\\')


ROWS.update({
    90501: ['post', 'publish', '', '<p>With notes.</p>', {'footnotes': slashed(FOOTNOTES)}, 0, 'Footnotes HTML'],
    90502: ['post', 'publish', 'secret', '<p>Locked notes.</p>', {'footnotes': json.dumps([{'id': 'fn-lock', 'content': '<strong>Hidden</strong>'}])}, 0, 'Locked Footnotes'],
    90503: ['page', 'publish', '', '<p>Empty notes.</p>', {'footnotes': '[]'}, 0, 'Empty Footnotes'],
    90504: ['post', 'publish', '', '<p>Bad notes.</p>', {'footnotes': 'not json'}, 0, 'Bad Footnotes'],
})


def embed(url, attrs, classes, caption=''):
    figcaption = f'<figcaption class="wp-element-caption">{caption}</figcaption>' if caption else ''
    return (f'<!-- wp:embed {json.dumps(attrs)} -->\n<figure class="wp-block-embed {classes}">'
            f'<div class="wp-block-embed__wrapper">\n{url}\n</div>{figcaption}</figure>\n<!-- /wp:embed -->')


# core/embed is static: its URL reaches WP_Embed::autoembed through the_content
# (core/post-content). Outbound HTTP is blocked, so oEmbed providers fail and
# leave the URL; this site's own URLs embed through wp_filter_pre_oembed_result.
def embed_rows(home):
    youtube = 'https://www.youtube.com/watch?v=dQw4w9WgXcQ'
    rows = {
        90601: embed(youtube, {'url': youtube, 'type': 'video', 'providerNameSlug': 'youtube', 'responsive': True,
                               'className': 'wp-embed-aspect-16-9 wp-has-aspect-ratio'},
                     'is-type-video is-provider-youtube wp-block-embed-youtube wp-embed-aspect-16-9 wp-has-aspect-ratio',
                     'A <em>video</em> caption'),
        90602: embed('https://example.org/clip.mp4', {'url': 'https://example.org/clip.mp4'}, ''),
        90603: embed('https://example.org/song.mp3', {'url': 'https://example.org/song.mp3', 'align': 'wide'}, 'alignwide'),
        90604: embed('https://example.org/some/page', {'url': 'https://example.org/some/page', 'className': 'extra'}, 'extra'),
        90605: embed(home + '/?p=1', {'url': home + '/?p=1', 'type': 'wp-embed', 'providerNameSlug': 'test'},
                     'is-type-wp-embed is-provider-test wp-block-embed-test'),
        90606: embed(home + '/?page_id=2', {'url': home + '/?page_id=2', 'type': 'wp-embed'}, 'is-type-wp-embed'),
    }
    return {id: ['post', 'publish', '', content, {}, 0, f'Embed {id}'] for id, content in rows.items()}


EMBED_PATHS = ['/?p=%d' % id for id in range(90601, 90605)]
# Local embeds carry wp_generate_password() secrets, which the HTTP comparator
# masks (NORMALISE.md, post embed template randoms): compare served pages.
EMBED_PAGES = ['/?p=90605', '/?page_id=2', '/?p=90606', '/?p=90605']
EMBED_BLOCKS = ['<!-- wp:query {"query":{"inherit":true}} --><div class="wp-block-query"><!-- wp:post-template -->'
                '<!-- wp:post-content /--><!-- /wp:post-template --></div><!-- /wp:query -->']
PATHS = ['/', '/?p=1', '/?page_id=2']
BLOCKS = [
    block('block'),
    block('block', {'ref': 90001}),
    block('block', {'ref': '90001'}),
    block('block', {'ref': 90001.0, 'className': 'ignored'}),
    block('block', {'ref': 90002}),
    block('block', {'ref': 90003}),
    block('block', {'ref': 90004}),
    block('block', {'ref': 90005}),
    block('block', {'ref': 90006}),
    block('block', {'ref': 90007}),
    block('block', {'ref': 90008}),
    block('block', {'ref': 1}),
    block('block', {'ref': 99999}),
    block('block', {'ref': 'abc'}),
    block('block', {'ref': 90001, 'content': {'x': {'values': {'a': 1}}}}),
    block('block', {'ref': 90001}) + block('block', {'ref': 90001}),
]
FOOTNOTES_PATHS = ['/', '/?p=90501', '/?p=90502', '/?page_id=90503', '/?p=90504', '/?p=1', '/?p=999']
# Footnotes read the postId block context: inside the main query's post
# template it reaches each queried post's footnotes meta.
FOOTNOTES_BLOCKS = [
    block('footnotes'),
    block('footnotes', {'className': 'x', 'anchor': 'notes'}),
    block('footnotes', {'backgroundColor': 'base', 'textColor': 'contrast', 'fontSize': 'small'}),
    block('footnotes', {'style': {'color': {'text': '#112233', 'background': '#fefefe'},
                                  'elements': {'link': {'color': {'text': '#ff0000'}}},
                                  'typography': {'fontStyle': 'italic', 'fontWeight': '300', 'lineHeight': '1.5',
                                                 'letterSpacing': '0.2em', 'textTransform': 'uppercase'},
                                  'spacing': {'padding': {'top': '1rem'}, 'margin': {'bottom': 'var:preset|spacing|30'}},
                                  'border': {'radius': '4px', 'width': '1px', 'style': 'solid', 'color': '#000000'}}}),
]
FOOTNOTES_BLOCKS = [FOOTNOTES_BLOCKS[0]] + [
    '<!-- wp:query {"query":{"inherit":true}} --><div class="wp-block-query"><!-- wp:post-template -->'
    + markup + '<!-- /wp:post-template --></div><!-- /wp:query -->' for markup in FOOTNOTES_BLOCKS]


def embed_case(native, root, local, binary, config, fetch):
    result = theme_check._probe_blocks(native, root, local, binary, config, EMBED_CASE, EMBED_PATHS,
                                       [(0, block) for block in EMBED_BLOCKS])
    port = instance.ports()[1]
    native.available(port)
    base = f'http://127.0.0.1:{port}'
    with (local / 'synced-blocks-server.log').open('w') as log:
        server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                   '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Synced-blocks test server exited; inspect synced-blocks-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Synced-blocks test server did not become ready')
            # The second /?p=90605 reads the embed the first one cached in post meta.
            for path in EMBED_PAGES:
                reference = fetch(instance.reference_base(), path)
                actual = fetch(base, path)
                found = differences(normalized(reference), normalized(actual))
                if found:
                    result['differences'].append({'path': path, 'differences': found})
        finally:
            server.terminate()
            server.wait(timeout=10)
    result['programs'] += len(EMBED_PAGES)
    result['passed'] = not result['differences']
    return result


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected not in (SUITE, FOOTNOTES_CASE, EMBED_CASE):
        return []
    pristine = local / 'synced-blocks-fixture-checkpoint.json'
    state = local / 'synced-blocks-state-check.json'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    snapshot_php = str(root / 'harness/php/snapshot.php')

    def transfer():
        native.wp('eval-file', snapshot_php, 'transfer', str(state))
        if not json.loads(state.read_text())['passed']:
            raise RuntimeError('Synced-blocks fixture transfer differs')

    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    try:
        home = native.wp('option', 'get', 'home').strip()
        native.wp('eval-file', str(root / 'harness/php/probe-posts.php'), 'insert', json.dumps({**ROWS, **embed_rows(home)}))
        transfer()
        probe = local / 'synced-blocks-probe-paths.json'
        probe.write_text(json.dumps(['/']))
        try:
            reached = native.wp('eval-file', str(root / 'harness/php/theme-blocks-check.php'), str(probe), BLOCKS[1])
        finally:
            probe.unlink(missing_ok=True)
        if 'Synced paragraph.' not in reached:
            raise RuntimeError('Synced-blocks probe does not reach the wp_block post')
        probe.write_text(json.dumps(['/?p=90501']))
        try:
            reached = native.wp('eval-file', str(root / 'harness/php/theme-blocks-check.php'), str(probe), FOOTNOTES_BLOCKS[1])
        finally:
            probe.unlink(missing_ok=True)
        if 'fn-1' not in reached:
            raise RuntimeError('Synced-blocks probe does not reach the footnotes meta')
        results = []
        if selected == EMBED_CASE:
            return [embed_case(native, root, local, binary, config, fetch)]
        if selected != FOOTNOTES_CASE:
            results.append(theme_check._probe_blocks(native, root, local, binary, config, SUITE, PATHS,
                                                     [(0, block) for block in BLOCKS]))
        if selected != EMBED_CASE:
            results.append(theme_check._probe_blocks(native, root, local, binary, config, FOOTNOTES_CASE, FOOTNOTES_PATHS,
                                                     [(0, block) for block in FOOTNOTES_BLOCKS]))
        if selected is None or selected == SUITE:
            results.append(embed_case(native, root, local, binary, config, fetch))
        return results
    finally:
        try:
            native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
        finally:
            transfer()
