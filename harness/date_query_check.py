"""WP_Date_Query parity probes against the pinned PHP class.

Run after preparing the smoke fixture (any `./harness/run quick` does):
  ./harness/.local/venv/bin/python harness/date_query_check.py [--count N] [--seed S]

Rows with generated dates are loaded into connection-local temporary tables
that shadow posts, comments and users on both sides; nothing persistent is
written. Cases are generated from a fixed seed (not chosen by what the port
handles): date_query arrays with every time key, compare operator, relation,
nesting shape, column form, before/after string and array form, inclusive
flag, valid and invalid values, under several time zone and start_of_week
settings. Each case compares exactly: the WP_Date_Query SQL, the IDs it
selects, the _doing_it_wrong notices and, for post cases, the WP_Query
request and post IDs.

A case the port refuses (QueryError::Unsupported) is reported as refused,
not as passing. Refusals are acceptable only where PHP itself fails (a
TypeError) or for documented unported date_create() forms; any other
difference fails the run.
"""
import argparse
import collections
import difflib
import json
from pathlib import Path
import random
import subprocess
import tempfile
import runner

REFUSED = 'Query behavior is not implemented: '
# Refusals the port documents (date_query.rs); anything else refused is a gap.
DOCUMENTED = ('date_create formats other than ISO 8601', 'local date-times in a daylight-saving gap')


def dataset(rng):
    """Temporary posts/comments/users rows with spread and edge-case dates."""
    edges = ['1999-12-31 23:59:59', '2000-01-01 00:00:00', '2000-02-29 12:00:00', '2004-12-28 08:00:00',
             '2015-12-31 23:59:59', '2016-01-01 00:00:00', '2016-01-03 10:10:10', '2020-02-29 00:00:00',
             '2020-03-01 00:00:00', '2020-12-31 23:59:59', '2021-01-01 00:00:01', '2021-01-04 05:06:07',
             '2024-02-29 12:34:56', '2024-03-10 02:30:00', '2024-11-03 01:30:00', '2026-06-15 12:00:00',
             '2030-07-04 18:45:30']

    def stamp():
        return '%04d-%02d-%02d %02d:%02d:%02d' % (rng.randint(1998, 2031), rng.randint(1, 12), rng.randint(1, 28),
                                                rng.randint(0, 23), rng.randint(0, 59), rng.randint(0, 59))

    def dates(n):
        seen, out = set(), []
        for d in edges + [stamp() for _ in range(n * 2)]:
            if d not in seen:
                seen.add(d)
                out.append(d)
        return out[:n]

    def esc(s):
        return "'" + s.replace('\\', '\\\\').replace("'", "\\'") + "'"

    setup = []
    for table in ('posts', 'comments', 'users'):
        # MySQL refuses `CREATE TEMPORARY TABLE t LIKE t`; rename a copy instead.
        setup.append(f'CREATE TEMPORARY TABLE {{prefix}}date_probe_{table} LIKE {{prefix}}{table}')
        setup.append(f'ALTER TABLE {{prefix}}date_probe_{table} RENAME TO {{prefix}}{table}')
    rows = []
    for i, d in enumerate(dates(160), 1):
        gmt, mod, modgmt = stamp(), stamp(), stamp()
        rows.append(f"({i},1,{esc(d)},{esc(gmt)},'',{esc('Date probe ' + str(i))},'','publish','date-probe-{i}',"
                    f"'','',{esc(mod)},{esc(modgmt)},'','post','')")
    setup.append('INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,'
                 'post_excerpt,post_status,post_name,to_ping,pinged,post_modified,post_modified_gmt,'
                 'post_content_filtered,post_type,guid) VALUES ' + ','.join(rows))
    rows = [f"({i},1,'probe',{esc(d)},{esc(stamp())},'probe','1')" for i, d in enumerate(dates(90), 1)]
    setup.append('INSERT INTO {prefix}comments (comment_ID,comment_post_ID,comment_author,comment_date,'
                 'comment_date_gmt,comment_content,comment_approved) VALUES ' + ','.join(rows))
    rows = [f"({i},'probe{i}','','probe{i}','','',{esc(d)},'','probe{i}')" for i, d in enumerate(dates(70), 1)]
    setup.append('INSERT INTO {prefix}users (ID,user_login,user_pass,user_nicename,user_email,user_url,'
                 'user_registered,user_activation_key,display_name) VALUES ' + ','.join(rows))
    return setup


UNIT_RANGES = {'year': (1998, 2031), 'month': (1, 12), 'monthnum': (1, 12), 'week': (1, 53), 'w': (1, 53),
               'dayofyear': (1, 366), 'day': (1, 31), 'dayofweek': (1, 7), 'dayofweek_iso': (1, 7),
               'hour': (0, 23), 'minute': (0, 59), 'second': (0, 59)}
COMPARES = ['=', '!=', '>', '>=', '<', '<=', 'IN', 'NOT IN', 'BETWEEN', 'NOT BETWEEN']
TIMEZONES = [{}, {'timezone_string': 'America/New_York'}, {'timezone_string': '', 'gmt_offset': '-3.5'},
             {'timezone_string': 'UTC'}, {'timezone_string': 'Asia/Kolkata'},
             {'timezone_string': '', 'gmt_offset': '5.75'}]


class Generator:
    def __init__(self, rng):
        self.rng = rng

    def pick(self, items):
        return items[self.rng.randrange(len(items))]

    def scalar(self, unit):
        r, (lo, hi) = self.rng.random(), UNIT_RANGES[unit]
        if r < .55:
            return self.rng.randint(lo, hi)
        if r < .65:
            return str(self.rng.randint(lo, hi))
        if r < .72:
            return self.rng.choice([lo - 1, hi + 1, hi + 40, -3, 0])
        if r < .76:
            return self.pick([' %d' % lo, '%d ' % hi, '%d.0' % lo, '1e1', '%d.5' % lo])
        if r < .80:
            return self.pick(['abc', '', '7days', None, True, False])
        if r < .84:
            return lo + .5
        return [self.rng.randint(lo, hi) for _ in range(self.rng.randint(0, 3))]

    def year(self):
        r = self.rng.random()
        if r < .7:
            return self.rng.randint(1998, 2031)
        if r < .8:
            return str(self.rng.randint(1998, 2031))
        return self.pick([0, 69, 70, 100, 1900, 2100, -5, '2020.0', ' 2021', True, None, [2020, 2021], [], 'abc',
                          '2020abc', 2020.7])

    def datetime_string(self):
        rng = self.rng
        y, mo, d = rng.randint(1998, 2031), rng.randint(0, 13), rng.randint(0, 32)
        h, mi, s = rng.randint(0, 25), rng.randint(0, 60), rng.randint(0, 61)
        if rng.random() < .6:
            mo, d, h, mi, s = rng.randint(1, 12), rng.randint(1, 28), rng.randint(0, 23), rng.randint(0, 59), rng.randint(0, 59)
        tz = self.pick(['', '', '', 'Z', 'z', '+05', '-03', '+05:30', '-09:45', '+14:00', '-12:00', '+00:00',
                        '+25:00', '+12:60', '+99'])
        frac = self.pick(['', '', '.5', '.123456'])
        sep = self.pick(['T', 'T', ' ', 't'])
        return self.pick([
            '%04d' % y, '%04d-%02d' % (y, mo), '%04d-%02d-%02d' % (y, mo, d),
            '%04d-%02d-%02d %02d:%02d' % (y, mo, d, h, mi),
            '%04d-%02d-%02d%s%02d:%02d:%02d%s%s' % (y, mo, d, sep, h, mi, s, frac, tz),
            '%04d-%02d-%02d%s%02d:%02d:%02d%s%s' % (y, mo, d, sep, h, mi, s, frac, tz),
            '%04d-%02d-%02d%s%02d:%02d:%02d%s%s' % (y, mo, d, sep, h, mi, s, frac, tz),
            '@%d' % rng.randint(-10**9, 2 * 10**9), '%04d\n' % y, '%04d-%02d-%02d\n' % (y, mo, d),
            '%04d-%d-%d' % (y, mo, d), '%04d-%d-%02d%s%02d:%02d%s' % (y, mo, d, sep, h, mi, tz),
            '%04d-%02d-%02d%s%02d:%02d%s' % (y, mo, d, sep, h, mi, tz),
            str(y), 'yesterday', '-1 week', 'now', 'garbage', '2020-01-15T1:30', '2020-1-5 10:30Z',
        ])

    def datetime_array(self):
        out = {}
        for unit in ('year', 'month', 'day', 'hour', 'minute', 'second'):
            if self.rng.random() < .55:
                rng_unit = 'month' if unit == 'month' else unit
                out[unit] = self.year() if unit == 'year' and self.rng.random() < .3 else self.scalar(rng_unit) if unit != 'year' else self.rng.randint(1998, 2031)
        if self.rng.random() < .1:
            out['bogus'] = 'x'
        return out

    def bound(self):
        r = self.rng.random()
        if r < .55:
            return self.datetime_string()
        if r < .9:
            return self.datetime_array()
        return self.pick([0, '', None, 2020, [], '0', 2020.0])

    def clause(self, depth=0):
        rng, clause = self.rng, {}
        keys = list(UNIT_RANGES)
        for unit in rng.sample(keys, rng.choice([0, 1, 1, 1, 2, 2, 3])):
            clause[unit] = self.year() if unit == 'year' else self.scalar(unit)
        if rng.random() < .35:
            clause['after'] = self.bound()
        if rng.random() < .35:
            clause['before'] = self.bound()
        if rng.random() < .3:
            clause['inclusive'] = self.pick([True, False, '1', '0', 1, ''])
        if rng.random() < .45:
            clause['compare'] = self.pick(COMPARES + ['in', 'between', 'LIKE', '', None, '!='])
        if rng.random() < .25:
            clause['column'] = self.column()
        if rng.random() < .05:
            clause['relation'] = self.pick(['OR', 'and'])
        if not clause:
            clause[self.pick(keys)] = 1
        return clause

    def column(self):
        return self.pick(['post_date', 'post_date_gmt', 'post_modified', 'post_modified_gmt', 'comment_date',
                          'comment_date_gmt', 'user_registered', 'foo', '', None, 'post_date\'', 'post%date',
                          'wp_posts.post_modified', 'wp_posts.post_date_gmt', 'POST_DATE', 0, 'post_date; DROP'])

    def query(self, depth=0):
        rng = self.rng
        shape = rng.random()
        if depth == 0 and shape < .25:
            return self.clause()  # Top-level time keys.
        out = {}
        if rng.random() < .5:
            out['relation'] = self.pick(['AND', 'OR', 'or', 'Or', 'XOR', '', 1])
        if depth == 0 and rng.random() < .15:
            out['column'] = self.column()
        if depth == 0 and rng.random() < .1:
            out['compare'] = self.pick(COMPARES)
        items = []
        for _ in range(rng.choice([1, 1, 2, 2, 3])):
            if depth < 2 and rng.random() < .2:
                items.append(self.query(depth + 1))
            else:
                items.append(self.clause(depth))
        if rng.random() < .08:
            items.append(self.pick(['stray', 5, None]))
        keyed = rng.random() < .15
        for i, item in enumerate(items):
            out[str(i) if not keyed else self.pick([str(i), 'k%d' % i, '%d.5' % i])] = item
        if not keyed and 'relation' not in out and rng.random() < .5:
            return list(out.values())
        return out


def cases(count, seed):
    rng = random.Random(seed)
    gen = Generator(rng)
    out = []
    for i in range(count):
        column = gen.pick(['post_date'] * 6 + ['comment_date'] * 2 + ['user_registered'])
        date_query = gen.query()
        # Array `column`/`compare` values recurse without bound in PHP (it
        # exhausts memory after minutes), so the generator leaves them out;
        # the port refuses them.
        if rng.random() < .03:
            date_query = gen.pick([[], None, 'string', 0, {'relation': 'OR'}, [[]], [None]])
        options = dict(gen.pick(TIMEZONES))
        if rng.random() < .4:
            options['start_of_week'] = str(rng.randint(0, 6))
        out.append({'id': f'date-query:{i:04d}', 'column': column, 'date_query': date_query, 'options': options,
                    'wp_query': column == 'post_date'})
    return out


def run(count, seed):
    rng = random.Random(seed)
    payload = {'setup': dataset(rng), 'cases': cases(count, seed + 1)}
    with tempfile.TemporaryDirectory(prefix='date-query-probes-', dir=runner.LOCAL) as scratch:
        path = Path(scratch) / 'input.json'
        path.write_text(json.dumps(payload))
        expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/date-query-check.php'), str(path)))
        actual = json.loads(subprocess.check_output([str(runner.BINARY), 'date-query-check', '--config',
                                                     str(runner.target_config()), str(path)], text=True))
    return payload['cases'], expected, actual


def classify(case, want, got):
    """'pass', 'refused-both', ('refused', reason) or ('fail', detail)."""
    errors = [v for k, v in got.items() if k in ('error', 'query_error') and str(v).startswith(REFUSED)]
    if errors:
        php_failed = str(want.get('error', '')).startswith('php: ') or str(want.get('query_error', '')).startswith('php: ')
        if php_failed:
            return 'refused-both'
        return ('refused', errors[0][len(REFUSED):])
    if want != got:
        return ('fail', '\n'.join(difflib.unified_diff(
            json.dumps(want, indent=1, ensure_ascii=False).splitlines(),
            json.dumps(got, indent=1, ensure_ascii=False).splitlines(), 'reference', 'wprs', lineterm=''))[:6000])
    return 'pass'


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--count', type=int, default=2000)
    parser.add_argument('--seed', type=int, default=20261118)
    parser.add_argument('--show', type=int, default=3)
    options = parser.parse_args()
    generated, expected, actual = run(options.count, options.seed)
    tally, reasons, failures = collections.Counter(), collections.Counter(), []
    for case, want, got in zip(generated, expected, actual):
        verdict = classify(case, want, got)
        if isinstance(verdict, tuple):
            tally[verdict[0]] += 1
            if verdict[0] == 'refused':
                reasons[verdict[1]] += 1
            else:
                failures.append((case, verdict[1]))
        else:
            tally[verdict] += 1
    for case, detail in failures[:options.show]:
        print(json.dumps(case, ensure_ascii=False))
        print(detail)
    undocumented = {r: n for r, n in reasons.items() if not r.startswith(DOCUMENTED)}
    print(f"Date query probes: {tally['pass']} exact, {tally['refused-both']} refused where PHP raises a TypeError, "
          f"{tally['refused']} refused, {tally['fail']} failed (of {len(generated)}; seed {options.seed})")
    for reason, n in reasons.most_common():
        print(f'  refused {n}: {reason}')
    return 1 if failures or undocumented or len(actual) != len(generated) else 0


if __name__ == '__main__':
    raise SystemExit(main())
