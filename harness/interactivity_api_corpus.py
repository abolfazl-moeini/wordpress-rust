"""Golden inputs for WP_Interactivity_API: operation programs on a fresh instance."""
import random

COUNTS = {'WP_Interactivity_API::process_directives': 320, 'WP_Interactivity_API::state': 240}
GOLDENS = {n: ('wp-includes/interactivity-api/class-wp-interactivity-api.php', c) for n, c in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def conv(v):
    if isinstance(v, str):
        return hx(v)
    if isinstance(v, dict):
        if len(v) == 1 and ('array' in v or 'hex' in v or 'closure' in v):
            return v
        return arr(list(v.items()))
    if isinstance(v, list):
        return arr(list(enumerate(v)))
    return v


def arr(pairs):
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def closure(**spec):
    return {'closure': {k: conv(v) if k in ('ns', 'returns') else v for k, v in spec.items()}}


STATE = {
    'myplugin': {
        'text': 'Hello <b>&amp;', 'num': 42, 'float': 1.5, 'flag': True, 'off': False, 'nothing': None,
        'list': ['a', 'b', 'c'], 'items': [{'name': 'x', 'id': 1}, {'name': 'y', 'id': 2}], 'nested': {'deep': {'v': 'dv'}},
        'empty': '', 'zero': 0, 'color': 'red', 'width': '10px', 'url': 'https://x.test/?a=1&b=2',
        'closureStr': closure(returns='cs'), 'closureThrow': closure(throws=True),
        'ctxCall': closure(call='get_context', ns='myplugin'), 'nsCall': closure(call='state', ns='myplugin'),
        'elemCall': closure(call='get_element'), 'closureList': closure(returns=['p', 'q']),
    },
    'other': {'v': 'ov', 'flag': False},
}

FRAGMENTS = [
    '<p data-wp-text="state.text">old</p>', '<p data-wp-text="state.num"></p>', '<p data-wp-text="state.float">x</p>',
    '<p data-wp-text="state.list">keep</p>', '<span data-wp-text="!state.flag">x</span>', '<i data-wp-text="state.list.length"></i>',
    '<p data-wp-text="other::state.v"></p>', '<p data-wp-text="state.missing.path">gone</p>', '<p data-wp-text="state.nested.deep.v"></p>',
    '<p data-wp-text="state.items.0.name"></p>', '<p data-wp-text="state.text.length"></p>', '<p data-wp-text="state.nothing">n</p>',
    '<a data-wp-bind--href="state.url" href="old">l</a>', '<input data-wp-bind--disabled="state.flag" data-wp-bind--hidden="state.off">',
    '<div data-wp-bind--aria-hidden="state.flag" data-wp-bind--data-x="state.off" data-wp-bind--aria-label="state.text"></div>',
    '<input data-wp-bind--value="state.num" data-wp-bind--size="state.float">', '<button data-wp-bind--onclick="state.text">b</button>',
    '<div data-wp-bind--title="state.list" title="t"></div>', '<object data-wp-bind--data="state.url" data-wp-bind--class="state.color" data-wp-bind--type="state.text"></object>',
    '<div data-wp-bind--title="state.nothing" title="stay"></div>', '<img data-wp-bind--src="state.url" data-wp-bind--alt="state.empty" alt="a">',
    '<div class="a" data-wp-class--b="state.flag" data-wp-class--a="state.off" data-wp-class--c--u1="state.flag"></div>',
    '<div data-wp-class--x="state.nothing" data-wp-class--y="state.zero" data-wp-class--z="!state.zero"></div>',
    '<div style="color:blue" data-wp-style--color="state.color" data-wp-style--width="state.width"></div>',
    '<div style="margin:0; padding : 1px;" data-wp-style--margin="state.nothing" data-wp-style--top="state.num"></div>',
    '<div style="background:url(http://x/y.png);a:b" data-wp-style--a="state.color"></div>',
    '<div data-wp-context=\'{"val":"cv"}\'><p data-wp-text="context.val"></p></div>',
    '<div data-wp-context=\'other::{"v":"cx"}\'><p data-wp-text="other::context.v"></p><p data-wp-text="context.v"></p></div>',
    '<div data-wp-context=\'{"a":1,"b":{"c":2}}\'><div data-wp-context=\'{"b":{"d":3}}\'><p data-wp-text="context.b.c"></p><p data-wp-text="context.b.d"></p></div><p data-wp-text="context.b.d">z</p></div>',
    '<div data-wp-context="not json"><p data-wp-text="context.x">q</p></div>',
    '<ul><template data-wp-each="state.items"><li data-wp-text="context.item.name"></li></template></ul>',
    '<ul><template data-wp-each--thing-here="state.list"><li data-wp-text="context.thingHere"></li></template></ul>',
    '<ul><template data-wp-each="state.nothing"><li>x</li></template></ul>',
    '<ul><template data-wp-each="state.list"><li data-wp-text="context.item"></li><li>2</li></template></ul>',
    '<ul><template data-wp-each="state.list">text only</template></ul>',
    '<p data-wp-text="state.closureStr"></p>', '<p data-wp-text="state.closureThrow">t</p>', '<p data-wp-text="state.ctxCall">c</p>',
    '<div data-wp-context=\'{"k":"v"}\'><p data-wp-text="state.ctxCall.k"></p></div>', '<p data-wp-text="state.nsCall.text"></p>',
    '<p data-wp-text="state.elemCall.attributes.id" id="the-id"></p>', '<p data-wp-text="state.closureList">l</p>',
    '<svg data-wp-text="state.text"><path data-wp-text="state.num"/></svg><p data-wp-text="state.num"></p>', '<math data-wp-bind--x="state.text"></math>',
    '<p data-wp-text="state.text" data-wp-bind--title="state.text" data-wp-class--k="state.flag" data-wp-style--color="state.color">m</p>',
    '<p data-wp-text="">e</p>', '<p data-wp-text>b</p>', '<p data-wp-text="state.">d</p>', '<p data-wp-text--x="state.text">s</p>',
    '<p data-wp-text="myplugin::state.text">ns</p>', '<p data-wp-bind--="state.text">e</p>', '<p data-wp-bind---x="state.text">e</p>',
    '<p data-wp-class--a---u="state.flag" data-wp-class--a---v="state.off">u</p>', '<br data-wp-bind--hidden="state.flag"><p data-wp-text="state.num"></p>',
    '<div data-wp-text="state.text"><span>inner</span></div>', '<textarea data-wp-text="state.text">x</textarea>',
]
WRAPPERS = [
    ('<div data-wp-interactive="myplugin">', '</div>'), ('<div data-wp-interactive=\'{"namespace":"myplugin"}\'>', '</div>'),
    ('<div data-wp-interactive="">', '</div>'), ('<section>', '</section>'), ('<div data-wp-interactive="bad ns!">', '</div>'),
    ('<div data-wp-interactive="other"><div data-wp-interactive="myplugin">', '</div></div>'), ('<div data-wp-interactive>', '</div>'),
    ('<div data-wp-interactive="myplugin">', ''), ('', '</div>'), ('<div data-wp-interactive="myplugin">', '</div>'),
    ('<div data-wp-interactive="myplugin">', '</div>'), ('<div data-wp-interactive="myplugin">', '</div>'),
]


def process_program(rng):
    ops = [{'op': 'state', 'ns': hx('myplugin'), 'state': conv(STATE['myplugin'])}, {'op': 'state', 'ns': hx('other'), 'state': conv(STATE['other'])}]
    if rng.random() < 0.2:
        ops.append({'op': 'config', 'ns': hx('myplugin'), 'config': conv({'c': 1})})
    for _ in range(rng.randrange(1, 3)):
        before, after = rng.choice(WRAPPERS)
        frags = ''.join(rng.choice(FRAGMENTS) for _ in range(rng.randrange(1, 4)))
        ops.append({'op': 'process', 'html': hx(before + frags + after)})
    ops.append({'op': 'dump'})
    if rng.random() < 0.3:
        ops.append({'op': 'get_context', 'ns': None})
        ops.append({'op': 'get_element'})
    return ops


NAMES = ['data-wp-text', 'data-wp-bind--href', 'data-wp-class--a--b', 'data-wp-style--color---uid', 'data-wp-on--click', 'data-wp-each--my-item',
         'data-wp-bind--', 'data-wp-bind---x', 'data-wp-x--y--z', 'data-wp-x----id', 'data-wp-x---id', 'data-wp-a--b---c', 'data-wp-a--b---c-d', 'data-wp-bad name', 'data-wp-', 'data-wp-text_1',
         'data-wp-a--b---', 'data-wp-a--', 'data-wp-a---', 'data-wp-a-b--c-d---e-f', 'data-wp-ünï']
VALUES = ['state.x', 'ns::state.x', 'ns/sub::{"a":1}', '{"a":[1,2]}', 'null', '', '0', 'true', '[1,2', 'a::', '::x', 'a b::c', '"str"', '12', 'ns::null', 'x::y::z', 'a-b/c_d::val']
STYLES = [('color:red', 'color', 'blue'), ('a:b;c:d', 'c', 'x'), ('a:b;c:d', 'e', 'x'), ('', 'p', '1px'), ('  a : b ; ', 'a', ''), ('a:b', 'a', 0), ('x:url(http://y)', 'x', 'z;'), (';;', 'k', ' v '), ('a', 'a', 'v'), ('a:b:c;d:e', 'd', None)]
ATTRS = ['aria-label', 'data-foo', 'data-wp-x', 'class', 'ID', 'onclick', 'href', 'Style', 'tabindex', 'ARIA-x', 'data-', 'title']


def state_program(rng):
    ops = []
    for _ in range(rng.randrange(2, 8)):
        kind = rng.choice(['state', 'state', 'config', 'get_context', 'get_element', 'router_data', 'module_data', 'client_nav', 'attrs',
                           'data_wp_context', 'router_markup', 'router_styles', 'private', 'private', 'private', 'dump', 'add_hooks'])
        ns = rng.choice([None, '', 'a', 'a', 'b/c', '0'])
        if kind == 'state':
            st = rng.choice([None, {}, {'x': 1}, {'x': {'y': 2}, 'l': [1, 2]}, {'x': {'z': 3}}, {'l': {'1': 'b'}}])
            ops.append({'op': kind, 'ns': None if ns is None else hx(ns), 'state': None if st is None else conv(st)})
        elif kind == 'config':
            ops.append({'op': kind, 'ns': hx(ns or 'a'), 'config': conv(rng.choice([{}, {'c': 1}, {'c': {'d': 2}}, {'c': {'e': 3}, 'f': [1]}]))})
        elif kind in ('get_context', 'get_element'):
            ops.append({'op': kind, 'ns': None if ns is None else hx(ns)} if kind == 'get_context' else {'op': kind})
        elif kind in ('router_data', 'module_data'):
            ops.append({'op': kind, 'data': conv(rng.choice([{}, {'i18n': {'x': 'y'}}, {'other': 1}]))})
        elif kind == 'client_nav':
            ops.append({'op': kind, 'id': hx(rng.choice(['m1', 'm2', 'm1']))})
        elif kind == 'attrs':
            ops.append({'op': kind, 'attributes': conv(rng.choice([
                {'type': 'module', 'id': 'm1-js-module'}, {'type': 'module', 'id': 'm2'}, {'type': 'text/javascript', 'id': 'm1-js-module'},
                {'type': 'module'}, {'id': 'm1'}, {'type': 'module', 'id': 'm1-js-module-js-module'}, {'type': None, 'id': 'm1'}]))})
        elif kind == 'data_wp_context':
            ops.append({'op': kind, 'context': conv(rng.choice([{}, {'a': 1}, {'t': '<b>"x"&\'y\''}, {'n': {'m': [1, 2]}}])), 'ns': hx(rng.choice(['', 'my/ns', '0']))})
        elif kind in ('router_markup', 'router_styles', 'dump', 'add_hooks'):
            ops.append({'op': kind})
        else:
            which = rng.choice(['parse_directive_name', 'extract_directive_value', 'kebab_to_camel_case', 'merge_style_property', 'is_bindable_object_attribute'])
            if which == 'parse_directive_name':
                args = [hx(rng.choice(NAMES))]
            elif which == 'extract_directive_value':
                dv = rng.choice(VALUES + [True, False, None])
                args = [hx(dv) if isinstance(dv, str) else dv, rng.choice([None, hx('def'), hx('d/e')])]
            elif which == 'kebab_to_camel_case':
                args = [hx(rng.choice(['my-item', 'a', '', 'a-b-c-', 'A-B', 'a--b', '-a', 'a-1', 'thing-here-', 'Ünï-x', 'a-B']))]
            elif which == 'merge_style_property':
                a, b, c = rng.choice(STYLES)
                args = [hx(a), hx(b), hx(c) if isinstance(c, str) else c]
            else:
                args = [hx(rng.choice(ATTRS))]
            ops.append({'op': 'private', 'name': which, 'args': args})
    return ops


def programs_for(name):
    if name == 'WP_Interactivity_API::state':
        rng = random.Random(f'interactivity-api:{name}:v1')
        return [{'ops': state_program(rng)} for _ in range(COUNTS[name])]
    rng = random.Random(f'interactivity-api:{name}:v1')
    return [{'ops': process_program(rng)} for _ in range(COUNTS[name])]
