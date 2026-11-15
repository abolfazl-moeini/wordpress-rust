"""Observed-clock evidence must reject unstable, missing or fabricated metadata."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import runner


class TransientClockEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / 'harness/golden').mkdir(parents=True)
        self.document = {'reference_version': runner.PIN['version'],
                         'source': 'wp-includes/option.php::transient APIs',
                         'clock': 'observed PHP time(), retry on boundary',
                         'cases': [{'id': f'transients:{i:04}', 'input': {'oracle_time': 100},
                                    'clock_before': 100, 'clock_after': 100, 'clock_retries': 0,
                                    'expected': {'value': 1}} for i in range(2)]}
        for name, value in [('ROOT', self.root), ('TRANSIENT_CASE_COUNT', 2)]:
            patcher = patch.object(runner, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)

    def replay(self, output='{"value":1}\n' * 2, selected=None):
        (self.root / 'harness/golden/transients.json').write_text(json.dumps(self.document))
        with patch.object(runner.subprocess, 'run') as process:
            process.return_value.returncode = 0
            process.return_value.stdout = output
            return runner.transient_cases(selected)

    def test_complete_suite_requires_every_result_to_pass(self):
        self.assertTrue(self.replay()[-1]['passed'])
        self.assertFalse(self.replay('{"value":0}\n{"value":1}\n')[-1]['passed'])

    def test_clock_boundary_scalar_type_and_retry_limit_are_enforced(self):
        original = json.dumps(self.document)
        for key, value in [('clock_after', 101), ('clock_before', True), ('clock_retries', 10)]:
            self.document = json.loads(original)
            self.document['cases'][0][key] = value
            with self.subTest(key=key), self.assertRaises(RuntimeError):
                self.replay()

    def test_partial_case_never_emits_suite_evidence(self):
        result = self.replay('{"value":1}\n', selected='transients:0000')
        self.assertEqual(len(result), 1)
        self.assertEqual(result[0]['kind'], 'transients')

    def test_missing_or_truncated_corpus_is_an_error(self):
        with self.assertRaises(RuntimeError):
            self.replay('{"value":1}\n')
        self.document['cases'].pop()
        with self.assertRaises(RuntimeError):
            self.replay()
