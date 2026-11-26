"""Golden inputs for WP_Interactivity_API_Directives_Processor."""
import random

COUNTS = {'WP_Interactivity_API_Directives_Processor::next_balanced_tag_closer_tag': 160}
GOLDENS = {n: ('wp-includes/interactivity-api/class-wp-interactivity-api-directives-processor.php', c) for n, c in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


DOCS = [
    '<div><p>a</p></div>', '<template><div>x</div></template>', '<template>a<template>b</template>c</template>d',
    '<svg><g data-wp-x="1"></g></svg><p>t</p>', '<math><mi>x</mi></math>', '<ul><li>1<li>2</ul>', '<div><br><img src=x></div>',
    '<script>var a = "<div>";</script><p>z</p>', '<style>p{}</style><b>b</b>', '<textarea><b></textarea>', '<title>t</title>',
    '<div><div><div>n</div></div></div>', '<template data-wp-each="x"><li data-wp-text="y"></li></template><i>after</i>',
    '<svg><g data-wp-x="1"><g data-wp-y></g></g></svg><p>t</p>', '<svg><path data-wp-bind--d="a"/><text data-wp-text="t">x</text></svg>', '<math><mi data-wp-context="{}">x</mi></math>', '<svg><svg data-wp-a><g/></svg></svg>',
    '<p>unclosed<div>x', '<template></template>', '<svg data-wp-bind--x="a"><circle/></svg>', '<template>&amp; <b>x</b></template>',
    '<div></div></div><p>', '<iframe>x</iframe><xmp><p></xmp>', '<TEMPLATE><DIV>up</DIV></TEMPLATE>',
]
TAGS = ['TEMPLATE', 'DIV', 'P', 'SVG', 'UL', 'LI', 'B']
TEXTS = ['new', '', '<b>&"x\'', '0', 'a & b', 'ünï']


def program(rng):
    # set_bookmark() on a processor that has not matched a token is a fatal TypeError in PHP.
    ops = [{'op': 'next_tag', 'closers': rng.choice([False, True])}]
    for _ in range(rng.randrange(2, 9)):
        kind = rng.choice(['next_tag', 'next_tag', 'skip', 'tag', 'is_closer', 'content', 'set_content', 'append', 'skip', 'balanced',
                           'balanced', 'has_closer', 'html'])
        if kind == 'next_tag':
            op = {'op': kind, 'closers': rng.choice([False, True])}
            if rng.random() < 0.3:
                op['tag'] = rng.choice(TAGS)
            ops.append(op)
        elif kind in ('set_content', 'append'):
            ops.append({'op': kind, 'text': hx(rng.choice(TEXTS))})
        else:
            ops.append({'op': kind})
    return ops


def programs_for(name):
    rng = random.Random(f'interactivity-directives:{name}:v1')
    return [{'html': hx(rng.choice(DOCS)), 'ops': program(rng)} for _ in range(COUNTS[name])]
