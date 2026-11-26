"""Golden inputs for the nav menu location functions."""
import random

COUNTS = {'wp_map_nav_menu_locations': 200}
GOLDENS = {'wp_map_nav_menu_locations': ('wp-includes/nav-menu.php', 200)}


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


LOCS = ['primary', 'secondary', 'menu-1', 'menu-2', 'main', 'footer', 'social', 'header-nav', 'top', 'bottom', 'subsidiary', 'x', 'Primary-Menu', 'extra', 'navigation', 'my-social']


def locations(rng, n_min, n_max, values=True):
    d = {}
    for loc in rng.sample(LOCS, rng.randrange(n_min, n_max + 1)):
        d[loc] = rng.choice([0, 5, 7, '', None, 12, 'Name']) if values else 'Desc ' + loc
    if rng.random() < 0.1:
        d[0] = 'zero'
    return d


def programs_for(name):
    rng = random.Random(f'nav-menu-registry:{name}:v1')
    out = []
    for _ in range(COUNTS[name]):
        ops = []
        for _ in range(rng.randrange(1, 7)):
            kind = rng.choice(['register', 'register', 'register_one', 'unregister', 'unregister', 'has', 'locations', 'map', 'map', 'map', 'valid', 'changed'])
            if kind == 'register':
                ops.append({'op': kind, 'locations': conv(locations(rng, 0, 3, False))})
            elif kind == 'register_one':
                ops.append({'op': kind, 'key': conv(rng.choice(LOCS + [3])), 'desc': conv(rng.choice(['d', 'e']))})
            elif kind == 'unregister':
                ops.append({'op': kind, 'key': conv(rng.choice(LOCS + [0]))})
            elif kind == 'has':
                ops.append({'op': kind, 'key': conv(rng.choice(LOCS)), 'mod': conv(rng.choice([None, False, {}, locations(rng, 0, 4), locations(rng, 1, 3)])), 'hook': rng.choice([False, True])})
            elif kind == 'locations':
                ops.append({'op': kind, 'mod': conv(rng.choice([None, False, 'str', {}, locations(rng, 1, 3)]))})
            elif kind == 'map':
                ops.append({'op': kind, 'new': conv(locations(rng, 0, 4)), 'old': conv(rng.choice([{}, locations(rng, 1, 1), locations(rng, 1, 4), locations(rng, 2, 5)]))})
            elif kind == 'valid':
                ops.append({'op': kind, 'item': conv(rng.choice([{}, {'_invalid': True}, {'_invalid': False}, {'_invalid': 0}, {'_invalid': 'x'}, {'_invalid': None}, {'a': 1}]))})
            else:
                ops.append({'op': kind, 'mod': conv(rng.choice([{}, locations(rng, 1, 3)])), 'switch': conv(rng.choice([{}, locations(rng, 1, 1), locations(rng, 1, 4), locations(rng, 2, 5)]))})
        out.append({'registered': conv(rng.choice([None, {}, locations(rng, 1, 4, False), locations(rng, 1, 1, False), locations(rng, 2, 6, False)])), 'support': rng.choice([False, True]), 'ops': ops})
    return out
