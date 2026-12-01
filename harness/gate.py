"""Regression gate: compare a run's failures with the owner-approved baseline.

Unfinished behaviour stays a visible failure in every report. The gate adds one
question on top: did this change make anything worse? It passes only when the
set of failing cases equals the recorded baseline.

- A failing case that is not in the baseline is a regression.
- A baseline case that now passes must be removed from the baseline, so a later
  regression of that case is caught (the baseline only ever shrinks).
- A baseline case that no longer exists is stale and must be removed.

Adding a case to a baseline needs owner approval (see oracle_guard.py).
"""
import json
from pathlib import Path

BASELINE_DIR = Path(__file__).resolve().parent / 'known-failures'


def load(family, directory=BASELINE_DIR):
    """Return {case id: reason} for one fixture family."""
    path = Path(directory) / f'{family}.json'
    if not path.exists():
        return {}
    known = {}
    for group in json.loads(path.read_text())['groups']:
        reason = group['reason'].strip()
        if not reason:
            raise ValueError(f'{path.name}: every baseline group needs a reason')
        for case_id in group['ids']:
            if case_id in known:
                raise ValueError(f'{path.name}: {case_id} is listed twice')
            known[case_id] = reason
    return known


def evaluate(cases, known, complete):
    """Compare report cases with the baseline.

    `complete` is False for partial runs (`golden`), where a baseline case that
    was not run is not evidence that it disappeared."""
    failed = {case['id'] for case in cases if not case['passed']}
    passed = {case['id'] for case in cases if case['passed']}
    regressions = sorted(failed - set(known))
    fixed = sorted(passed & set(known))
    stale = sorted(set(known) - failed - passed) if complete else []
    return {'passed': not (regressions or fixed or stale),
            'known_failures': len(failed & set(known)),
            'regressions': regressions, 'fixed': fixed, 'stale': stale}


def describe(result, family):
    lines = []
    if result['regressions']:
        lines.append(f"{len(result['regressions'])} new failure(s): " + ', '.join(result['regressions'][:20])
                     + (' ...' if len(result['regressions']) > 20 else ''))
    if result['fixed']:
        lines.append(f"{len(result['fixed'])} baseline case(s) now pass; remove them from "
                     f"harness/known-failures/{family}.json: " + ', '.join(result['fixed'][:20])
                     + (' ...' if len(result['fixed']) > 20 else ''))
    if result['stale']:
        lines.append(f"{len(result['stale'])} baseline case(s) no longer exist; remove them: "
                     + ', '.join(result['stale'][:20]) + (' ...' if len(result['stale']) > 20 else ''))
    verdict = 'PASS' if result['passed'] else 'FAIL'
    lines.insert(0, f"Gate: {verdict} ({result['known_failures']} known failure(s) in the baseline, "
                    f"{len(result['regressions'])} new)")
    return '\n'.join(lines)


def accepted_report(report, log_lines, known):
    """Project a successful queue verdict onto the original case results."""
    cases = report['cases']
    initial = evaluate(cases, known, complete=True)
    rerun_passes = []
    first_verdict = verdict_line = ''
    for line in log_lines:
        line = line.rstrip('\n')
        if line.startswith('gate: re-running '):
            rerun_passes = []
        if line.startswith('gate:   ') and line.endswith(': passed alone'):
            rerun_passes.append(line[len('gate:   '):-len(': passed alone')])
        if line.startswith('Gate: '):
            first_verdict = first_verdict or line
            verdict_line = line

    initial_line = describe(initial, report['fixture_family']).splitlines()[0]
    if first_verdict != initial_line:
        raise ValueError('Batch log does not match the original report verdict')

    accepted = set()
    if initial['passed']:
        if verdict_line != initial_line:
            raise ValueError('Batch log does not confirm the report verdict')
    else:
        expected = initial['regressions']
        rerun_verdict = f"Gate: PASS (after isolated re-run of {len(expected)} case(s): {' '.join(expected)})"
        if not expected or verdict_line != rerun_verdict or rerun_passes != expected:
            raise ValueError('Batch log does not confirm every accepted isolated re-run')
        accepted.update(expected)

    projected = [{'id': case['id'], 'passed': case['passed'] or case['id'] in accepted}
                 for case in cases]
    if not evaluate(projected, known, complete=True)['passed']:
        raise ValueError('Accepted results do not satisfy the baseline')
    return {'reference_version': report['reference_version'], 'cases': projected,
            'passed_on_isolated_rerun': sorted(accepted)}


if __name__ == '__main__':
    import argparse

    parser = argparse.ArgumentParser(description='Build a parity report from an accepted queue gate')
    parser.add_argument('report', type=Path)
    parser.add_argument('batch_log', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    try:
        report = json.loads(args.report.read_text())
        with args.batch_log.open(errors='replace') as log:
            result = accepted_report(report, log, load(report['fixture_family']))
        args.output.write_text(json.dumps(result, separators=(',', ':')) + '\n')
    except (OSError, ValueError, KeyError) as error:
        parser.exit(1, f'Parity report: {error}\n')
