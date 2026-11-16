"""Source-directed PHP tag states and WordPress plain-text sanitization inputs."""
import random

FUNCTIONS = ('wp_strip_all_tags', 'wp_pre_kses_less_than', '_sanitize_text_fields',
             'sanitize_text_field', 'sanitize_textarea_field')


def programs(function):
    seeds = [b'', b'plain', b' a \t\r\n b ', b'<b>bold</b>', b'<script>x</script>tail',
             b'<STYLE a="b">x\n</style>tail', b'<scripture>x</script>', b'<script>x',
             b'a < b > c', b'<\na>', b'<<b>x</b>', b'<b title="a>b">x</b>',
             b'<b title=\'a>b\'>x', b'<!-- comment -->x', b'<!-- "> -->x',
             b'<?php echo "?>"; ?>x', b'<?xml version="1.0"?>x', b'x<?xml a="-">x?>y',
             b'<!DOCTYPE html>x', b'<!foo "a>b">x', b'<\x00b>x</b>', b'0\x00a\x00',
             b'<a <b>>x', b'<a "x<y">z', b'<!-- unfinished', b'<!---->x', b'>x<>y',
             b'<b>a&b &bogus; &#x20; &amp;</b>', b'%41%42%4a%4A%xx', b'%4%31a',
             b'a %20  b\n\t c', b'%25%41', b'\xffa\xe2\x8c', 'café 中 😀'.encode(),
             b'< a href="x">text</a>', b'<?php f(1); ?>ok', b'<script>one</script><style>two</style>',
             b'<a\x0bb>x</a>', b'\x0ca\x0c', b'<\xff>bytes</\xff>']
    rng = random.Random(20261119)
    out = []
    for i in range(1024):
        text = seeds[i % len(seeds)]
        if i >= 256:
            text = rng.choice(seeds) + rng.choice([b'<', b'>', b'"', b"'", b'--', b'\\', b'\0', b'']) + rng.choice(seeds)
        case = {'hex': text.hex(), 'flag': bool(i % 2)}
        if function not in ['wp_pre_kses_less_than', 'wp_strip_all_tags'] and i < 20:
            case = {'value': [None, False, True, 0, 1, -1, 1.5, [], [1], {'x':1}][i % 10], 'flag':bool(i % 2)}
        if i % 13 == 0:
            case['filter'] = [False, None, 'replacement', ['array']][(i // 13) % 4]
        if i % 17 == 0:
            case['escape_filter'] = ['<&', '<script>injected</script>', 'escaped', ''][(i // 17) % 4]
        out.append(case)
    return out
