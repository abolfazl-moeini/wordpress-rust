"""A ledger suite must never hide missing or failed oracle vectors."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import runner


class GoldenEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / 'harness/golden').mkdir(parents=True)
        self.document = {
            'reference_version': runner.PIN['version'], 'function': 'absint',
            'reference': 'wp-includes/load.php::absint', 'cases': [
                {'id': 'golden:absint:0000', 'input': -1, 'expected': 1},
                {'id': 'golden:absint:0001', 'input': 0, 'expected': 0}]}
        (self.root / 'harness/ports.json').write_text(json.dumps({
            'function:wp-includes/load.php:absint': {'rust': 'test', 'cases': ['suite:absint']}}))
        for name, value in [('ROOT', self.root), ('GOLDENS', {'absint': ('wp-includes/load.php', 2)})]:
            patcher = patch.object(runner, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def replay(self, output='1\n0\n', selected=None):
        (self.root / 'harness/golden/absint.json').write_text(json.dumps(self.document))
        with patch.object(runner.subprocess, 'run') as process:
            process.return_value.returncode = 0
            process.return_value.stdout = output
            return runner.golden_cases(selected)

    def test_complete_suite_requires_all_vectors_to_pass(self):
        self.assertTrue(self.replay()[-1]['passed'])
        failed = self.replay('2\n0\n')
        self.assertFalse(failed[0]['passed'])
        self.assertFalse(failed[-1]['passed'])

    def test_missing_duplicate_or_wrong_version_corpus_is_rejected(self):
        original = json.dumps(self.document)
        for mutation in ('missing', 'duplicate', 'version'):
            self.document = json.loads(original)
            if mutation == 'missing':
                self.document['cases'].pop()
            elif mutation == 'duplicate':
                self.document['cases'][1]['id'] = self.document['cases'][0]['id']
            else:
                self.document['reference_version'] = 'wrong'
            with self.subTest(mutation=mutation), self.assertRaises(RuntimeError):
                self.replay()

    def test_partial_replay_cannot_emit_suite_evidence(self):
        results = self.replay('1\n', selected='golden:absint:0000')
        self.assertEqual(len(results), 1)
        self.assertEqual(results[0]['kind'], 'golden')

    def test_bool_and_integer_results_are_distinct(self):
        self.assertFalse(self.replay('true\n0\n')[-1]['passed'])

    def test_nested_hook_results_keep_boolean_and_integer_types_distinct(self):
        self.document['cases'][0]['expected'] = {'result': False, 'calls': [[False, None]]}
        self.assertTrue(self.replay('{"result":false,"calls":[[false,null]]}\n0\n')[-1]['passed'])
        self.assertFalse(self.replay('{"result":0,"calls":[[false,null]]}\n0\n')[-1]['passed'])
        self.assertFalse(self.replay('{"result":false,"calls":[[0,null]]}\n0\n')[-1]['passed'])

    def test_truncated_replayer_output_is_an_error(self):
        with self.assertRaises(RuntimeError):
            self.replay('1\n')


if __name__ == '__main__':
    unittest.main()
