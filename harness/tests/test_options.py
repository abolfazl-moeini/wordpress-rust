"""Native PHP and SPEC JSON storage evidence must stay distinct and honest."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import runner


class OptionStorageEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / 'harness/golden').mkdir(parents=True)
        self.document = {'reference_version': runner.PIN['version'],
                         'source': 'wp-includes/option.php', 'stored_format_contract': 'SPEC5.3',
                         'cases': [{'id': f'options:{i:04}', 'input': {}, 'expected': {'value': 1}}
                                   for i in range(2)]}
        self.native = json.loads(json.dumps(self.document))
        self.native['stored_format_contract'] = 'php'
        self.native['cases'][0]['expected'] = {'value': 2}
        counter = patch.object(runner, 'OPTION_CASE_COUNT', 2)
        counter.start()
        self.addCleanup(counter.stop)
        patcher = patch.object(runner, 'ROOT', self.root)
        patcher.start()
        self.addCleanup(patcher.stop)

    def replay(self, native=False, selected=None, count=2):
        (self.root / 'harness/golden/options.json').write_text(json.dumps(self.document))
        (self.root / 'harness/golden/options-php-storage.json').write_text(json.dumps(self.native))
        with patch.object(runner.subprocess, 'run') as process:
            process.return_value.returncode = 0
            process.return_value.stdout = '{"value":1}\n' * count
            return runner.option_cases(selected, native_storage=native)

    def test_native_failure_is_retained_and_cannot_overwrite_contract_suite(self):
        contract = self.replay()
        native = self.replay(native=True)
        self.assertTrue(contract[-1]['passed'])
        self.assertFalse(native[0]['passed'])
        self.assertFalse(native[-1]['passed'])
        self.assertEqual(native[-1]['kind'], 'native-storage-suite')
        self.assertTrue({c['id'] for c in contract}.isdisjoint(c['id'] for c in native))

    def test_swapped_storage_metadata_is_rejected(self):
        self.native['stored_format_contract'] = 'SPEC5.3'
        with self.assertRaises(RuntimeError):
            self.replay(native=True)
        self.document['stored_format_contract'] = 'php'
        with self.assertRaises(RuntimeError):
            self.replay()

    def test_native_case_reproduction_never_emits_contract_suite(self):
        self.assertEqual(self.replay(selected='native-options:0000'), [])
        results = self.replay(native=True, selected='native-options:0000', count=1)
        self.assertEqual(len(results), 1)
        self.assertEqual(results[0]['id'], 'native-options:0000')
        self.assertFalse(results[0]['passed'])

    def test_native_and_contract_inputs_must_match_with_scalar_types_intact(self):
        self.document['cases'][0]['input'] = {'value': True}
        self.native['cases'][0]['input'] = {'value': 1}
        with self.assertRaises(RuntimeError):
            self.replay(native=True)

    def test_truncated_native_output_is_an_error(self):
        with self.assertRaises(RuntimeError):
            self.replay(native=True, count=1)
