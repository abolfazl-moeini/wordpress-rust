"""Option read/cache programs executed by the actual pinned WordPress oracle."""
import random


def programs():
    cases = []
    values = ['', '0', 'false', False, None, 0, 1, 1.5, [], [1, False],
              {'nested': [1, 'x']}, 'with\\slash', 'é']
    for autoload in ['yes', 'no', 'on', 'off', 'auto-on', 'auto-off', 'auto', 'unknown']:
        for value in values:
            cases.append({'rows': [{'name': 'subject', 'value': value, 'autoload': autoload},
                                   {'name': 'anchor', 'value': 'autoloaded', 'autoload': 'yes'}],
                          'ops': [{'op': 'get', 'name': 'subject'}, {'op': 'get', 'name': 'subject'},
                                  {'op': 'get', 'name': 'absent'}, {'op': 'get', 'name': 'absent', 'default': False},
                                  {'op': 'get', 'name': 'absent', 'default': ['fallback']},
                                  {'op': 'load'}, {'op': 'load', 'force': True}]})
    for autoload in ['yes', 'off', 'unknown', '']:
        cases.append({'rows': [{'name': 'subject', 'value': 'only', 'autoload': autoload}],
                      'ops': [{'op': 'load'}, {'op': 'get', 'name': 'subject'}]})
    for name in ['', ' ', '0', '\t subject \0', '\fsubject\f', 'é']:
        cases.append({'rows': [{'name': 'subject', 'value': 'found', 'autoload': 'on'}],
                      'ops': [{'op': 'get', 'name': name, 'default': 'fallback'}]})
    for value in ['', 'https://example.test/path///\\', 'https://example.test', '0']:
        cases.append({'rows': [{'name': 'home', 'value': value, 'autoload': 'on'},
                               {'name': 'siteurl', 'value': 'https://fallback.test///', 'autoload': 'on'},
                               {'name': 'tag_base', 'value': 'tags/\\/', 'autoload': 'on'}],
                      'ops': [{'op': 'get', 'name': 'home'}, {'op': 'get', 'name': 'tag_base'}]})
    for hook in ['pre_option_subject', 'pre_option', 'default_option_subject', 'option_subject']:
        for value in [False, None, '', 0, [], 'filtered', {'x': 1}]:
            cases.append({'rows': [], 'hooks': [{'hook': hook, 'return': value}],
                          'ops': [{'op': 'get', 'name': 'subject'},
                                  {'op': 'get', 'name': 'subject', 'default': False}]})
    cases += [
        {'rows': [], 'hooks': [{'hook': 'pre_wp_load_alloptions', 'return': {'subject': 'pre'}}],
         'ops': [{'op': 'load'}, {'op': 'get', 'name': 'subject'}]},
        {'rows': [], 'hooks': [{'hook': 'pre_cache_alloptions', 'return': {'subject': 'cached'}}],
         'ops': [{'op': 'get', 'name': 'subject'}, {'op': 'get', 'name': 'subject'}]},
        {'rows': [], 'hooks': [{'hook': 'alloptions', 'return': {'subject': 'final'}}],
         'ops': [{'op': 'get', 'name': 'subject'}, {'op': 'get', 'name': 'subject'}]},
    ]
    for filtered in [[], ['yes'], ['auto', 'off', 'on', 'on'],
                     {'kept': 'yes', 'removed': 'no', 'third': 'auto-on'}]:
        cases.append({'rows': [{'name': f'v{i}', 'value': str(i), 'autoload': autoload}
                               for i, autoload in enumerate(['yes', 'on', 'auto-on', 'auto', 'off', ''])],
                      'hooks': [{'hook': 'wp_autoload_values_to_autoload', 'return': filtered}],
                      'ops': [{'op': 'autoload_values'}, {'op': 'load'}]})
    cases += [
        {'rows': [], 'ops': [{'op': 'get', 'name': 'subject'},
          {'op': 'row', 'name': 'subject', 'value': 'new', 'autoload': 'off'},
          {'op': 'get', 'name': 'subject'}, {'op': 'flush'}, {'op': 'get', 'name': 'subject'}]},
        {'rows': [{'name': 'subject', 'value': 'old', 'autoload': 'on'}],
         'ops': [{'op': 'get', 'name': 'subject'}, {'op': 'row', 'name': 'subject', 'value': 'new', 'autoload': 'off'},
                 {'op': 'get', 'name': 'subject'}, {'op': 'flush'}, {'op': 'get', 'name': 'subject'}]},
        {'rows': [], 'hooks': [{'hook': 'pre_option_subject', 'read': 'inner'}],
         'ops': [{'op': 'get', 'name': 'subject'}]},
    ]
    rng = random.Random(20261116)
    while len(cases) < 192:
        rows = [{'name': name, 'value': rng.choice(values), 'autoload': rng.choice(['yes', 'off', 'auto'])}
                for name in ['subject', 'other', 'anchor']]
        ops = [{'op': 'get', 'name': rng.choice(['subject', 'other', 'absent'])} for _ in range(6)]
        cases.append({'rows': rows, 'installing': bool(rng.randrange(2)), 'ops': ops})
    assert len(cases) == 192
    for index in range(64):
        rows = [{'name': name, 'value': rng.choice(values),
                 'autoload': rng.choice(['yes', 'off', 'auto-off', 'auto'])}
                for name in ['subject', 'other', 'anchor']]
        names = rng.choice([[], ['subject'], ['subject', 'subject', 'absent'],
                            ['absent', 'absent'], ['other', 'subject', 'anchor', 'absent']])
        cases.append({'rows': rows, 'installing': bool(index % 3 == 0),
                      'ops': [{'op': 'prime', 'names': names},
                              {'op': 'get_many', 'names': names},
                              {'op': 'get_many', 'names': names},
                              {'op': 'row', 'name': 'absent', 'value': 'now-present', 'autoload': 'off'},
                              {'op': 'get_many', 'names': ['absent', 'subject']},
                              {'op': 'flush'},
                              {'op': 'get_many', 'names': ['absent', 'subject']}]})
    assert len(cases) == 256
    for index in range(64):
        mode = ['yes', 'on', 'auto-on', 'auto', 'no', 'off', 'auto-off', ''][index % 8]
        rows = [{'name': 'subject', 'value': values[index % len(values)], 'autoload': mode},
                {'name': 'anchor', 'value': 'unchanged', 'autoload': 'yes'}]
        name = ['subject', ' subject ', 'absent', '0'][(index // 8) % 4]
        hooks = [{'hook': 'delete_option', 'read': 'subject'},
                 {'hook': 'deleted_option', 'read': 'subject'}] if index % 3 == 0 else []
        if index % 7 == 0:
            hooks.append({'hook': 'delete_option', 'remove_row': 'subject'})
        cases.append({'rows': rows, 'installing': bool(index % 5 == 0), 'snapshot': True, 'hooks': hooks,
                      'ops': [{'op': 'get', 'name': 'subject'},
                              {'op': 'delete', 'name': name}, {'op': 'get', 'name': 'subject'},
                              {'op': 'get_many', 'names': ['subject', 'anchor']},
                              {'op': 'delete', 'name': name}, {'op': 'flush'},
                              {'op': 'get', 'name': 'subject'},
                              {'op': 'row', 'name': 'subject', 'value': 'recreated', 'autoload': mode},
                              {'op': 'get', 'name': 'subject'}, {'op': 'flush'},
                              {'op': 'get', 'name': 'subject'}, {'op': 'delete', 'name': 'subject'}]})
    assert len(cases) == 320
    modes = [True, False, None, 'yes', 'no', 'on', 'off', 'auto']
    for index in range(64):
        value = (values + ['[1]', '{"x":1}', 'a:0:{}'])[index % (len(values) + 3)]
        hooks = []
        rows = [{'name': 'anchor', 'value': 'unchanged', 'autoload': 'yes'}]
        if index % 7 == 0:
            rows.append({'name': 'subject', 'value': 'old', 'autoload': 'off'})
            hooks.append({'hook': 'option_subject', 'return': False})
        if index % 5 == 0:
            hooks.append({'hook': 'sanitize_option_subject', 'return': ['sanitized', value]})
        if index % 3 == 0:
            hooks.append({'hook': 'added_option', 'read': 'subject'})
        cases.append({'rows': rows, 'installing': bool(index % 6 == 0), 'snapshot': True, 'hooks': hooks,
                      'ops': [{'op': 'get', 'name': 'subject'},
                              {'op': 'add', 'name': ' subject ', 'value': value, 'autoload': modes[index % 8]},
                              {'op': 'get', 'name': 'subject'},
                              {'op': 'add', 'name': 'subject', 'value': 'duplicate', 'autoload': False},
                              {'op': 'get_many', 'names': ['subject', 'anchor']},
                              {'op': 'flush'}, {'op': 'get', 'name': 'subject'},
                              {'op': 'load'}, {'op': 'delete', 'name': 'subject'},
                              {'op': 'add', 'name': 'subject', 'value': value, 'autoload': modes[index % 8]},
                              {'op': 'get', 'name': 'subject'}]})
    assert len(cases) == 384
    core_names = ['posts_per_page', 'posts_per_rss', 'comments_per_page', 'blog_charset',
                  'blog_public', 'gmt_offset', 'default_ping_status', 'default_comment_status']
    inputs = [-9223372036854775808, None, False, -0.0, '', '0', '1e309', 'utf-8 é']
    for index in range(64):
        name = core_names[index % 8]
        value = inputs[index // 8]
        cases.append({'rows': [], 'snapshot': True,
                      'hooks': [{'hook': 'wp_max_autoloaded_option_size', 'return': index % 3}],
                      'ops': [{'op': 'add', 'name': name, 'value': value, 'autoload': None},
                              {'op': 'get', 'name': name}, {'op': 'flush'},
                              {'op': 'get', 'name': name},
                              {'op': 'add', 'name': name, 'value': value, 'autoload': True}]})
    for value in [None, False, True, 0, -0.0, 1, 1.5, '']:
        cases.append({'rows': [], 'snapshot': True,
                      'hooks': [{'hook': 'wp_max_autoloaded_option_size', 'return': 0}],
                      'ops': [{'op': 'add', 'name': 'subject', 'value': value, 'autoload': None},
                              {'op': 'get', 'name': 'subject'}, {'op': 'flush'},
                              {'op': 'get', 'name': 'subject'}]})
    assert len(cases) == 456
    old_modes = ['yes', 'no', 'on', 'off', 'auto', 'auto-on', 'auto-off', '']
    requested_modes = [None, True, False, 'yes', 'no', 'auto', 'on', 'off']
    update_values = values + ['[1]', '{"x":1}', 'a:0:{}', -0.0]
    for index in range(256):
        old = update_values[(index // 8) % len(update_values)]
        new = update_values[(index * 7 + 3) % len(update_values)]
        rows = [{'name': 'anchor', 'value': 'unchanged', 'autoload': 'yes'}]
        if (index // 8) % 4:
            rows.append({'name': 'subject', 'value': old, 'autoload': old_modes[index % 8]})
        hooks = []
        if index % 5 == 0:
            hooks.append({'hook': 'pre_update_option_subject', 'return': ['filtered', new]})
        if index % 7 == 0:
            hooks.append({'hook': 'pre_update_option', 'return': False})
        if index % 9 == 0:
            hooks += [{'hook': 'update_option', 'read': 'subject'},
                      {'hook': 'updated_option', 'read': 'subject'}]
        if index % 11 == 0:
            hooks.append({'hook': 'update_option', 'remove_row': 'subject'})
        if index % 3 == 0:
            hooks.append({'hook': 'wp_max_autoloaded_option_size', 'return': index % 8})
        cases.append({'rows': rows, 'installing': bool(index % 6 == 0), 'snapshot': True, 'hooks': hooks,
                      'ops': [{'op': 'get', 'name': 'subject'},
                              {'op': 'update', 'name': ' subject ', 'value': old, 'autoload': None},
                              {'op': 'get', 'name': 'subject'},
                              {'op': 'update', 'name': 'subject', 'value': new, 'autoload': requested_modes[(index // 8) % 8]},
                              {'op': 'get', 'name': 'subject'},
                              {'op': 'get_many', 'names': ['subject', 'anchor']},
                              {'op': 'update', 'name': 'subject', 'value': new, 'autoload': not bool(index % 2)},
                              {'op': 'flush'}, {'op': 'get', 'name': 'subject'}, {'op': 'load'}]})
    assert len(cases) == 712
    setters = [False, True, None, 'on', 'off', 'yes', 'no', 0, 1, '', [], {}, 'OFF', 'auto', 'auto-off', '0']
    for index in range(128):
        mode = setters[index // 8]
        cases.append({'rows': [{'name': 'subject', 'value': values[index % len(values)], 'autoload': old_modes[index % 8]},
                               {'name': 'anchor', 'value': 'unchanged', 'autoload': 'yes'}],
                      'snapshot': True, 'installing': bool(index % 5 == 0),
                      'ops': [{'op': 'get_many', 'names': ['subject', 'anchor', 'missing']},
                              {'op': 'autoload_set', 'values': {'subject': mode, 'anchor': bool(index % 2), 'missing': False, ' subject ': True}},
                              {'op': 'get_many', 'names': ['subject', 'anchor', 'missing']},
                              {'op': 'autoload_one', 'name': 'subject', 'value': mode},
                              {'op': 'autoload_many', 'names': ['subject', 'anchor', 'subject', 'missing'], 'value': not bool(index % 2)},
                              {'op': 'get_many', 'names': ['subject', 'anchor', 'missing']},
                              {'op': 'load'}, {'op': 'flush'},
                              {'op': 'get_many', 'names': ['subject', 'anchor', 'missing']}]})
    assert len(cases) == 840
    for mode in ['on', 'off', 'yes', 'no']:
        for values_map in [{'SUBJECT': False}, {'subject': True, 'SUBJECT': False}]:
            cases.append({'rows': [{'name': 'subject', 'value': 'existing', 'autoload': mode}], 'snapshot': True,
                          'ops': [{'op': 'get', 'name': 'subject'}, {'op': 'autoload_set', 'values': values_map},
                                  {'op': 'get', 'name': 'subject'}, {'op': 'load'}]})
    assert len(cases) == 848
    # Single-site site-option wrappers still dispatch the network-named hooks.
    for index in range(96):
        value = values[index % len(values)]
        name = ['subject', ' subject ', '0', 'é'][index % 4]
        hooks = []
        if index % 5 == 0:
            hooks.append({'hook': 'pre_add_site_option_' + name, 'return': ['filtered', value]})
        if index % 7 == 0:
            hooks.append({'hook': 'pre_update_site_option_' + name, 'return': value})
        if index % 3 == 0:
            hooks.append({'hook': 'update_site_option', 'read_site': name})
        cases.append({'rows': [{'name': 'anchor', 'value': 'stable', 'autoload': 'yes'}] +
                              ([{'name': 'subject', 'value': value, 'autoload': ['on', 'off'][index % 2]}] if index % 2 else []),
                      'snapshot': True, 'installing': bool(index % 6 == 0), 'hooks': hooks,
                      'ops': [{'op': 'site_get', 'name': name},
                              {'op': 'site_get', 'name': name, 'default': ['fallback']},
                              {'op': 'site_add', 'name': name, 'value': value},
                              {'op': 'site_add', 'name': name, 'value': 'duplicate'},
                              {'op': 'site_get', 'name': name},
                              {'op': 'site_update', 'name': name, 'value': ['changed', value]},
                              {'op': 'site_update', 'name': name, 'value': ['changed', value]},
                              {'op': 'get', 'name': name}, {'op': 'flush'},
                              {'op': 'site_get', 'name': name},
                              {'op': 'site_delete', 'name': name},
                              {'op': 'site_delete', 'name': name}, {'op': 'site_get', 'name': name}]})
    for hook in ['pre_site_option_subject', 'pre_site_option', 'default_site_option_subject', 'site_option_subject']:
        for value in [False, None, '', 0, [], 'filtered', {'x': 1}, True]:
            cases.append({'rows': [], 'snapshot': True, 'hooks': [{'hook': hook, 'return': value}],
                          'ops': [{'op': 'site_get', 'name': 'subject'},
                                  {'op': 'site_get', 'name': 'subject', 'default': 'fallback'},
                                  {'op': 'site_add', 'name': 'subject', 'value': 'stored'},
                                  {'op': 'site_get', 'name': 'subject'}, {'op': 'flush'},
                                  {'op': 'site_get', 'name': 'subject'}]})
    assert len(cases) == 976
    for value in [False, None, True, 0, 1, '', '0', 'plain', [], [1], {'nested': [1, False]}, '[1]', 1.5, 'é', 'with\\slash', 'a:0:{}']:
        cases.append({'rows': [], 'snapshot': True,
                      'ops': [{'op': 'site_get', 'name': 'subject', 'default': None},
                              {'op': 'site_update', 'name': 'subject', 'value': value},
                              {'op': 'site_get', 'name': 'subject'}, {'op': 'flush'},
                              {'op': 'site_get', 'name': 'subject'},
                              {'op': 'site_update', 'name': 'subject', 'value': value},
                              {'op': 'site_get', 'name': 'subject'}]})
    assert len(cases) == 992
    return cases
