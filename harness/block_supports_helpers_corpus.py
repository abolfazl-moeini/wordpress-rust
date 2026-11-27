"""Golden inputs for wp-includes/block-supports/ registration and helper functions."""
import random

NAME = 'wp_register_alignment_support'
COUNTS = {NAME: 340}
GOLDENS = {NAME: ('wp-includes/block-supports/align.php', 340)}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def conv(v):
    if isinstance(v, str):
        return hx(v)
    if isinstance(v, dict):
        return {'array': [[conv(k), conv(x)] for k, x in v.items()]}
    if isinstance(v, list):
        return {'array': [[i, conv(x)] for i, x in enumerate(v)]}
    return v


REGISTER_FNS = [
    'wp_register_alignment_support',
    'wp_register_anchor_support',
    'wp_register_aria_label_support',
    'wp_register_background_support',
    'wp_register_border_support',
    'wp_register_colors_support',
    'wp_register_custom_classname_support',
    'wp_register_custom_css_support',
    'wp_register_dimensions_support',
    'wp_register_layout_support',
    'wp_register_position_support',
    'wp_register_shadow_support',
    'wp_register_spacing_support',
    'wp_register_typography_support',
]

SUPPORTS_POOL = [
    {},
    {'align': True},
    {'align': False},
    {'align': ['wide', 'full']},
    {'anchor': True},
    {'anchor': False},
    {'anchor': None},
    {'ariaLabel': True},
    {'ariaLabel': False},
    {'background': True},
    {'background': {'backgroundImage': True}},
    {'background': False},
    {'__experimentalBorder': True},
    {'__experimentalBorder': False},
    {'__experimentalBorder': {'color': True, 'width': True}},
    {'__experimentalBorder': {'color': False, 'radius': True}},
    {'color': True},
    {'color': False},
    {'color': {}},
    {'color': {'text': False, 'background': False}},
    {'color': {'text': False, 'gradients': True}},
    {'color': {'link': True, 'text': False, 'background': False}},
    {'color': {'button': True, 'text': False, 'background': False}},
    {'color': {'heading': True, 'text': False, 'background': False}},
    {'color': {'text': None, 'background': False}},
    {'customClassName': False},
    {'customClassName': True},
    {'customCSS': False},
    {'customCSS': True},
    {'dimensions': True},
    {'dimensions': {'minHeight': True}},
    {'dimensions': False},
    {'layout': True},
    {'__experimentalLayout': True},
    {'layout': False, '__experimentalLayout': {'allowSwitching': True}},
    {'position': True},
    {'position': {'sticky': True}},
    {'position': False},
    {'shadow': True},
    {'shadow': False},
    {'shadow': {'__experimentalSkipSerialization': True}},
    {'spacing': True},
    {'spacing': {'margin': True, 'padding': True}},
    {'spacing': False},
    {'typography': True},
    {'typography': False},
    {'typography': {'fontSize': True}},
    {'typography': {'__experimentalFontFamily': True}},
    {'typography': {'lineHeight': True, 'textAlign': True}},
    {'typography': {'fontSize': False, 'textIndent': True, '__experimentalWritingMode': True}},
]

ATTRS_POOL = [
    None,
    {},
    {'existing': {'type': 'string'}},
    {'style': {'type': 'custom'}},
    {'align': {'type': 'custom'}},
    {'anchor': {'type': 'custom'}},
    {'ariaLabel': {'type': 'custom'}},
    {'borderColor': {'type': 'custom'}},
    {'backgroundColor': {'type': 'custom'}, 'textColor': {'type': 'custom'}},
    {'className': {'type': 'custom'}},
    {'layout': {'type': 'custom'}},
    {'shadow': {'type': 'custom'}, 'style': {'type': 'custom'}},
    {'fontSize': {'type': 'custom'}, 'fontFamily': {'type': 'custom'}},
]

STRIP_CSS_INPUTS = [
    'Plain text without blocks',
    '<!-- wp:paragraph --><p>Hi</p><!-- /wp:paragraph -->',
    '<!-- wp:paragraph {"style":{"css":"& { color: red; }"}} --><p>Hi</p><!-- /wp:paragraph -->',
    '<!-- wp:paragraph {"style":{"css":"& { color: red; }","color":{"text":"#fff"}}} --><p>Hi</p><!-- /wp:paragraph -->',
    '<!-- wp:spacer {"height":"20px","style":{"css":"& { margin: 0; }"}} /-->',
    '<!-- wp:spacer {"style":{"css":"& { margin: 0; }"}} /-->',
    '<!-- wp:group {"style":{"css":"& { color: \\"red\\"; }"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"css":"& { padding: 1px; }"}} --><p>A</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
    r'<!-- wp:paragraph {\"style\":{\"css\":\"& { color: red; }\"}} --><p>It\'s slashed</p><!-- /wp:paragraph -->',
    r'<!-- wp:paragraph {\"align\":\"wide\"} --><p>It\'s untouched</p><!-- /wp:paragraph -->',
]

GAP_VALUES = [
    '10px',
    '1.5rem',
    '0',
    '',
    None,
    False,
    True,
    0,
    12,
    'var(--wp--preset--spacing--40)',
    '10px /* comment */',
    '10px\\20',
    '10px & 20px',
    '10px=20px',
    '10px}',
    'calc(10px)',
    {'top': '10px', 'left': '20px'},
    {'top': '10px', 'left': 'calc(10px)', 'right': None, 'bottom': ['nested']},
    {'top': '0', 'left': '', 'right': 'a/*b', 'bottom': 5},
]

GROUP_HTMLS = [
    '<div class="wp-block-group"><p>Hello</p></div>',
    '<div class="wp-block-group is-layout-flow wp-block-group-is-layout-flow"><p>Hello</p></div>',
    '<div class="wp-block-group"><div class="wp-block-group__inner-container"><p>Already</p></div></div>',
    '<section class="wp-block-group is-layout-constrained"><p>Sec</p></section>',
    '  <article class="wp-block-group custom is-layout-flow">\n<p>Multi\nline</p>\n</article>  ',
    '<div class="not-a-group"><p>No</p></div>',
]

IMAGE_HTMLS = [
    '<figure class="wp-block-image alignleft"><img src="a.jpg"/></figure>',
    '<figure class="wp-block-image aligncenter size-large"><img src="a.jpg"/></figure>',
    '<figure class="wp-block-image alignright hires"><img src="a.jpg"/></figure>',
    '<figure class="wp-block-image"><img src="a.jpg"/></figure>',
    '<div class="wp-block-image alignleft"><img src="a.jpg"/></div>',
    '<figure class="other alignleft"><img src="a.jpg"/></figure>',
]

SHADOW_VALS = [
    None,
    '',
    '6px 6px 9px rgba(0, 0, 0, 0.2)',
    'var:preset|shadow|natural',
    'var:preset|shadow|deepShadow',
    'var:preset|shadow|',
    'var:preset|color|red',
    '<b>bad</b> 1px 1px black',
    'url(javascript:alert(1))',
    'inset 0 0 10px #000',
]


def programs_for(name):
    rng = random.Random(f'block-supports-helpers:{name}:v1')
    out = []

    # 1. Exact deterministic coverage for wp_get_elements_class_name (1 case, 5 calls -> 1..5)
    out.append({'fn': 'wp_get_elements_class_name', 'count': 5, 'args': conv([])})
    # 2. Exact deterministic coverage for wp_get_layout_definitions
    out.append({'fn': 'wp_get_layout_definitions', 'args': conv([])})

    # 3. Remaining 338 cases distributed across all 26 other functions
    other_fns = REGISTER_FNS + [
        'wp_mark_auto_generate_control_attributes',
        'wp_strip_custom_css_from_blocks',
        'wp_custom_css_kses_init_filters',
        'wp_custom_css_remove_filters',
        'wp_custom_css_kses_init',
        'wp_custom_css_force_filtered_html_on_import_filter',
        'wp_sanitize_block_gap_value',
        'wp_get_block_style_variation_name_from_registered_style',
        'wp_get_layout_container_values',
        'wp_restore_group_inner_container',
        'wp_restore_image_outer_container',
        'wp_apply_shadow_support',
    ]

    while len(out) < COUNTS[name]:
        fn = rng.choice(other_fns)
        if fn in REGISTER_FNS:
            out.append({
                'fn': fn,
                'supports': conv(rng.choice(SUPPORTS_POOL)),
                'attributes': conv(rng.choice(ATTRS_POOL)),
                'args': conv([]),
            })
        elif fn == 'wp_mark_auto_generate_control_attributes':
            auto_sup = rng.choice([{}, {'autoRegister': True}, {'autoRegister': False}])
            attrs = rng.choice([
                None,
                {},
                {
                    'title': {'type': 'string'},
                    'count': {'type': 'integer'},
                    'ratio': {'type': 'number'},
                    'enabled': {'type': 'boolean'},
                    'items': {'type': 'array'},
                    'meta': {'type': 'object'},
                    'html': {'type': 'string', 'source': 'html'},
                    'localVal': {'type': 'string', 'role': 'local'},
                    'otherRole': {'type': 'string', 'role': 'content'},
                    'noType': {'default': 'x'},
                },
            ])
            a = {'supports': auto_sup}
            if attrs is not None:
                a['attributes'] = attrs
            out.append({'fn': fn, 'args': conv([a])})
        elif fn == 'wp_strip_custom_css_from_blocks':
            out.append({'fn': fn, 'args': conv([rng.choice(STRIP_CSS_INPUTS)])})
        elif fn in ('wp_custom_css_kses_init_filters', 'wp_custom_css_remove_filters'):
            out.append({'fn': fn, 'pre_init': rng.random() < 0.5, 'args': conv([])})
        elif fn == 'wp_custom_css_kses_init':
            out.append({
                'fn': fn,
                'pre_init': rng.random() < 0.5,
                'can_edit_css': rng.random() < 0.5,
                'args': conv([]),
            })
        elif fn == 'wp_custom_css_force_filtered_html_on_import_filter':
            out.append({
                'fn': fn,
                'pre_init': rng.random() < 0.5,
                'args': conv([rng.choice([True, False, 0, 1, '', 'yes', None])]),
            })
        elif fn == 'wp_sanitize_block_gap_value':
            out.append({'fn': fn, 'args': conv([rng.choice(GAP_VALUES)])})
        elif fn == 'wp_get_block_style_variation_name_from_registered_style':
            cls = rng.choice([
                '',
                '0',
                'wp-block-group',
                'is-style-default',
                'wp-block-group is-style-dark',
                'is-style-unknown is-style-light',
                'is-style-default is-style-accent',
                'foo is-style-outline bar',
            ])
            reg = rng.choice([
                [],
                [{'name': 'dark'}, {'name': 'light'}],
                [{'name': 'accent'}, {'name': ''}, {'label': 'NoName'}],
                [{'name': 'outline'}, {'name': 'default'}],
            ])
            out.append({'fn': fn, 'args': conv([cls, reg])})
        elif fn == 'wp_get_layout_container_values':
            layout = rng.choice([
                None,
                'not-array',
                {},
                {'type': 'flex', 'selfStretch': 'fill', 'flexSize': '200px', 'justifyContent': 'left'},
                {'type': 'grid', 'columnStart': 1, 'columnSpan': 2, 'rowStart': 1, 'rowSpan': 3, 'columnCount': 4},
                {'selfStretch': 'fixed', 'columnSpan': 2},
            ])
            out.append({'fn': fn, 'args': conv([layout])})
        elif fn == 'wp_restore_group_inner_container':
            html = rng.choice(GROUP_HTMLS)
            block = rng.choice([
                {'attrs': {}},
                {'attrs': {'tagName': 'section'}},
                {'attrs': {'tagName': 'article'}},
                {'attrs': {'layout': {'type': 'flex'}}},
                {'attrs': {'layout': {'type': 'grid'}}},
                {'attrs': {'layout': {'type': 'constrained'}}},
            ])
            out.append({
                'fn': fn,
                'has_theme_json': rng.random() < 0.25,
                'args': conv([html, block]),
            })
        elif fn == 'wp_restore_image_outer_container':
            html = rng.choice(IMAGE_HTMLS)
            block = rng.choice([
                {'attrs': {}},
                {'attrs': {'className': 'hires'}},
                {'attrs': {'className': 'hires size-large'}},
                {'attrs': {'className': 123}},
            ])
            out.append({
                'fn': fn,
                'has_theme_json': rng.random() < 0.25,
                'args': conv([html, block]),
            })
        elif fn == 'wp_apply_shadow_support':
            sup = rng.choice([
                {},
                {'shadow': True},
                {'shadow': False},
                {'shadow': {'__experimentalSkipSerialization': True}},
                {'shadow': {'__experimentalSkipSerialization': False}},
            ])
            sval = rng.choice(SHADOW_VALS)
            battrs = {} if sval is None else {'style': {'shadow': sval}}
            out.append({
                'fn': fn,
                'supports': conv(sup),
                'block_attributes': conv(battrs),
                'args': conv([]),
            })
    return out
