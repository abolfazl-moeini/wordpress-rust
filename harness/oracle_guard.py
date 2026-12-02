#!/usr/bin/env python3
"""Oracle guard: changes that could weaken the parity oracle need owner approval.

The implementing agent also edits the harness. This check keeps the parts that
decide what "equal" means, and the recorded expectations, from changing as a
side effect of an implementation slice.

Blocked without approval:
- any change to a protected file (comparator, normalisation list, recorded
  deviations, fixture transfer, the gate and this guard, CI, the pinned
  reference version, existing harness tests);
- deleting a golden file, or removing or changing an existing golden case
  (appending new cases is always allowed);
- removing a path from an append-only corpus list;
- adding a case to a known-failure baseline (removing one is always allowed).

Reported for review, not blocked: edits to existing oracle scripts.

Approval is explicit and visible in history: a commit in the checked range
carries the trailer `Oracle-Change-Approved: <reason>`, written only on the
project owner's instruction. For uncommitted work the owner can instead set
WPRS_ORACLE_APPROVED="<reason>" for one run.

Usage: oracle_guard.py [--base <git ref>]
Exit 0: nothing blocked, or approved. Exit 1: blocked changes. Exit 2: error.
"""
import argparse
import fnmatch
import json
import os
import subprocess
import sys

PROTECTED = [
    'harness/compare.py', 'harness/NORMALISE.md', 'harness/gate.py', 'harness/oracle_guard.py',
    'harness/php/snapshot.php', 'harness/php/stored-values.php', 'harness/tests/*',
    'docs/DEVIATIONS.md', 'reference/REFERENCE_VERSION', '.github/workflows/*', '.github/CODEOWNERS', '.githooks/*',
]
# Adding a new harness test is ordinary work; only existing ones are protected.
ADDITIONS_ALLOWED = ['harness/tests/*']
GOLDEN = 'harness/golden/*.json'
# Recorded wall-clock observations change on every regeneration. For these
# files the case IDs and the programs must stay; observed times may differ.
OBSERVED_CLOCK = {'harness/golden/transients.json': ('oracle_time',)}
APPEND_ONLY_LISTS = ['harness/query_paths.json']
BASELINES = 'harness/known-failures/*.json'
REVIEW = ['harness/php/*.php', 'harness/*_check.py', 'harness/*_corpus.py', 'harness/native-router.php']
TRAILER = 'Oracle-Change-Approved'


def git(*args, check=True):
    result = subprocess.run(['git', *args], text=True, capture_output=True)
    if check and result.returncode:
        raise RuntimeError(f"git {' '.join(args)} failed: {result.stderr.strip()}")
    return result


def matches(path, patterns):
    return any(fnmatch.fnmatchcase(path, pattern) for pattern in patterns)


def default_base():
    """Where this work started: the merge base with the default branch.

    The local default branch is normally ahead of its remote copy; CI has only
    the remote. On the default branch itself, uncommitted work is compared with
    HEAD and a clean tree with the previous commit."""
    head = git('rev-parse', 'HEAD').stdout.strip()
    for ref in ('main', 'origin/main'):
        if git('rev-parse', '--verify', '--quiet', ref, check=False).returncode == 0:
            base = git('merge-base', 'HEAD', ref).stdout.strip()
            if base != head:
                return base
            break
    if git('status', '--porcelain').stdout.strip():
        return head
    parent = git('rev-parse', '--verify', '--quiet', 'HEAD~1', check=False)
    return parent.stdout.strip() if parent.returncode == 0 else head


def changed_files(base):
    """[(status, path)] between base and the working tree, untracked included."""
    rows = []
    for line in git('diff', '--name-status', '--no-renames', base).stdout.splitlines():
        status, path = line.split('\t', 1)
        rows.append((status[0], path))
    for path in git('ls-files', '--others', '--exclude-standard').stdout.splitlines():
        rows.append(('A', path))
    return rows


def at_base(base, path):
    result = git('show', f'{base}:{path}', check=False)
    return result.stdout if result.returncode == 0 else None


def golden_violations(path, old_text, new_text):
    try:
        old, new = json.loads(old_text), json.loads(new_text)
    except ValueError:
        return [f'{path}: not valid JSON, cannot prove existing cases are unchanged']
    problems = []
    for key in old:
        if key != 'cases' and old[key] != new.get(key):
            problems.append(f'{path}: header field {key!r} changed')
    ignored = OBSERVED_CLOCK.get(path)

    def comparable(case):
        if ignored is None:
            return case
        program = case.get('input')
        if isinstance(program, dict):
            program = {k: v for k, v in program.items() if k not in ignored}
        return {'id': case['id'], 'input': program}

    current = {case['id']: case for case in new.get('cases', [])}
    removed = changed = 0
    first = None
    for case in old.get('cases', []):
        other = current.get(case['id'])
        if other is None:
            removed += 1
            first = first or case['id']
        elif json.dumps(comparable(case), sort_keys=True) != json.dumps(comparable(other), sort_keys=True):
            changed += 1
            first = first or case['id']
    if removed or changed:
        problems.append(f'{path}: {removed} existing case(s) removed, {changed} changed (first: {first})')
    return problems


def baseline_ids(text):
    return {case_id for group in json.loads(text)['groups'] for case_id in group['ids']}


def inspect(base):
    blocked, review = [], []
    for status, path in changed_files(base):
        if matches(path, PROTECTED):
            old = at_base(base, path)
            if old is None and matches(path, ADDITIONS_ALLOWED):
                continue
            blocked.append(f'{path}: protected file {"deleted" if status == "D" else "added" if old is None else "changed"}')
        elif fnmatch.fnmatchcase(path, GOLDEN):
            old = at_base(base, path)
            if status == 'D':
                blocked.append(f'{path}: golden file deleted')
            elif old is not None:
                with open(path) as handle:
                    blocked.extend(golden_violations(path, old, handle.read()))
        elif path in APPEND_ONLY_LISTS:
            old = at_base(base, path)
            if old is not None:
                if status == 'D':
                    blocked.append(f'{path}: corpus list deleted')
                else:
                    with open(path) as handle:
                        current = json.load(handle)
                    missing = [item for item in json.loads(old) if item not in current]
                    if missing:
                        blocked.append(f'{path}: {len(missing)} existing entr(ies) removed (first: {missing[0]})')
        elif fnmatch.fnmatchcase(path, BASELINES):
            if status == 'D':
                continue
            old = at_base(base, path)
            with open(path) as handle:
                added = sorted(baseline_ids(handle.read()) - (baseline_ids(old) if old else set()))
            if added:
                blocked.append(f'{path}: {len(added)} case(s) added to the known-failure baseline '
                               f'(first: {added[0]})')
        elif matches(path, REVIEW) and at_base(base, path) is not None:
            review.append(f'{path}: existing oracle script {"deleted" if status == "D" else "changed"}')
    return blocked, review


def approval(base):
    reason = os.environ.get('WPRS_ORACLE_APPROVED', '').strip()
    if reason:
        return 'WPRS_ORACLE_APPROVED: ' + reason
    log = git('log', f'--format=%(trailers:key={TRAILER},valueonly)', f'{base}..HEAD').stdout
    reasons = [line.strip() for line in log.splitlines() if line.strip()]
    return f'{TRAILER}: ' + '; '.join(reasons) if reasons else None


def check(base=None):
    base = base or default_base()
    blocked, review = inspect(base)
    return {'base': base, 'blocked': blocked, 'review': review,
            'approval': approval(base) if blocked else None}


def report(result):
    lines = []
    for item in result['review']:
        lines.append('review: ' + item)
    for item in result['blocked']:
        lines.append(('approved: ' if result['approval'] else 'BLOCKED: ') + item)
    if result['blocked'] and result['approval']:
        lines.append(f"Oracle guard: {len(result['blocked'])} protected change(s), approved ({result['approval']})")
    elif result['blocked']:
        lines.append(f"Oracle guard: FAIL, {len(result['blocked'])} change(s) need owner approval. "
                     f"Stop and ask the project owner; do not add the {TRAILER} trailer yourself.")
    else:
        lines.append('Oracle guard: PASS' + (f" ({len(result['review'])} oracle script change(s) to review)"
                                             if result['review'] else ''))
    return '\n'.join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--base', help='git ref to compare with (default: merge base with main)')
    args = parser.parse_args()
    result = check(args.base)
    print(report(result))
    return int(bool(result['blocked']) and not result['approval'])


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, ValueError, KeyError) as error:
        print('ORACLE GUARD ERROR:', error, file=sys.stderr)
        sys.exit(2)
