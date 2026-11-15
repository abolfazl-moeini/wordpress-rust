"""Stored-value comparisons preserve PHP key order, guards and scalar types."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import runner


class StorageEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / 'harness/golden').mkdir(parents=True)
        self.document = {'reference_version': runner.PIN['version'], 'contract': 'SPEC.md §5.3',
                         'cases': [{'id': f'storage:{i:04}', 'input': {'2': 'two', '0': 'zero'},
                                    'stored': '{"2":"two","0":"zero"}',
                                    'decoded': {'2': 'two', '0': 'zero'}} for i in range(2048)]}
        patcher = patch.object(runner, 'ROOT', self.root)
        patcher.start()
        self.addCleanup(patcher.stop)

    def replay(self, stored, selected='storage:0000'):
        (self.root / 'harness/golden/storage.json').write_text(json.dumps(self.document))
        with patch.object(runner.subprocess, 'run') as process:
            process.return_value.returncode = 0
            process.return_value.stdout = json.dumps(stored) + '\n'
            return runner.storage_cases(selected)[0]

    def test_structured_json_formatting_is_not_significant_but_order_is(self):
        self.assertTrue(self.replay('{ "2": "two", "0": "zero" }')['passed'])
        self.assertFalse(self.replay('{"0":"zero","2":"two"}')['passed'])

    def test_plain_scalar_text_must_match_exactly(self):
        self.document['cases'][0]['decoded'] = '1.0E+14'
        self.assertTrue(self.replay('1.0E+14')['passed'])
        self.assertFalse(self.replay('100000000000000')['passed'])

    def test_string_guards_and_nested_scalar_types_are_significant(self):
        self.document['cases'][0]['decoded'] = '[1]'
        self.assertTrue(self.replay('"[1]"')['passed'])
        self.assertFalse(self.replay('[1]')['passed'])
        self.document['cases'][0]['decoded'] = [True]
        self.assertFalse(self.replay('[1]')['passed'])

    def test_invalid_json_constants_remain_literal_strings(self):
        self.document['cases'][0]['decoded'] = '[NaN]'
        self.assertTrue(self.replay('[NaN]')['passed'])

    def test_missing_corpus_or_output_is_an_error(self):
        self.document['cases'].pop()
        with self.assertRaises(RuntimeError):
            self.replay('{}')


if __name__ == '__main__':
    unittest.main()
