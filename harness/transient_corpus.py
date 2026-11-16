"""Native transient scenarios; the oracle records its actual clock per program."""
import random


def programs():
    cases = []
    values = [False, None, True, 0, 1, '', '0', 'plain', [1, False], {'nested': [1, 'x']}, '[1]']
    for value in values:
        for expiration in [-1, 0, 1, 3600, '3suffix', False, 1.5, '1e309']:
            cases.append({'clock': True, 'rows': [], 'snapshot': True, 'ops': [
                {'op': 'transient_get', 'name': 'subject'},
                {'op': 'transient_set', 'name': 'subject', 'value': value, 'expiration': expiration},
                {'op': 'transient_get', 'name': 'subject'},
                {'op': 'transient_set', 'name': 'subject', 'value': value, 'expiration': 0},
                {'op': 'transient_get', 'name': 'subject'}, {'op': 'flush'},
                {'op': 'transient_get', 'name': 'subject'},
                {'op': 'transient_set', 'name': 'subject', 'value': 'updated', 'expiration': 10},
                {'op': 'transient_get', 'name': 'subject'},
                {'op': 'transient_delete', 'name': 'subject'}, {'op': 'transient_get', 'name': 'subject'}]})
    for offset in [-1, 0, 1]:
        for autoload in ['on', 'off']:
            cases.append({'clock': True, 'rows': [
                {'name': '_transient_subject', 'value': 'cached', 'autoload': autoload},
                {'name': '_transient_timeout_subject', 'time_offset': offset, 'autoload': 'off'}],
                'snapshot': True, 'ops': [{'op': 'transient_get', 'name': 'subject'},
                                         {'op': 'transient_get', 'name': 'subject'}, {'op': 'load'}]})
    for timeout in ['', '0', '-1', 'garbage', '1e309', '-1e309', '1e3suffix', [], [1], None, True]:
        cases.append({'clock': True, 'rows': [
            {'name': '_transient_subject', 'value': 'cached', 'autoload': 'off'},
            {'name': '_transient_timeout_subject', 'value': timeout, 'autoload': 'off'}],
            'snapshot': True, 'ops': [{'op': 'transient_get', 'name': 'subject'}, {'op': 'flush'},
                                     {'op': 'transient_get', 'name': 'subject'}]})
    for hook in ['pre_transient_subject', 'transient_subject', 'pre_set_transient_subject', 'expiration_of_transient_subject']:
        replacements = [False, None, 0, 1, '3', [], 'filtered'] if hook != 'expiration_of_transient_subject' else [False, None, 0, 1, '3', 1.5, []]
        for value in replacements:
            cases.append({'clock': True, 'rows': [], 'snapshot': True, 'hooks': [{'hook': hook, 'return': value}],
                          'ops': [{'op': 'transient_set', 'name': 'subject', 'value': 'original', 'expiration': 1},
                                  {'op': 'transient_get', 'name': 'subject'}, {'op': 'flush'},
                                  {'op': 'transient_get', 'name': 'subject'}, {'op': 'transient_delete', 'name': 'subject'}]})
    for installing, external in [(True, False), (False, True), (True, True)]:
        for value in values:
            cases.append({'clock': True, 'rows': [], 'snapshot': True, 'installing': installing, 'external_cache': external,
                          'ops': [{'op': 'transient_set', 'name': 'subject', 'value': value, 'expiration': -1},
                                  {'op': 'transient_get', 'name': 'subject'},
                                  {'op': 'transient_delete', 'name': 'subject'},
                                  {'op': 'transient_get', 'name': 'subject'}]})
    rng = random.Random(20261119)
    while len(cases) < 256:
        cases.append({'clock': True, 'rows': [], 'snapshot': True,
                      'hooks': [{'hook': 'set_transient', 'read_transient': 'subject'}],
                      'ops': [{'op': 'transient_set', 'name': 'subject', 'value': rng.choice(values), 'expiration': rng.choice([-1, 0, 1])},
                              {'op': 'transient_get', 'name': 'subject'},
                              {'op': 'transient_set', 'name': 'subject', 'value': 'changed', 'expiration': rng.choice([-1, 0, 2])},
                              {'op': 'flush'}, {'op': 'transient_get', 'name': 'subject'},
                              {'op': 'transient_delete', 'name': 'subject'}]})
    assert len(cases) == 256
    for index, program in enumerate(cases):
        if index % 2 == 0 or any(row['name'].startswith('_transient_timeout_') for row in program['rows']):
            program['rows'].insert(0, {'name': 'anchor', 'value': 'stable', 'autoload': 'yes'})
    for offset in [-1, 0, 1]:
        cases.append({'clock': True, 'rows': [
            {'name': 'anchor', 'value': 'stable', 'autoload': 'yes'},
            {'name': '_transient_timeout_subject', 'time_offset': offset, 'autoload': 'off'}],
            'snapshot': True, 'ops': [{'op': 'transient_delete', 'name': 'subject'},
                                     {'op': 'transient_get', 'name': 'subject'}, {'op': 'flush'},
                                     {'op': 'transient_get', 'name': 'subject'}]})
    for name in ['0', 'é', 'é' * 80, 'n' * 172]:
        for expiration in [-1, 0]:
            cases.append({'clock': True, 'rows': [{'name': 'anchor', 'value': 'stable', 'autoload': 'yes'}],
                          'snapshot': True, 'ops': [{'op': 'transient_set', 'name': name, 'value': ['named'], 'expiration': expiration},
                                                   {'op': 'transient_get', 'name': name}, {'op': 'flush'},
                                                   {'op': 'transient_get', 'name': name}, {'op': 'transient_delete', 'name': name}]})
    assert len(cases) == 267
    # Target the site API differences rather than duplicating the full corpus.
    start = len(cases)
    anchor = {'name': 'anchor', 'value': 'stable', 'autoload': 'yes'}
    for value in [False, None, 0, '0', 'plain', [1, False], {'nested': [1, 'x']}, '[1]']:
        for expiration in [-1, 3600]:
            cases.append({'clock': True, 'rows': [anchor], 'snapshot': True, 'ops': [
                {'op': 'site_transient_get', 'name': 'subject'},
                {'op': 'site_transient_set', 'name': 'subject', 'value': value, 'expiration': expiration},
                {'op': 'site_transient_get', 'name': 'subject'},
                {'op': 'site_transient_set', 'name': 'subject', 'value': 'changed', 'expiration': 0},
                {'op': 'flush'}, {'op': 'site_transient_get', 'name': 'subject'},
                {'op': 'site_transient_delete', 'name': 'subject'}]})
    for name, offset in [('subject', -1), ('subject', 0), ('subject', 1),
                         ('update_core', -1), ('update_plugins', -1), ('update_themes', -1)]:
        cases.append({'clock': True, 'rows': [anchor,
            {'name': '_site_transient_' + name, 'value': 'cached', 'autoload': 'on'},
            {'name': '_site_transient_timeout_' + name, 'time_offset': offset, 'autoload': 'off'}],
            'snapshot': True, 'ops': [{'op': 'site_transient_get', 'name': name},
                                    {'op': 'flush'}, {'op': 'site_transient_get', 'name': name},
                                    {'op': 'site_transient_delete', 'name': name}]})
    for installing, external in [(True, False), (False, True), (True, True)]:
        cases.append({'clock': True, 'rows': [], 'snapshot': True, 'installing': installing, 'external_cache': external,
                      'ops': [{'op': 'site_transient_set', 'name': 'subject', 'value': ['cached'], 'expiration': -1},
                              {'op': 'site_transient_get', 'name': 'subject'},
                              {'op': 'site_transient_delete', 'name': 'subject'}]})
    for hook in ['pre_site_transient_subject', 'site_transient_subject',
                 'pre_set_site_transient_subject', 'expiration_of_site_transient_subject']:
        for value in [False, 1]:
            cases.append({'clock': True, 'rows': [anchor], 'snapshot': True, 'hooks': [{'hook': hook, 'return': value}],
                          'ops': [{'op': 'site_transient_set', 'name': 'subject', 'value': 'original', 'expiration': -1},
                                  {'op': 'site_transient_get', 'name': 'subject'},
                                  {'op': 'site_transient_set', 'name': 'subject', 'value': ['updated'], 'expiration': 10},
                                  {'op': 'site_transient_get', 'name': 'subject'},
                                  {'op': 'site_transient_delete', 'name': 'subject'}]})
    cases.append({'clock': True, 'rows': [anchor,
                  {'name': '_site_transient_timeout_subject', 'time_offset': -1, 'autoload': 'off'}],
                  'snapshot': True, 'ops': [{'op': 'site_transient_delete', 'name': 'subject'},
                                          {'op': 'site_transient_get', 'name': 'subject'}]})
    for installing in [False, True]:
        cases.append({'clock': True, 'rows': [anchor, {'name': 'subject', 'value': 'found', 'autoload': 'off'}],
                      'installing': installing, 'ops': [{'op': 'site_prime', 'names': []},
                          {'op': 'site_prime', 'names': ['subject', 'missing', 'subject']},
                          {'op': 'get_many', 'names': ['subject', 'missing']}]})
    assert len(cases) - start == 36
    return cases
