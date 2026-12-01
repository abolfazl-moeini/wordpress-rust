"""Regression cases for the reviewed evidence rules in the ledger check."""
import unittest

from harness import ports_store


class ReviewedEvidenceTest(unittest.TestCase):
    def test_reviewed_modules_are_scoped_and_independent_pointers_count(self):
        known_pointers = [
            'wp_admin::screens::comment_hooks_api::record_comment_hooks',
            'crate::admin::comment_hooks_api::record_comment_hooks',
            'src/admin/media_ops.rs::media_upload_tabs',
            'wprs_auth::sodium::compat::crypto_box',
            'wp-includes/wprs-auth/src/sodium/compat.rs::crypto_box',
            'src/vectors.rs::vectors',
        ]
        for pointer in known_pointers:
            with self.subTest(pointer=pointer):
                self.assertTrue(ports_store.harness_only_pointer(pointer))
                self.assertFalse(ports_store.harness_only_pointer(
                    pointer + ', wprs_auth::fast_hash::wp_fast_hash'))
                self.assertFalse(ports_store.harness_only_pointer(
                    pointer + ', wp-includes/wprs-auth/src/fast_hash.rs::wp_fast_hash'))
        self.assertFalse(ports_store.harness_only_pointer('wprs_model::sodium'))
        self.assertFalse(ports_store.harness_only_pointer('src/server/media_ops.rs'))
        self.assertFalse(ports_store.harness_only_pointer('an unspecified Rust function'))

    def test_fixture_dispatch_only_disqualifies_hooks_without_other_evidence(self):
        port = {'rust': 'wprs_model::comment', 'cases': ['taxonomy-api:comment-remaining-hooks']}
        hook = 'hook:wp-includes/comment.php:comment_post'
        self.assertIn('do not compare behavior', ports_store.verification_issue(hook, port, None))
        self.assertIsNone(ports_store.verification_issue(
            'function:wp-includes/comment.php:wp_insert_comment', port, None))
        self.assertIsNone(ports_store.verification_issue(
            hook, {**port, 'cases': port['cases'] + ['post-api:comments']}, None))

    def test_html_trace_is_scoped_to_exact_methods_and_suites(self):
        port = {'rust': 'wprs-html::tag_processor::TagProcessor',
                'cases': ['suite:WP_HTML_Tag_Processor::next_token']}
        key = 'method:wp-includes/html-api/class-wp-html-tag-processor.php:WP_HTML_Tag_Processor::'
        self.assertIn('do not compare behavior', ports_store.verification_issue(
            key + 'release_bookmark', port, None))
        self.assertIsNone(ports_store.verification_issue(key + 'next_token', port, None))
        self.assertIsNone(ports_store.verification_issue(
            key + 'release_bookmark', {**port, 'cases': ['suite:another_corpus']}, None))
