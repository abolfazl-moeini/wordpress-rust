import unittest
from compare import normalized, differences


def response(body, content_type='text/html', headers=None, status=200):
    return {'status': status, 'headers': [('Content-Type', content_type)] + (headers or []), 'body': body}


class ComparisonTests(unittest.TestCase):
    def equal(self, a, b):
        self.assertEqual([], differences(normalized(a), normalized(b)))

    def different(self, a, b):
        self.assertTrue(differences(normalized(a), normalized(b)))

    def test_attribute_order_and_layout_whitespace(self):
        self.equal(response('<div a="1" b="2"><p>Hello</p>\n<p>world</p></div>'),
                   response('<div b="2" a="1"><p>Hello</p><p>world</p></div>'))

    def test_text_changes_remain_failures(self):
        self.different(response('<p>Hello world</p>'), response('<p>Hello reader</p>'))

    def test_inline_boundary_spaces_remain_observable(self):
        self.different(response('<p>Hello <b>world</b></p>'), response('<p>Hello<b>world</b></p>'))

    def test_css_whitespace(self):
        self.equal(response('<style>.a { color: red; }</style>'), response('<style>.a{color:red}</style>'))

    def test_invalid_css_remains_observable(self):
        self.different(response('<div style="broken one"></div>'), response('<div style="broken two"></div>'))

    def test_css_rule_order_and_descendant_selector(self):
        self.different(response('<style>.a .b{color:red}</style>'), response('<style>.a.b{color:red}</style>'))
        self.different(response('<style>.a{color:red}.a{color:blue}</style>'), response('<style>.a{color:blue}.a{color:red}</style>'))

    def test_json_object_order_and_array_order(self):
        self.equal(response('{"a":1,"b":2}', 'application/json'), response('{"b":2,"a":1}', 'application/json'))
        self.different(response('[1,2]', 'application/json'), response('[2,1]', 'application/json'))

    def test_json_boolean_is_not_a_number(self):
        self.different(response('{"v":true}', 'application/json'), response('{"v":1}', 'application/json'))

    def test_inline_json(self):
        self.equal(response('<script type="application/json">{"a":1,"b":2}</script>'), response('<script type="application/json">{"b":2,"a":1}</script>'))

    def test_xml_attributes(self):
        self.equal(response('<root b="2" a="1"/>', 'application/xml'), response('<root a="1" b="2"></root>', 'application/xml'))

    def test_redirect_cookie_and_custom_header_changes(self):
        for name, a, b in [('Location', '/a', '/b'), ('Set-Cookie', 'x=1; HttpOnly', 'x=1'), ('X-WP-Total', '1', '2')]:
            self.different(response('', headers=[(name, a)]), response('', headers=[(name, b)]))

    def test_status_changes(self):
        self.different(response('', status=200), response('', status=501))

    def test_preformatted_whitespace(self):
        self.different(response('<pre>a b</pre>'), response('<pre>a  b</pre>'))

    def test_no_nonce_or_timestamp_masking(self):
        self.different(response('<input name="_wpnonce" value="one">'), response('<input name="_wpnonce" value="two">'))
        self.different(response('{"modified":"2024-01-01"}', 'application/json'), response('{"modified":"2024-01-02"}', 'application/json'))
