"""HTML decoder inputs; results always come from pinned WP_HTML_Decoder."""
from html.entities import html5
import random

FUNCTION = 'WP_HTML_Decoder::decode'
SOURCE = 'wp-includes/html-api/class-wp-html-decoder.php'
COUNT = 4096


def programs():
    rng = random.Random(20261116)
    seeds = [b'', b'&', b'&#', b'&#x', b'&#;', b'&#x;', b'&bogus;', b'&notin;',
             b'&notit;', b'&AMP=1', b'&ampx', b'&fjlig;ord', b'A&Tab;B', b'\xff&copy;\x00',
             b'&#0000000000000000000000;', b'&#x0000000010ffff;', b'&#1114112;',
             b'&#xD800;', b'&#x110000;', b'&#999999999999999999999999;', b'&notin',
             b'&#xFFFFFFFFFFFFFFFF;', b'&notinva;&notinvb;', b'&AMP;&amp;']
    seeds += [f'&#{p};'.encode() for p in range(0x7f, 0xa1)]
    points = [-9223372036854775808, -1, 0, 1, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff,
              0xd800, 0xdfff, 0xe000, 0xffff, 0x10000, 0x10ffff, 0x110000,
              0x7fffffff, 0x100000000, 9223372036854775807]
    out = []
    for i in range(COUNT):
        if i < len(html5):
            name = sorted(html5)[i]
            token = ('&' + name).encode()
            # Every spelling is exercised with all ambiguous attribute followers.
            text = b'|'.join(token + tail for tail in [b'', b'=', b'a', b'9', b';', b'\xff', b' ', b'&amp;'])
            prefix = html5[name].encode()[:i % 6]
        else:
            token = rng.choice(seeds)
            text = token if i % 3 == 0 else token + rng.choice(seeds) + bytes(rng.randrange(256) for _ in range(i % 5))
            prefix = rng.choice([b'', b'A', b'a', b'&', b'fj', b'f', b'fr', b'\xff', b'\xe2', text[:3]])
        out.append({'hex':text.hex(), 'prefix':prefix.hex(), 'insensitive':bool(i % 2),
                    'context':'attribute' if i % 2 else 'data',
                    'at': [0, 0, 0, 1, len(text), len(text) + 1][i % 6],
                    'length':37, 'point':points[i % len(points)] if i % 3 else rng.randrange(-100, 0x120000)})
    return out
