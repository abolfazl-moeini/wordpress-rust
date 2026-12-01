"""Random cron.php programs for the theme-api:cron suite. Timestamps are far
in the past or far in the future, so time() never decides a result."""
import random

PAST = [1000000000, 1000000300, 1000003600, 999999999]
FUTURE = [3000000000, 3000000300, 3000000900, 3000086400]
HOOKS = ['my_hook', 'other_hook', '5', 'h-x']
ARGS = [[], [1], ['a', 2], {'k': 'v'}, [None], [True, 1.5]]
RECURRENCES = ['hourly', 'twicedaily', 'daily', 'weekly', 'monthly', '', 'custom']


def _event_args(rng):
    return rng.choice(ARGS)


def _cron_option(rng):
    if rng.random() < 0.2:
        return rng.choice([False, 'garbage', [], None])
    cron = {}
    for _ in range(rng.randrange(0, 5)):
        ts = str(rng.choice(PAST + FUTURE))
        hook = rng.choice(HOOKS)
        args = _event_args(rng)
        entry = {'schedule': rng.choice([False, 'hourly', 'daily']), 'args': args}
        if entry['schedule']:
            entry['interval'] = {'hourly': 3600, 'daily': 86400}[entry['schedule']]
        legacy = rng.random() < 0.25
        if legacy:
            cron.setdefault(ts, {})[hook] = entry
        else:
            # The key PHP computes is md5(serialize(args)); a placeholder key
            # here only exercises lookups that miss, so use the real key via 'event' ops instead.
            cron.setdefault(ts, {}).setdefault(hook, {})['k' + str(rng.randrange(3))] = entry
    if rng.random() < 0.8:
        cron['version'] = 2
    return cron


def program(rng):
    steps = [['set_cron', _cron_option(rng)]]
    for _ in range(rng.randrange(3, 16)):
        hook = rng.choice(HOOKS)
        args = _event_args(rng)
        ts = rng.choice(PAST + FUTURE + [0, -5, '3000000000', 'abc', '1e9', ' 3000000000', 1.5e9])
        wp_error = rng.random() < 0.4
        op = rng.random()
        if op < 0.25:
            steps.append(['single', ts, hook, args, wp_error])
        elif op < 0.42:
            steps.append(['event', ts, rng.choice(RECURRENCES), hook, args, wp_error])
        elif op < 0.46:
            steps.append(['reschedule', rng.choice([0, -1, 'x']), rng.choice(RECURRENCES), 'nohook', args, wp_error])
        elif op < 0.58:
            steps.append(['unschedule', ts, hook, args, wp_error])
        elif op < 0.64:
            steps.append(['clear', hook, args, wp_error])
        elif op < 0.68:
            steps.append(['unschedule_hook', hook, wp_error])
        elif op < 0.76:
            steps.append(['get_event', hook, args, rng.choice([None, None, ts, '0', 'abc'])])
        elif op < 0.82:
            steps.append(['next', hook, args])
        elif op < 0.86:
            steps.append(['get_schedule', hook, args])
        elif op < 0.9:
            steps.append(['ready'])
        elif op < 0.93:
            steps.append(['schedules'])
        elif op < 0.97:
            name = rng.choice(['pre_schedule_event', 'pre_unschedule_event', 'pre_clear_scheduled_hook', 'pre_unschedule_hook',
                               'pre_get_scheduled_event', 'pre_get_ready_cron_jobs', 'pre_reschedule_event', 'schedule_event',
                               'cron_schedules'])
            if name == 'schedule_event':
                value = False
            elif name == 'cron_schedules':
                value = rng.choice([{'custom': {'interval': 60, 'display': 'C'}}, {'hourly': {'interval': 5, 'display': 'X'}}, []])
            else:
                value = rng.choice([False, True, 5, 'wp_error', None])
            steps.append(['filter', name, value])
        else:
            steps.append(['get_array'])
    steps.append(['dump'])
    return {'op': 'cron', 'steps': steps}


def hook_programs():
    """Deterministic differential coverage for all 11 hooks in wp-includes/cron.php."""
    return [
        # cron_schedules: add custom schedule, core keys win over override
        {'op': 'cron', 'steps': [
            ['set_cron', {'version': 2}],
            ['filter', 'cron_schedules', {'every_five': {'interval': 300, 'display': 'Every 5 Min'}, 'hourly': {'interval': 1, 'display': 'Override'}}],
            ['schedules'],
            ['event', 3000000000, 'every_five', 'my_hook', [], True],
            ['get_schedule', 'my_hook', []],
            ['dump'],
        ]},
        # pre_schedule_event: short-circuit false/true/wp_error on single and recurring
        {'op': 'cron', 'steps': [
            ['set_cron', {'version': 2}],
            ['filter', 'pre_schedule_event', False],
            ['single', 3000000000, 'my_hook', [], False],
            ['single', 3000000000, 'my_hook', [], True],
            ['event', 3000000000, 'hourly', 'my_hook', [], True],
            ['filter', 'pre_schedule_event', 'wp_error'],
            ['single', 3000000000, 'my_hook', [], False],
            ['single', 3000000000, 'my_hook', [], True],
            ['filter', 'pre_schedule_event', True],
            ['event', 3000000000, 'hourly', 'my_hook', [], True],
            ['dump'],
        ]},
        # schedule_event: disallowing event via filter
        {'op': 'cron', 'steps': [
            ['set_cron', {'version': 2}],
            ['filter', 'schedule_event', False],
            ['single', 3000000000, 'my_hook', [], False],
            ['single', 3000000000, 'my_hook', [], True],
            ['event', 3000000000, 'hourly', 'my_hook', [], False],
            ['event', 3000000000, 'hourly', 'my_hook', [], True],
            ['dump'],
        ]},
        # pre_reschedule_event: short-circuit on valid timestamp (never touches time())
        {'op': 'cron', 'steps': [
            ['set_cron', {'version': 2}],
            ['filter', 'pre_reschedule_event', False],
            ['reschedule', 3000000000, 'hourly', 'my_hook', [], False],
            ['reschedule', 3000000000, 'hourly', 'my_hook', [], True],
            ['filter', 'pre_reschedule_event', 'wp_error'],
            ['reschedule', 3000000000, 'hourly', 'my_hook', [], False],
            ['reschedule', 3000000000, 'hourly', 'my_hook', [], True],
            ['filter', 'pre_reschedule_event', True],
            ['reschedule', 3000000000, 'hourly', 'my_hook', [], True],
            ['dump'],
        ]},
        # pre_unschedule_event, pre_clear_scheduled_hook, pre_unschedule_hook
        {'op': 'cron', 'steps': [
            ['set_cron', {'version': 2}],
            ['event', 3000000000, 'hourly', 'my_hook', [], True],
            ['filter', 'pre_unschedule_event', False],
            ['unschedule', 3000000000, 'my_hook', [], False],
            ['unschedule', 3000000000, 'my_hook', [], True],
            ['filter', 'pre_unschedule_event', 'wp_error'],
            ['unschedule', 3000000000, 'my_hook', [], True],
            ['filter', 'pre_clear_scheduled_hook', False],
            ['clear', 'my_hook', [], False],
            ['clear', 'my_hook', [], True],
            ['filter', 'pre_clear_scheduled_hook', 7],
            ['clear', 'my_hook', [], True],
            ['filter', 'pre_unschedule_hook', False],
            ['unschedule_hook', 'my_hook', False],
            ['unschedule_hook', 'my_hook', True],
            ['filter', 'pre_unschedule_hook', 4],
            ['unschedule_hook', 'my_hook', True],
            ['dump'],
        ]},
        # pre_get_scheduled_event, wp_next_scheduled, get_schedule, pre_get_ready_cron_jobs
        {'op': 'cron', 'steps': [
            ['set_cron', {'version': 2}],
            ['event', 3000000000, 'hourly', 'my_hook', [1], True],
            ['next', 'my_hook', [1]],
            ['filter', 'wp_next_scheduled', 3000099999],
            ['next', 'my_hook', [1]],
            ['filter', 'wp_next_scheduled', False],
            ['next', 'my_hook', [1]],
            ['filter', 'wp_next_scheduled', None],
            ['filter', 'get_schedule', 'custom_override'],
            ['get_schedule', 'my_hook', [1]],
            ['get_schedule', 'missing_hook', []],
            ['filter', 'get_schedule', None],
            ['filter', 'pre_get_scheduled_event', False],
            ['get_event', 'my_hook', [1], None],
            ['next', 'my_hook', [1]],
            ['get_schedule', 'my_hook', [1]],
            ['filter', 'pre_get_scheduled_event', None],
            ['filter', 'pre_get_ready_cron_jobs', {'1000': {'h': {}}}],
            ['ready'],
            ['dump'],
        ]},
    ]


def programs(count=1000):
    rng = random.Random(20261212)
    return [program(rng) for _ in range(count)] + hook_programs()
