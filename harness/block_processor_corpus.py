"""WP_Block_Processor (wp-includes/class-wp-block-processor.php); results always
come from the pinned PHP."""
import json
import random

SOURCE = 'wp-includes/class-wp-block-processor.php'
SCRIPT = 'harness/php/block-processor-golden.php'
COUNTS = {
    'WP_Block_Processor::next_token': 1536,
    'WP_Block_Processor::allocate_and_return_parsed_attributes': 1024,
    'WP_Block_Processor::are_equal_block_types': 512,
    'WP_Block_Processor::normalize_block_type': 32,
}
GOLDENS = {name: (SOURCE, count) for name, count in COUNTS.items()}

FRAGMENTS = [
    '<!-- wp:paragraph -->', '<!-- /wp:paragraph -->', '<p>x</p>', '<!-- wp:image {"id":1} /-->',
    '<!-- wp:core/group {"a":[1,2]} -->', '<!-- /wp:group -->', '<!-- /wp:core/group -->',
    '<!-- wp:my-plugin/block-1 {"x":"}"} -->', '<!-- /wp:my-plugin/block-1 -->', '<!--wp:para -->',
    '<!-- wp:Paragraph -->', '<!-- wp:a/ -->', '<!-- wp:9a -->', '<!-- wp:p{"a":1} -->', '<!-- wp:p {"a":1}-->',
    '<!-- wp:p {"a":1} -- >', '<!-- comment -->', '<!---->', '<!-->', '<!--->', '<!-- --!>', '<!-- a -- b -->',
    '<!-- wp:p {bad json} /-->', '<!-- wp:p {"a":"\\u00e9"} /-->', '<!-- wp:p {"a":"\\ud800"} /-->',
    '<!-- wp:p {"t":"\t"} -->', '\xff\xfe', '  \n', 'text', '<!-- /wp:p /-->', '<!-- wp:p    \n\t /-->',
    '<!-- wp:p {} -->', '<!-- wp:p {"a":1} {"b":2} -->', '<!-- /wp:p -->', '<!-- wp:p -->', '<!-- wp:group -->',
    '<!-- wp:p -- -->', '<!-- wp:p x -->', '<!-- wp:core/p/x -->', '<!-- wp:p {"a":1}  /-->', '<!--\twp:p\t-->',
    '<!-- \fwp:p\f/-->', '<!-- wp:p {"a":[1,{"b":null}],"c":1.5e3} -->', '<!-- wp:p {"a":"-->"} -->',
    '<div><!-- wp:image /--></div>', '<!-- wp:freeform -->', '<!-- wp:core/freeform /-->', '\n\n',
    '<!-- wp:p {"x":"y"}\n/-->', '<!-- wp:p {"x":"y"}/ -->', '<!-- wp:p  {"a" : 1 } -->',
]
ENDINGS = ['', '', '', '<!', '<!-', '<', '<!--', '<!-- ', '<!-- w', '<!-- wp', '<!-- wp:', '<!-- wp:p', '<!-- wp:p ',
           '<!-- wp:p {"a":1}', '<!-- wp:core/', '<!-- /', '<!-- /wp:p', '<!-- wp:p {"a":1} /--', '<!-- wp:p -']
QUERY_TYPES = [None, None, 'paragraph', 'core/paragraph', 'group', 'freeform', 'core/freeform', 'image', '*', 'my-plugin/block-1', 'p']

JSON_SAMPLES = [
    '{}', '{"a":1}', '{"a":-0}', '{"a":-0.0}', '{"a":1e2}', '{"a":1E-2}', '{"a":12345678901234567890}', '{"a":-9223372036854775808}',
    '{"a":9223372036854775807}', '{"a":9223372036854775808}', '{"a":0.1}', '{"a":1.0}', '{"a":01}', '{"a":1.}', '{"a":.5}', '{"a":+1}',
    '{"a":true,"b":false,"c":null}', '{"a":True}', '{"a":NULL}', '{"a":"x\\ny"}', '{"a":"\\/\\\\\\"\\b\\f\\n\\r\\t"}',
    '{"a":"\\u0041\\u00e9\\u20ac\\ud83d\\ude00"}', '{"a":"\\ud83d"}', '{"a":"\\ude00"}', '{"a":"\\ud83d\\u0041"}', '{"a":"\\u0000"}',
    '{"a":"\\x"}', '{"a":"\\u12"}', '{"a":"\\u12g4"}', '{"a":"tab\there"}', '{"a":"nl\nhere"}', '{"a":"\x01"}', '{"a":"\x7f"}',
    '{"a":"\xff"}', '{"a":"\xc3"}', '{"a":"\xe0\x80\x80"}', '{"a":"\xed\xa0\x80"}', '{"a":"\xf4\x90\x80\x80"}', '{"a":"\xc3\xa9"}',
    '{"a":"\xf0\x9f\x98\x80"}', '{"a":"\xe2\x82"}', '{"a":[1,2,3]}', '{"a":[]}', '{"a":{}}', '{"a":[1,]}', '{"a":1,}', '{,}', '{"a"}',
    '{"a":1 "b":2}', '{"a":1,"a":2}', '{"1":"x","01":"y","-5":"z"}', '{"":1}', '{"a":1} ', '{"a":1}x', '{ "a" : [ 1 , 2 ] }',
    '{"a":"\\u0000b"}', '{"\\u0000":1}', '{"a":[' + '[' * 600 + ']' * 600 + ']}', '{"a":' + '[' * 509 + ']' * 509 + '}',
    '{"a":' + '[' * 510 + ']' * 510 + '}', '{"a":' + '[' * 511 + ']' * 511 + '}', "{'a':1}", '{"a":1}}', '{{}}', '{"a":-}',
    '{"a":1e}', '{"a":1e+}', '{"a":-01}', '{"a":Infinity}', '{"a":NaN}', '{"a":1.7976931348623157e309}', '{"a":4.9e-325}',
    '{"a":"\\uD83D\\uDE00"}', '{"a":"\\u00E9"}', '{"a":"é"}', '{"a":\n1}', '{"a":\r\n1\t}', '{"a":\x0c1}',
]


def _hex(text):
    return text.encode('latin-1' if any(0x80 <= ord(c) <= 0xff for c in text) and all(ord(c) <= 0xff for c in text) else 'utf-8').hex()


def programs_for(function):
    rng = random.Random(f'block-processor-{function}')
    out = []
    count = COUNTS[function]
    if function == 'WP_Block_Processor::next_token':
        while len(out) < count:
            doc = ''.join(rng.choice(FRAGMENTS) for _ in range(rng.randrange(0, 9))) + rng.choice(ENDINGS)
            mode = rng.choice(['token', 'token', 'delimiter', 'block'])
            plan = {}
            if rng.random() < 0.4:
                plan = {str(rng.randrange(0, 6)): 'extract'}
            out.append({'doc': _hex(doc), 'mode': mode, 'arg': rng.choice(QUERY_TYPES) if mode != 'token' else None,
                        'plan': plan})
    elif function == 'WP_Block_Processor::allocate_and_return_parsed_attributes':
        for sample in JSON_SAMPLES:
            for closer in (' -->', ' /-->'):
                out.append({'doc': _hex('<!-- wp:p ' + sample + closer)})
        while len(out) < count:
            a, b = rng.sample(JSON_SAMPLES, 2)
            if a.startswith('{') and b.startswith('{') and len(a) < 200 and len(b) < 200:
                merged = '{"x":' + a + ',"y":' + b + '}'
                out.append({'doc': _hex('<!-- wp:p ' + merged + rng.choice([' -->', ' /-->']))})
    elif function == 'WP_Block_Processor::are_equal_block_types':
        names = ['paragraph', 'core/paragraph', 'core/group', 'group', 'my/block', 'my/paragraph', 'core/', '/x', 'x/', '',
                 'core/core/p', 'a', 'core/a', 'xcore/paragraphx', 'pa', 'core/pa']
        while len(out) < count:
            a = rng.choice(names) + rng.choice(['', 'zz', '/'])
            b = rng.choice(names)
            a_at = rng.randrange(0, len(a) + 1)
            a_length = rng.randrange(0, len(a) - a_at + 1)
            b_at = rng.randrange(0, min(2, len(b)) + 1) if b else 0
            b_at = min(b_at, len(b))
            b_length = len(b) - b_at if rng.random() < 0.7 else rng.randrange(0, len(b) - b_at + 1)
            out.append({'a': a.encode().hex(), 'a_at': a_at, 'a_length': a_length, 'b': b.encode().hex(), 'b_at': b_at, 'b_length': b_length})
    else:
        for t in ['paragraph', 'core/paragraph', '', '/', 'a/b/c', 'Core', 'x/', '/x', 'core/', 'é', 'my-plugin/block-1',
                  'freeform', '#html', 'core', 'wp:p', 'a b'] * 2:
            out.append({'type': t.encode().hex()})
    return out[:count]
