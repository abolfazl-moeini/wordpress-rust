"""Reference object-cache scenarios; no expected results are authored here."""
import random


def programs():
    cases = []
    numbers = [None, False, True, 0, 1, -1, 1.5, -0.5, '0', '01', '1.0', ' 42 ',
               '1e3', '1e-3', '42suffix', 'foo', [], [1], {}, {'x': 1},
               '9223372036854775807', '-9223372036854775808', '9223372036854775808',
               '-9223372036854775809', '.5', '-.5', '+42', '1e', '0x10']
    offsets = [1, -2, '3suffix', '-9223372036854775808']
    for value in numbers:
        for offset in offsets:
            cases.append({'multisite': False, 'ops': [
                {'op': 'get', 'key': 'n'}, {'op': 'add', 'key': 'n', 'data': value},
                {'op': 'get', 'key': 'n'}, {'op': 'add', 'key': 'n', 'data': 'duplicate'},
                {'op': 'incr', 'key': 'n', 'offset': offset}, {'op': 'get', 'key': 'n'},
                {'op': 'decr', 'key': 'n', 'offset': offset}, {'op': 'get', 'key': 'n'},
                {'op': 'replace', 'key': 'missing', 'data': 1}, {'op': 'delete', 'key': 'n'},
                {'op': 'get', 'key': 'n'}]})
    for multisite in [False, True]:
        for group in ['', '0', 'default', 'g', '1', '01']:
            for key in ['0', 0, '01', 'é', '\f']:
                cases.append({'multisite': multisite, 'ops': [
                    {'op': 'set', 'key': key, 'data': False, 'group': group, 'expire': -1},
                    {'op': 'get', 'key': key, 'group': group, 'force': True},
                    {'op': 'switch', 'id': 2}, {'op': 'get', 'key': key, 'group': group},
                    {'op': 'set', 'key': key, 'data': None, 'group': group},
                    {'op': 'global', 'groups': [group]}, {'op': 'get', 'key': key, 'group': group},
                    {'op': 'switch', 'id': 1}, {'op': 'get', 'key': key, 'group': group},
                    {'op': 'flush_group', 'group': group}, {'op': 'get', 'key': key, 'group': group}]})
    for group in ['', '0', 'bulk', '1']:
        cases.append({'multisite': True, 'ops': [
            {'op': 'set_multiple', 'data': {'0': False, '01': None, 'name': [1, 2]}, 'group': group},
            {'op': 'get_multiple', 'keys': ['0', 0, '01', 'missing', 'name'], 'group': group},
            {'op': 'add_multiple', 'data': {'0': 1, 'new': 2}, 'group': group},
            {'op': 'delete_multiple', 'keys': ['0', '0', '01', 'missing'], 'group': group},
            {'op': 'get_multiple', 'keys': ['0', '01', 'new', 'name'], 'group': group},
            {'op': 'suspend', 'value': True}, {'op': 'add', 'key': 'suspended', 'data': 1},
            {'op': 'set', 'key': 'not-suspended', 'data': 1}, {'op': 'suspend', 'value': 'false'},
            {'op': 'suspend', 'value': False}, {'op': 'add', 'key': 'suspended', 'data': 1},
            {'op': 'flush'}, {'op': 'get', 'key': 'not-suspended'}]})
    # Numeric global group names are renumbered by PHP array_merge.
    cases.append({'multisite': True, 'ops': [
        {'op': 'global', 'groups': ['1', '2']}, {'op': 'global', 'groups': ['1', '2']},
        {'op': 'set', 'key': 'k', 'data': 'one', 'group': '1'},
        {'op': 'set', 'key': 'k', 'data': 'five', 'group': '5'},
        {'op': 'switch', 'id': 2}, {'op': 'get', 'key': 'k', 'group': '1'},
        {'op': 'get', 'key': 'k', 'group': '5'}]})
    rng = random.Random(20261115)
    while len(cases) < 256:
        ops = []
        for _ in range(24):
            operation = rng.choice(['set', 'add', 'replace', 'get', 'delete', 'incr', 'decr', 'flush_group'])
            op = {'op': operation, 'key': rng.choice(['0', 0, '01', 'n', 'other']),
                  'group': rng.choice(['', 'default', 'g', 'global', '1'])}
            if operation in ['set', 'add', 'replace']:
                op['data'] = rng.choice(numbers)
            elif operation in ['incr', 'decr']:
                op['offset'] = rng.choice(offsets)
            ops.append(op)
        ops += [{'op': 'supports', 'feature': feature} for feature in ['get_multiple', 'flush_runtime', 'flush_group', 'unknown']]
        cases.append({'multisite': bool(rng.randrange(2)), 'ops': ops})
    assert len(cases) == 256
    return cases
