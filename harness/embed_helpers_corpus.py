"""Golden inputs for pure parts of embed.php and WP_Embed."""
import random
import re

COUNTS = {'wp_embed_defaults': 32, 'WP_Embed::get_embed_handler_html': 128}
GOLDENS = {'wp_embed_defaults': ('wp-includes/embed.php', 32), 'WP_Embed::get_embed_handler_html': ('wp-includes/class-wp-embed.php', 128)}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def conv(v):
    if isinstance(v, str):
        return hx(v)
    if isinstance(v, dict):
        if len(v) == 1 and ('array' in v or 'hex' in v):
            return v
        return arr(list(v.items()))
    if isinstance(v, list):
        return arr(list(enumerate(v)))
    return v


def arr(pairs):
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


URLS = ['https://example.com/a.mp3', 'https://example.com/v.mp4?x=1&y=2', 'https://x.test/watch?v=12', 'http://x.test/', 'javascript:alert(1)', '', 'https://ünï.test/ä b',
        'https://example.com/"quoted"', 'https://example.org/page']
REGEXES = ['#\\.mp3$#i', '#\\.mp4#i', '#^https://x\\.test/watch\\?v=(\\d+)#', '#example\\.com#', '#.#', '#^$#', '#nomatch#', '#\\.org/(\\w+)#']
CALLBACKS = [{'kind': 'audio'}, {'kind': 'video'}, {'kind': 'audio'}, {'kind': 'video'}, {'kind': 'false'}, {'kind': 'html', 'html': hx('<b>h</b>')}, {'kind': 'match', 'n': 1}, {'kind': 'match', 'n': 0}, {'kind': 'bad'}]


def programs_for(name):
    rng = random.Random(f'embed-helpers:{name}:v1')
    n = COUNTS[name]
    out = []
    if name == 'wp_embed_defaults':
        for _ in range(n):
            out.append({'url': hx(rng.choice(URLS)), 'content_width': rng.choice([None, 0, 300, '640', 800, 5000, -5, 'abc', '', 1.7]), 'hook': rng.choice([False, True])})
        return out
    for _ in range(n):
        ops = []
        sequence = ['register'] * rng.randrange(1, 4) + [rng.choice(['unregister', 'link'])] * rng.randrange(0, 2) + ['get'] * rng.randrange(1, 4)
        registered = []
        for kind in sequence:
            hid = rng.choice(['a', 'b', 'c'])
            if kind == 'register':
                regex = rng.choice(REGEXES)
                registered.append(regex)
                ops.append({'op': kind, 'id': hx(hid), 'regex': hx(regex), 'callback': rng.choice(CALLBACKS), 'priority': rng.choice([10, 10, 5, 20, 9999])})
            elif kind == 'unregister':
                ops.append({'op': kind, 'id': hx(hid), 'priority': rng.choice([10, 5, 20])})
            elif kind == 'get':
                attr = rng.choice([{}, {'width': 200}, {'width': 100, 'height': 50}, {'height': '7'}, {'width': 0, 'height': 0}])
                pool = [u for u in URLS if any(re.search(r[1:-2] if r.endswith('#i') else r[1:-1], u, re.I if r.endswith('#i') else 0) for r in registered)]
                url = rng.choice(pool) if pool and rng.random() < 0.8 else rng.choice(URLS)
                ops.append({'op': kind, 'attr': conv(attr), 'url': hx(url)})
            else:
                ops.append({'op': kind, 'url': hx(rng.choice(URLS)), 'linkify': rng.choice([True, False]), 'rfof': rng.choice([False, False, True])})
        out.append({'ops': ops, 'hook': rng.choice([False, True]), 'content_width': rng.choice([None, 300, 640])})
    return out
