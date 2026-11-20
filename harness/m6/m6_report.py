#!/usr/bin/env python3
"""Summarise an M6 e2e measurement: pass/fail counts per site, and the wprs
failures grouped by root cause.

A wprs failure's cause is the first "not implemented" warning the wprs
server logged while that test ran (from <instance>/m6/wprs.log, matched by
the test's start time and duration); without one, the test's own error
message is classified. Usage: m6_report.py [--json]
"""
import collections
import datetime
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import instance  # noqa: E402

M6 = instance.DIR / 'm6'


def tests(results):
    """(file, title, status, start, duration_ms, error) for every test."""
    out = []

    def walk(suite, titles):
        for spec in suite.get('specs', []):
            for test in spec.get('tests', []):
                runs = test.get('results') or [{}]
                run = runs[-1]
                status = test.get('status')  # expected / unexpected / skipped / flaky
                errors = run.get('errors') or ([run['error']] if run.get('error') else [])
                message = ' '.join((e.get('message') or '') for e in errors)
                out.append({'file': spec.get('file'), 'title': ' › '.join(titles + [spec['title']]),
                            'status': status, 'start': run.get('startTime'), 'duration': run.get('duration', 0),
                            'error': re.sub(r'\x1b\[[0-9;]*m', '', message)})
        for child in suite.get('suites', []):
            walk(child, titles + ([child['title']] if child.get('title') and not child['title'].endswith('.js')
                                  and not child['title'].endswith('.ts') else []))
    for suite in results.get('suites', []):
        walk(suite, [])
    return out


def counts(rows):
    c = collections.Counter(row['status'] for row in rows)
    return {'total': len(rows), 'passed': c['expected'] + c['flaky'], 'failed': c['unexpected'],
            'skipped': c['skipped'], 'flaky': c['flaky']}


def parse_time(value):
    return datetime.datetime.fromisoformat(value.replace('Z', '+00:00'))


def server_warnings():
    out = []
    for line in (M6 / 'wprs.log').read_text(errors='replace').splitlines():
        try:
            entry = json.loads(line)
        except ValueError:
            continue
        if entry.get('level') == 'INFO':
            continue
        fields = entry.get('fields', {})
        error = fields.get('error') or fields.get('message') or ''
        out.append((parse_time(entry['timestamp']), error, fields.get('path', '')))
    return out


def normalise_warning(error):
    error = re.sub(r'\d+', 'N', error)
    return error[:160]


BACKGROUND = ['wp-compression-test']
SERVER_LABELS = [
    ('/wp/vN/plugins', 'Needs a PHP test plugin (the plugins REST route is unported; wprs runs no PHP plugins)'),
]

CLIENT_PATTERNS = [
    (r'theme "(twentytwentyone|emptytheme|gutenberg-test-themes/[^"]+)" is not installed',
     'Test theme not available (wprs serves compiled-in themes only)'),
    (r'gutenberg-test-|plugin', 'Needs a PHP test plugin or the plugins REST route'),
    (r'wprs_not_implemented', 'Server answered 501 (route not ported)'),
    (r'Timeout .*exceeded|waitForFunction|toBeVisible|toHaveText|toBeFocused|toEqual|toMatch|toBe\b',
     'Editor behaviour differs (assertion/timeout without a server error)'),
]


def classify(row, warnings):
    if row['start']:
        start = parse_time(row['start'])
        end = start + datetime.timedelta(milliseconds=row['duration'] + 1000)
        hits = [w for w in warnings if start <= w[0] <= end]
        # The compression test runs on every admin page load and only logs
        # a console error, which the e2e fixture does not fail on: it is
        # never the cause.
        hits = [w for w in hits if not any(b in w[1] for b in BACKGROUND)]
        if hits:
            cause = normalise_warning(hits[0][1])
            for needle, label in SERVER_LABELS:
                if needle in cause:
                    return label, hits[0][2]
            return 'server: ' + cause, hits[0][2]
    for pattern, label in CLIENT_PATTERNS:
        if re.search(pattern, row['error']):
            return label, ''
    return 'Other: ' + row['error'][:120], ''


def main():
    data = {}
    for target in ('php', 'wprs'):
        path = M6 / f'results-{target}' / 'results.json'
        data[target] = tests(json.loads(path.read_text())) if path.exists() else []
    summary = {target: counts(rows) for target, rows in data.items()}
    php_status = {(r['file'], r['title']): r['status'] for r in data['php']}
    warnings = server_warnings()
    causes = collections.defaultdict(list)
    for row in data['wprs']:
        if row['status'] != 'unexpected':
            continue
        cause, path = classify(row, warnings)
        causes[cause].append({**row, 'path': path, 'php': php_status.get((row['file'], row['title']))})
    ranked = sorted(causes.items(), key=lambda item: -len(item[1]))
    # Failures that also fail on PHP are environment/suite issues, not wprs gaps.
    both = sum(1 for rows in causes.values() for r in rows if r['php'] == 'unexpected')
    report = {'summary': summary, 'wprs_failures_also_failing_on_php': both,
              'causes': [{'cause': cause, 'count': len(rows),
                          'wprs_only': sum(1 for r in rows if r['php'] != 'unexpected'),
                          'paths': collections.Counter(r['path'] for r in rows if r['path']).most_common(3),
                          'examples': [f"{r['file']}: {r['title']}" for r in rows[:3]]}
                         for cause, rows in ranked]}
    if '--json' in sys.argv:
        print(json.dumps(report, indent=1))
        return
    print(json.dumps(summary))
    print('wprs failures also failing on PHP:', both)
    for item in report['causes']:
        print(f"{item['count']:5d} ({item['wprs_only']} wprs-only)  {item['cause']}")
        for path, n in item['paths']:
            print(f'        {n:4d} {path}')


if __name__ == '__main__':
    main()
