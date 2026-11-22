"""Synced pattern (core/block) and footnotes parity probes (state suite).
The smoke fixture has no wp_block posts and no post with footnotes meta, so
this suite saves a checkpoint, inserts fixed-ID probe posts
(harness/php/probe-posts.php), transfers that state, compares the renderers
exactly against the pinned PHP and restores the checkpoint, even on failure."""
import json
import theme_check

SUITE = 'synced_blocks_check'
FOOTNOTES_CASE = SUITE + ':footnotes'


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


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected not in (SUITE, FOOTNOTES_CASE):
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
        native.wp('eval-file', str(root / 'harness/php/probe-posts.php'), 'insert', json.dumps(ROWS))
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
        if selected != FOOTNOTES_CASE:
            results.append(theme_check._probe_blocks(native, root, local, binary, config, SUITE, PATHS,
                                                     [(0, block) for block in BLOCKS]))
        results.append(theme_check._probe_blocks(native, root, local, binary, config, FOOTNOTES_CASE, FOOTNOTES_PATHS,
                                                 [(0, block) for block in FOOTNOTES_BLOCKS]))
        return results
    finally:
        try:
            native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
        finally:
            transfer()
