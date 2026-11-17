"""Weakening the oracle must be blocked; ordinary additions must not be."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import oracle_guard


class OracleGuardTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.previous = os.getcwd()
        os.chdir(self.root)
        self.addCleanup(os.chdir, self.previous)
        environment = patch.dict(os.environ, {'GIT_CONFIG_GLOBAL': os.devnull, 'GIT_CONFIG_SYSTEM': os.devnull})
        environment.start()
        self.addCleanup(environment.stop)
        os.environ.pop('WPRS_ORACLE_APPROVED', None)
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.email', 'test@example.test')
        self.git('config', 'user.name', 'Test')
        self.write('harness/compare.py', 'strict = True\n')
        self.write('harness/tests/test_compare.py', 'pass\n')
        self.write('harness/php/caps-oracle.php', '<?php\n')
        self.write('harness/query_paths.json', json.dumps(['/', '/?p=1']))
        self.write('harness/golden/absint.json', json.dumps({'reference_version': '7.1.4', 'cases': [
            {'id': 'golden:absint:0000', 'input': -1, 'expected': 1},
            {'id': 'golden:absint:0001', 'input': 0, 'expected': 0}]}))
        self.write('harness/golden/transients.json', json.dumps({'reference_version': '7.1.4', 'cases': [
            {'id': 'transients:0000', 'input': {'oracle_time': 100, 'ops': ['set']}, 'expected': {'timeout': 160}}]}))
        self.write('harness/known-failures/smoke.json', json.dumps({'groups': [{'reason': 'r', 'ids': ['http:home', 'http:tag']}]}))
        self.write('src/lib.rs', '// code\n')
        self.git('add', '-A')
        self.git('commit', '-q', '-m', 'base')
        self.git('checkout', '-q', '-b', 'work')

    def git(self, *args):
        subprocess.run(['git', *args], check=True, capture_output=True, text=True)

    def write(self, path, text):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)

    def golden(self, cases, name='absint'):
        self.write(f'harness/golden/{name}.json', json.dumps({'reference_version': '7.1.4', 'cases': cases}))

    def blocked(self):
        return oracle_guard.check()['blocked']

    def test_ordinary_work_passes(self):
        self.write('src/lib.rs', '// more code\n')
        self.write('harness/tests/test_new.py', 'pass\n')
        self.write('harness/golden/esc_html.json', json.dumps({'cases': []}))
        self.write('harness/query_paths.json', json.dumps(['/', '/?p=1', '/?p=2']))
        self.golden([{'id': 'golden:absint:0000', 'input': -1, 'expected': 1},
                     {'id': 'golden:absint:0001', 'input': 0, 'expected': 0},
                     {'id': 'golden:absint:0002', 'input': 7, 'expected': 7}])
        self.assertEqual([], self.blocked())

    def test_protected_file_change_is_blocked(self):
        self.write('harness/compare.py', 'strict = False\n')
        self.assertEqual(1, len(self.blocked()))

    def test_existing_test_cannot_be_changed_or_deleted(self):
        (self.root / 'harness/tests/test_compare.py').unlink()
        self.assertIn('deleted', self.blocked()[0])

    def test_changed_golden_expectation_is_blocked(self):
        self.golden([{'id': 'golden:absint:0000', 'input': -1, 'expected': -1},
                     {'id': 'golden:absint:0001', 'input': 0, 'expected': 0}])
        self.assertIn('0 existing case(s) removed, 1 changed', self.blocked()[0])

    def test_removed_golden_case_and_file_are_blocked(self):
        self.golden([{'id': 'golden:absint:0000', 'input': -1, 'expected': 1}])
        self.assertIn('1 existing case(s) removed', self.blocked()[0])
        (self.root / 'harness/golden/absint.json').unlink()
        self.assertIn('golden file deleted', self.blocked()[0])

    def test_golden_header_change_is_blocked(self):
        self.write('harness/golden/absint.json', json.dumps({'reference_version': '9.9', 'cases': [
            {'id': 'golden:absint:0000', 'input': -1, 'expected': 1},
            {'id': 'golden:absint:0001', 'input': 0, 'expected': 0}]}))
        self.assertIn('reference_version', self.blocked()[0])

    def test_observed_clock_may_change_but_program_may_not(self):
        self.golden([{'id': 'transients:0000', 'input': {'oracle_time': 999, 'ops': ['set']},
                      'expected': {'timeout': 1059}}], 'transients')
        self.assertEqual([], self.blocked())
        self.golden([{'id': 'transients:0000', 'input': {'oracle_time': 999, 'ops': ['delete']},
                      'expected': {'timeout': 1059}}], 'transients')
        self.assertEqual(1, len(self.blocked()))

    def test_corpus_list_is_append_only(self):
        self.write('harness/query_paths.json', json.dumps(['/']))
        self.assertIn('removed', self.blocked()[0])

    def test_baseline_may_shrink_but_not_grow(self):
        self.write('harness/known-failures/smoke.json', json.dumps({'groups': [{'reason': 'r', 'ids': ['http:home']}]}))
        self.assertEqual([], self.blocked())
        self.write('harness/known-failures/smoke.json', json.dumps({'groups': [{'reason': 'r', 'ids': ['http:home', 'http:feed']}]}))
        self.assertIn('http:feed', self.blocked()[0])
        self.write('harness/known-failures/unit.json', json.dumps({'groups': [{'reason': 'r', 'ids': ['http:x']}]}))
        self.assertEqual(2, len(self.blocked()))

    def test_oracle_script_edit_is_reported_for_review(self):
        self.write('harness/php/caps-oracle.php', '<?php // changed\n')
        result = oracle_guard.check()
        self.assertEqual([], result['blocked'])
        self.assertEqual(1, len(result['review']))

    def test_committed_changes_are_checked_and_trailer_approves(self):
        self.write('harness/compare.py', 'strict = False\n')
        self.git('commit', '-q', '-am', 'weaken')
        result = oracle_guard.check()
        self.assertEqual(1, len(result['blocked']))
        self.assertIsNone(result['approval'])
        self.git('commit', '-q', '--allow-empty', '-m', 'approve\n\nOracle-Change-Approved: owner asked for it')
        self.assertIn('owner asked for it', oracle_guard.check()['approval'])

    def test_environment_approval(self):
        self.write('harness/compare.py', 'strict = False\n')
        with patch.dict(os.environ, {'WPRS_ORACLE_APPROVED': 'owner said so'}):
            self.assertIn('owner said so', oracle_guard.check()['approval'])


if __name__ == '__main__':
    unittest.main()
