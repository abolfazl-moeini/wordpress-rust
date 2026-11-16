"""do_blocks programs over static core blocks; results come from pinned PHP.

Only blocks and attributes whose render-hook defaults are fully ported are
generated (no layout/duotone/aspect-ratio/interactivity supports, no style
attributes); dynamic blocks are excluded. Unregistered names exercise the
plain WP_Block path, including inner blocks.
"""
import json
import random

FUNCTION = 'do_blocks'
SOURCE = 'wp-includes/blocks.php'
COUNT = 1024

STATIC = ['paragraph', 'code', 'html', 'list-item', 'preformatted', 'pullquote', 'separator', 'spacer',
          'table', 'verse', 'audio', 'more', 'nextpage', 'text-columns', 'math']
UNREGISTERED = ['my/wrap', 'plugin/box', 'core/unknown-block']
INNER = ['<p>text</p>', '<p class="x">Reference &amp; café.</p>', '', '\n<p>Welcome.</p>\n',
         '<div><p>a</p></div>', '<!-- c --><p>x</p>', '<p id="p1" class="a b">t</p>', 'plain text',
         '<hr class="wp-block-separator"/>', '<pre class="wp-block-code"><code>x &lt; y</code></pre>',
         '<P CLASS="UP">x</P>', '<p>wp-note</p>', '<p><mark>m</mark></p>', '   ',
         '<p>a <mark class="wp-note" data-id="1">b<mark>c</mark></mark> d</p>', '<p><mark class="x wp-note">n</mark></mark></p>']
CLASSES = [None, 'x', 'wp-elements-abc123 y', 'a wp-custom-css-9f z', 'one\ttwo',
           'wp-elements-', 'has-wp-elements-x']


def attrs(rng):
    out = {}
    if rng.random() < .4:
        cls = rng.choice(CLASSES)
        if cls is not None:
            out['className'] = cls
    if rng.random() < .15:
        out['anchor'] = 'a1'
    if rng.random() < .15:
        out['metadata'] = rng.choice([{'blockVisibility': False}, {'blockVisibility': True}, {'name': 'n'},
                                      {'blockVisibility': {}}, {'blockVisibility': {'viewport': {}}}])
    if rng.random() < .1:
        out['dropCap'] = rng.choice([True, False])
    return out


def block(rng, depth=0):
    if depth < 2 and rng.random() < .15:
        name = rng.choice(UNREGISTERED)
        inner = ''.join(block(rng, depth + 1) for _ in range(1 + rng.randrange(3)))
        a = attrs(rng)
        head = f'<!-- wp:{name}{" " + json.dumps(a) if a else ""} -->'
        return f'{head}<div class="w">{inner}</div><!-- /wp:{name} -->'
    name = rng.choice(STATIC)
    a = attrs(rng)
    head = f'<!-- wp:{name}{" " + json.dumps(a) if a else ""}'
    if rng.random() < .1:
        return head + ' /-->'
    return f'{head} -->{rng.choice(INNER)}<!-- /wp:{name} -->'


def programs():
    rng = random.Random(20261118)
    out = []
    for i in range(COUNT):
        parts = []
        for _ in range(1 + rng.randrange(4)):
            parts.append(block(rng))
            parts.append(rng.choice(['', '\n\n', '\n', ' free <b>html</b> ']))
        if i % 17 == 0:
            parts = [rng.choice(INNER)]
        out.append({'hex': ''.join(parts).encode().hex()})
    return out
