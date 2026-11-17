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
