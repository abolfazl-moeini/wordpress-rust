"""Deterministic operations, interpreted independently by pinned PHP and Rust."""
import copy
import random


def programs():
    cases = []
    rng = random.Random(20261115)
    def add(callback, priority=10, accepted=1, hook='subject'):
        return {'op': 'add', 'callback': callback, 'priority': priority, 'accepted_args': accepted, 'hook': hook}
    dispatch = [{'op': 'filter', 'value': 'start', 'args': ['extra', 3]},
                {'op': 'action', 'args': ['action', 'extra']}, {'op': 'filter', 'value': 'again'}]
    definitions = [{'id': letter, 'append': ':' + letter} for letter in 'abcd']
    for _ in range(128):
        ops = [add(letter, rng.choice([-10, 0, 5, 10, 20]), rng.choice([-2, -1, 0, 1, 2, 3, 10])) for letter in 'abc']
        ops += [{'op': 'has'}, {'op': 'has', 'callback': 'a'}, {'op': 'has', 'callback': 'a', 'priority': 0}]
        ops += copy.deepcopy(dispatch)
        ops += [{'op': 'remove', 'callback': 'a', 'priority': 10}, {'op': 'remove_all', 'priority': 0}, {'op': 'has'}]
        cases.append({'callbacks': copy.deepcopy(definitions), 'ops': ops})
    mutations = [
        [add('d', 5)], [add('d', 10)], [add('d', 15)], [add('d', 30)],
        [{'op': 'remove', 'callback': 'b', 'priority': 10}],
        [{'op': 'remove', 'callback': 'c', 'priority': 20}],
        [{'op': 'remove', 'callback': 'a', 'priority': 10}, add('a', 10)],
        [{'op': 'remove_all', 'priority': 10}], [{'op': 'remove_all'}],
        [{'op': 'remove_all'}, add('d', 20)],
        [{'op': 'remove_all', 'priority': 10}, add('d', 10)],
        [{'op': 'remove_all', 'priority': 20}, add('d', 20)],
        [add('b', 10, 0)], [add('b', 20, 2)],
        [{'op': 'filter', 'value': 'nested'}], [{'op': 'action', 'args': ['nested']}],
        [{'op': 'filter', 'hook': 'inner', 'value': 'nested'}],
        [{'op': 'action', 'hook': 'inner', 'args': ['nested']}],
    ]
    for mutation in mutations:
        for first_kind in ['filter', 'action']:
            for companion in [False, True]:
                callbacks = copy.deepcopy(definitions)
                callbacks[0].update({'ops': mutation, 'once': True})
                ops = [add('a'), add('c', 20), add('d', 10, 2, 'inner')]
                if companion:
                    ops.insert(1, add('b'))
                first = {'op': first_kind, 'value': 'start', 'args': ['action', 'extra']}
                ops += [first, {'op': 'has'}, {'op': 'has', 'callback': 'd'},
                        {'op': 'filter', 'value': 'again'}, {'op': 'current'}]
                cases.append({'callbacks': callbacks, 'ops': ops})
    for accepted in [0, 1, 2, 10, -1]:
        cases.append({'callbacks': copy.deepcopy(definitions), 'ops': [add('a', 10, accepted, 'all'),
            add('b'), {'op': 'filter', 'value': 'start', 'args': ['extra']},
            {'op': 'action'}, {'op': 'filter', 'hook': 'missing', 'value': 'missing'},
            {'op': 'action', 'hook': 'missing'}, {'op': 'current'}]})
    for mutation in [[{'op': 'remove_all', 'hook': 'all'}],
                     [add('b', 10, 1, 'subject')], [add('b', 20, 1, 'all')],
                     [{'op': 'remove_all', 'hook': 'all'}, add('c', 10, 1, 'all')]]:
        callbacks = copy.deepcopy(definitions)
        callbacks[0].update({'ops': mutation, 'once': True})
        cases.append({'callbacks': callbacks, 'ops': [add('a', 10, 1, 'all'), add('d'),
            {'op': 'filter', 'value': 'start'}, {'op': 'action'}, {'op': 'current'}]})
    # No callbacks still increments did_*; zero action args differ from an empty
    # ref-array call, which is deliberately left to the later references slice.
    cases.append({'callbacks': definitions, 'ops': [{'op': 'filter', 'value': 'x'}, {'op': 'action'},
        {'op': 'did_filter'}, {'op': 'did_action'}, {'op': 'current'}, {'op': 'doing'}, {'op': 'has'}]})
    # Duplicate IDs retain insertion position but replace accepted_args.
    cases.append({'callbacks': definitions, 'ops': [add('a', 0), add('b', 0), add('a', 0, 0),
        {'op': 'has', 'callback': 'a'}, {'op': 'has', 'callback': 'a', 'priority': 0},
        {'op': 'filter', 'value': 'x'}]})
    # Directly targeting all first executes its observer phase, then its filter.
    cases.append({'callbacks': definitions, 'ops': [add('a', 10, 0, 'all'),
        {'op': 'filter', 'hook': 'all', 'value': 'x'}, {'op': 'action', 'hook': 'all'}]})
    return cases
