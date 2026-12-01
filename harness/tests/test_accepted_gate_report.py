"""Parity publishing consumes only cases accepted in the final queue verdict."""
import unittest

import gate


class AcceptedReportTests(unittest.TestCase):
    known = {'known': 'pending'}
    report = {'reference_version': 'pinned', 'fixture_family': 'smoke', 'cases': [
        {'id': 'known', 'passed': False},
        {'id': 'a', 'passed': False},
        {'id': 'b', 'passed': True},
    ]}
    raw_fail = 'Gate: FAIL (1 known failure(s) in the baseline, 1 new)'
    rerun_pass = 'Gate: PASS (after isolated re-run of 1 case(s): a)'

    def test_rerun_is_applied_to_projection_and_raw_report_is_preserved(self):
        result = gate.accepted_report(self.report, [
            self.raw_fail, 'gate: re-running 1 new failure(s) alone', 'gate:   a: passed alone',
            self.rerun_pass,
        ], self.known)
        self.assertEqual(['a'], result['passed_on_isolated_rerun'])
        self.assertEqual({'known': False, 'a': True, 'b': True},
                         {case['id']: case['passed'] for case in result['cases']})
        self.assertFalse(self.report['cases'][1]['passed'])

    def test_initial_pass(self):
        report = {**self.report, 'cases': self.report['cases'][::2]}
        line = 'Gate: PASS (1 known failure(s) in the baseline, 0 new)'
        self.assertEqual(report['cases'], gate.accepted_report(report, [line], self.known)['cases'])

    def test_incomplete_failed_or_unrelated_rerun_cannot_promote_case(self):
        for lines in [
            [self.raw_fail, self.rerun_pass],
            [self.raw_fail, 'gate:   a: FAILED again', 'Gate: FAIL (still failing alone: a)'],
            [self.raw_fail, 'gate:   b: passed alone', self.rerun_pass],
            [self.raw_fail, 'gate:   a: passed alone'],
        ]:
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                gate.accepted_report(self.report, lines, self.known)

    def test_rerun_cannot_override_stale_baseline(self):
        with self.assertRaisesRegex(ValueError, 'do not satisfy the baseline'):
            gate.accepted_report(self.report, [self.raw_fail, 'gate:   a: passed alone', self.rerun_pass],
                                 {**self.known, 'stale': 'pending'})
