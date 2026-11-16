import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import runner


class RestWriteEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.local = Path(self.directory.name)
        self.response = {'status': 201, 'headers': [('Content-Type', 'application/json')], 'body': '{}'}
        self.case = {'id': 'http:write', 'path': '/?rest_route=/wp/v2/posts', 'method': 'POST', 'json': {'title': 'Draft'}}
        (self.local / 'rest-write-before.json').write_text(json.dumps({'passed': True}))

    def test_matching_response_cannot_hide_database_mismatch(self):
        state = {'passed': False, 'differences': [{'kind': 'schema', 'table': 'wp_posts'}]}
        (self.local / 'rest-write-after.json').write_text(json.dumps(state))
        with patch.object(runner, 'LOCAL', self.local), patch.object(runner.native, 'wp') as oracle, patch.object(runner, 'fetch', return_value=self.response), patch.object(runner.time, 'sleep'):
            result = runner.http_case(self.case)
        self.assertFalse(result['passed'])
        self.assertEqual(result['differences'], [{'field': 'database-state', 'differences': state['differences']}])
        self.assertEqual([call.args[2] for call in oracle.call_args_list], ['save', 'transfer', 'compare', 'restore', 'transfer'])

    def test_request_error_still_restores_both_databases(self):
        with patch.object(runner, 'LOCAL', self.local), patch.object(runner.native, 'wp') as oracle, patch.object(runner, 'fetch', side_effect=OSError('test request failure')), patch.object(runner.time, 'sleep'):
            with self.assertRaises(OSError):
                runner.http_case(self.case)
        self.assertEqual([call.args[2] for call in oracle.call_args_list], ['save', 'transfer', 'restore', 'transfer'])

    def test_get_requests_do_not_checkpoint_or_reset_state(self):
        with patch.object(runner.native, 'wp') as oracle, patch.object(runner, 'fetch', return_value=self.response):
            result = runner.http_case({'id': 'http:read', 'path': '/'})
        self.assertTrue(result['passed'])
        oracle.assert_not_called()

    def test_unequal_starting_snapshots_refuse_before_http(self):
        (self.local / 'rest-write-before.json').write_text(json.dumps({'passed': False}))
        with patch.object(runner, 'LOCAL', self.local), patch.object(runner.native, 'wp') as oracle, patch.object(runner, 'fetch') as fetch:
            with self.assertRaisesRegex(RuntimeError, 'precondition snapshots differ'):
                runner.http_case(self.case)
        fetch.assert_not_called()
        self.assertEqual([call.args[2] for call in oracle.call_args_list], ['save', 'transfer', 'restore', 'transfer'])
