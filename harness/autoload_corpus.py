"""Write-time autoload policy programs; byte strings are supplied explicitly."""
import random


def programs():
    cases = []
    for mode in [True, False, 'yes', 'no', 'on', 'off', 'auto', 'auto-on', 'auto-off',
                 'YES', '', '0', 0, 1, None, [], {}, 1.5]:
        for stored in ['', '0', 'x', 'é', 'x' * 150000, 'x' * 150001]:
            cases.append({'autoload': mode, 'stored': stored, 'value': ['data'], 'hooks': []})
    for maxsize in [-1, 0, 1, 2, '1suffix', '2.9', None, False, True, [], [1]]:
        for stored in ['', '0', 'é', 'xx']:
            cases.append({'autoload': None, 'stored': stored, 'value': False,
                          'hooks': [{'hook': 'wp_max_autoloaded_option_size', 'return': maxsize}]})
    for result in [True, False, None, 0, 1, '', 'false', [], ['x']]:
        for priority in [1, 10]:
            cases.append({'autoload': None, 'stored': 'x' * 150001, 'value': 'value',
                          'hooks': [{'hook': 'wp_default_autoload_value', 'return': result, 'priority': priority}]})
    rng = random.Random(20261117)
    while len(cases) < 192:
        cases.append({'autoload': rng.choice([None, 'on', 'off', 'auto']), 'stored': rng.choice(['', '0', 'é', 'x'*15]),
                      'value': rng.choice([False, None, 'x', [1]]),
                      'hooks': [{'hook': 'wp_max_autoloaded_option_size', 'return': rng.randrange(-2, 20)},
                                {'hook': 'wp_default_autoload_value', 'return': rng.choice([True, False, None]), 'priority':10}]})
    assert len(cases) == 192
    return cases
