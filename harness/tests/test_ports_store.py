"""Ledger claims and preservation of unverified reasons through updates."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ports_store


class PortsStoreTest(unittest.TestCase):
    key = 'function:wp-includes/example.php:example'
    port = {'rust': 'wp-includes/wprs-example/src/example.rs', 'cases': ['suite:example']}
    reason = 'The harness never calls the pinned PHP function.'

    def test_marked_entry_can_keep_stale_history(self):
        marked = {**self.port, 'unverified': self.reason}
        self.assertIsNone(ports_store.verification_issue(self.key, marked, set()))
        for reason in ('', '   ', None, True):
            with self.subTest(reason=reason):
                self.assertIn('nonempty reason', ports_store.verification_issue(
                    self.key, {**marked, 'unverified': reason}, set()))

    def test_report_check_rejects_missing_case(self):
        with tempfile.TemporaryDirectory() as root:
            ports_store.store({self.key: self.port}, root)
            with self.assertRaisesRegex(RuntimeError, 'absent from the smoke report: suite:example'):
                ports_store.check(root, case_ids=['suite:other'])
            ports_store.check(root, case_ids=['suite:example'])
            fixture_port = {**self.port, 'cases': ['http:postname:page:1-example']}
            ports_store.store({self.key: fixture_port}, root)
            ports_store.check(root, case_ids=[], outside_report=('http:postname:',))

    def test_known_bad_evidence_needs_an_independent_comparison(self):
        key = 'method:wp-admin/includes/class-wp-comments-list-table.php:WP_Comments_List_Table::display'
        suite = 'taxonomy-api:list-tables-diff-atom'
        port = {**self.port, 'cases': [suite]}
        self.assertIn('do not compare behavior', ports_store.verification_issue(key, port, None))
        self.assertIsNone(ports_store.verification_issue(
            key, {**port, 'cases': [suite, 'admin:comments']}, None))

    def test_known_test_only_module_is_rejected_even_with_passing_case(self):
        for rust in ('wp-includes/wprs-rest/src/url_details_controller.rs',
                     'wprs_rest::ability_categories::WpAbilityCategory',
                     'src/vectors/example_vectors.rs'):
            with self.subTest(rust=rust):
                self.assertIn('only used by the harness', ports_store.verification_issue(
                    self.key, {**self.port, 'rust': rust}, {'suite:example'}))

    def test_store_and_merge_keep_unverified_reason(self):
        with tempfile.TemporaryDirectory() as root:
            ports_store.store({self.key: {**self.port, 'unverified': self.reason}}, root)
            update = {'rust': self.port['rust'], 'cases': ['suite:another']}
            ports_store.store({self.key: update}, root, merge=True)
            self.assertEqual(ports_store.load(root)[self.key], {
                **self.port, 'cases': ['suite:example', 'suite:another'], 'unverified': self.reason,
            })
            ports_store.store({self.key: update}, root)
            self.assertEqual(ports_store.load(root)[self.key], {**update, 'unverified': self.reason})

    def test_migrate_merge_preserves_split_and_legacy_reasons(self):
        legacy_key = 'method:wp-includes/example.php:Example::method'
        legacy_port = {**self.port, 'unverified': 'Legacy reason'}
        with tempfile.TemporaryDirectory() as root:
            root = Path(root)
            ports_store.store({self.key: {**self.port, 'unverified': self.reason}}, root)
            legacy = root / ports_store.LEGACY
            update = {**self.port, 'cases': ['suite:another']}
            legacy.write_text(json.dumps({self.key: update, legacy_key: legacy_port}))
            with (patch.object(ports_store, 'ROOT', root),
                  patch.object(ports_store, 'git', side_effect=[legacy.read_text(), 'base', '{}']),
                  patch.object(ports_store.subprocess, 'run')):
                ports_store.migrate_merge()
            self.assertFalse(legacy.exists())
            self.assertEqual(ports_store.load(root), {
                self.key: {**self.port, 'cases': ['suite:example', 'suite:another'],
                           'unverified': self.reason},
                legacy_key: legacy_port,
            })


if __name__ == '__main__':
    unittest.main()
