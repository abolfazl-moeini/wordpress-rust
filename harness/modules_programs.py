"""Random WP_Script_Modules programs for the general-template:modules suite."""
import random

IDS = ['@a/one', '@a/two', '@wordpress/a11y', 'm3', 'm4', 'dyn', '5', 'x-y']
SRCS = ['/wp-includes/js/m.js', 'http://cdn.test/m.js', '', '0', 'rel/x.js?a=1', 'https://h.test/a b.js#f', '//cdn.test/z.js']
VERSIONS = [False, None, '1.0', '', '0', 7, True]
ARGS = [{}, {'in_footer': True}, {'in_footer': 0}, {'fetchpriority': 'high'}, {'fetchpriority': 'low', 'in_footer': True},
        {'fetchpriority': 'bogus'}, {'fetchpriority': 'auto'}]
DATA = [{'a': 1}, {'t': '</script><x>', 'u': 'é  ', 'n': None}, [], ['list'], 'scalar', {'nested': {'k': [1, 2]}}]
PRINTS = ['import_map', 'head', 'enqueued', 'preloads', 'data', 'a11y', 'translations']


def _deps(rng, mid):
    earlier = IDS[:IDS.index(mid)] + ['missing']
    out = []
    for dep in rng.sample(earlier, min(len(earlier), rng.randrange(0, 3))):
        out.append(rng.choice([dep, {'id': dep}, {'id': dep, 'import': 'dynamic'}, {'id': dep, 'import': 'static'}]))
    if rng.random() < 0.05:
        out.append(rng.choice([{'import': 'dynamic'}, 5, {'id': 3}]))
    return out


def program(rng):
    steps = []
    for mid in rng.sample(IDS, rng.randrange(2, 7)):
        steps.append(['register', mid, rng.choice(SRCS), _deps(rng, mid), rng.choice(VERSIONS), rng.choice(ARGS)])
    for _ in range(rng.randrange(2, 14)):
        mid = rng.choice(IDS)
        op = rng.random()
        if op < 0.35:
            steps.append(['enqueue', mid, rng.choice(SRCS), _deps(rng, mid), rng.choice(VERSIONS), rng.choice(ARGS)])
        elif op < 0.42:
            steps.append([rng.choice(['dequeue', 'deregister']), mid])
        elif op < 0.52:
            steps.append(['set_fetchpriority', mid, rng.choice(['low', 'high', 'auto', '', 'bogus'])])
        elif op < 0.58:
            steps.append(['set_in_footer', mid, rng.choice([True, False])])
        elif op < 0.62:
            steps.append(['set_translations', mid, 'default'])
        elif op < 0.7:
            steps.append(['data', mid, rng.choice(DATA)])
        elif op < 0.78:
            steps.append(['classic', rng.choice(['c1', 'c2', 'c3']), rng.sample(['c1', 'c2'], rng.randrange(0, 2)),
                          rng.choice([[mid], [{'id': mid}], ['missing'], [mid, 'm3'], 'bad']), rng.random() < 0.7])
        elif op < 0.84:
            steps.append([rng.choice(['get_queue', 'get_registered']), mid])
        else:
            steps.append(['print', rng.choice(PRINTS)])
    for which in rng.sample(PRINTS, rng.randrange(1, len(PRINTS) + 1)):
        steps.append(['print', which])
    return {'op': 'modules', 'steps': steps}


def programs(count=1200):
    rng = random.Random(20261211)
    return [program(rng) for _ in range(count)]
