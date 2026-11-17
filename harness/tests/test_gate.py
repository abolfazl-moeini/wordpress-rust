"""The gate passes only when the failing set equals the approved baseline."""
import json
from pathlib import Path
import tempfile
import unittest

import gate


def case(case_id, passed):
    return {'id': case_id, 'passed': passed}


class GateTests(unittest.TestCase):
    known = {'http:home': 'not rendered yet'}

    def test_known_failures_alone_pass(self):
        result = gate.evaluate([case('http:home', False), case('http:feed', True)], self.known, True)
        self.assertTrue(result['passed'])
        self.assertEqual(1, result['known_failures'])

    def test_new_failure_is_a_regression(self):
        result = gate.evaluate([case('http:home', False), case('http:feed', False)], self.known, True)
        self.assertFalse(result['passed'])
        self.assertEqual(['http:feed'], result['regressions'])

    def test_fixed_case_must_leave_the_baseline(self):
        result = gate.evaluate([case('http:home', True)], self.known, True)
        self.assertFalse(result['passed'])
        self.assertEqual(['http:home'], result['fixed'])

    def test_vanished_case_is_stale_only_in_complete_runs(self):
        cases = [case('http:feed', True)]
        self.assertEqual(['http:home'], gate.evaluate(cases, self.known, True)['stale'])
        self.assertFalse(gate.evaluate(cases, self.known, True)['passed'])
        self.assertTrue(gate.evaluate(cases, self.known, False)['passed'])

    def test_empty_baseline_requires_everything_to_pass(self):
        self.assertTrue(gate.evaluate([case('a', True)], {}, True)['passed'])
        self.assertFalse(gate.evaluate([case('a', False)], {}, True)['passed'])

    def test_baseline_file_needs_reasons_and_unique_ids(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'smoke.json'
            path.write_text(json.dumps({'groups': [{'reason': 'why', 'ids': ['a', 'b']}]}))
            self.assertEqual({'a': 'why', 'b': 'why'}, gate.load('smoke', directory))
            self.assertEqual({}, gate.load('missing', directory))
            path.write_text(json.dumps({'groups': [{'reason': ' ', 'ids': ['a']}]}))
            with self.assertRaises(ValueError):
                gate.load('smoke', directory)
            path.write_text(json.dumps({'groups': [{'reason': 'x', 'ids': ['a']}, {'reason': 'y', 'ids': ['a']}]}))
            with self.assertRaises(ValueError):
                gate.load('smoke', directory)

    def test_committed_baselines_load(self):
        for path in gate.BASELINE_DIR.glob('*.json'):
            self.assertTrue(gate.load(path.stem), path.name)


if __name__ == '__main__':
    unittest.main()
