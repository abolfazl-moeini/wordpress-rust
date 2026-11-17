import unittest
from types import SimpleNamespace
from unittest.mock import patch

import families
from compare import differences, normalized


class FamilyComparisonTests(unittest.TestCase):
    def setUp(self):
        self.runner = SimpleNamespace(normalized=normalized, differences=differences)
        self.case = {'id': 'http:plain:feed:rss', 'path': '/?feed=rss'}

    def response(self, body, content_type='application/rss+xml', status=200):
        return {'status': status, 'headers': [('Content-Type', content_type)], 'body': body}

    def test_malformed_xml_and_json_remain_observable(self):
        for content_type, body in [('application/rss+xml', ''), ('application/json', '{')]:
            with self.subTest(content_type=content_type):
                response = self.response(body, content_type)
                result = families.normalize(self.runner, response)
                self.assertEqual(['unparsed', body], result['body'])
                self.assertEqual([content_type], result['headers']['content-type'])
                self.assertEqual(response, self.response(body, content_type))
                other = families.normalize(self.runner, self.response(body + 'broken', content_type))
                self.assertTrue(differences(result, other))

    def test_valid_response_keeps_comparator_semantics(self):
        response = self.response('{"answer": 42}', 'application/json')
        self.assertEqual(normalized(response), families.normalize(self.runner, response))

    def test_empty_xml_is_a_failed_case_not_an_aborted_run(self):
        responses = [self.response('<rss/>'), self.response('')]
        with patch.object(families, 'fetch', side_effect=responses):
            result = families.compare(self.runner, self.case, full=False)
        self.assertFalse(result['passed'])
        self.assertEqual('body', result['differences'][0]['field'])

    def test_reference_transport_failure_is_a_harness_error(self):
        with patch.object(families, 'fetch', side_effect=TimeoutError('timed out')):
            with self.assertRaisesRegex(RuntimeError, 'Reference failed'):
                families.compare(self.runner, self.case, full=False)

    def test_target_transport_failure_remains_a_failed_case(self):
        with patch.object(families, 'fetch', side_effect=[self.response('<rss/>'), TimeoutError('timed out')]):
            result = families.compare(self.runner, self.case, full=False)
        self.assertFalse(result['passed'])
        self.assertIsNone(result['wprs_status'])
        self.assertEqual('transport', result['differences'][0]['field'])


if __name__ == '__main__':
    unittest.main()
