"""Golden inputs for block-supports/states.php, block-editor.php, core block helpers, and WP_Theme::__wakeup."""
import random

NAME = 'wp_normalize_state_preset_vars'
COUNTS = {NAME: 300}
GOLDENS = {NAME: ('wp-includes/block-supports/states.php', 300)}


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


PRESET_VALUES = [
    'var:preset|color|contrast',
    'var:preset|font-size|large',
    'var:preset|spacing|40',
    'var:custom|foo|bar',
    '#ff0000',
    '',
    None,
    12,
    True,
    {'color': {'text': 'var:preset|color|base', 'background': '#fff'}, 'spacing': {'padding': {'top': 'var:preset|spacing|20'}}},
    ['var:preset|color|accent', '10px', {'nested': 'var:preset|shadow|natural'}],
]

BORDER_DECLS = [
    'not-array',
    {},
    {'border-color': '#000'},
    {'border-width': '2px'},
    {'border-color': '#000', 'border-style': 'dashed'},
    {'border-color': '', 'border-width': ''},
    {'border-top-color': 'red', 'border-bottom-width': '1px'},
    {'border-top-color': 'red', 'border-style': 'dotted'},
    {'border-left-color': 'blue', 'border-left-style': 'double', 'border-right-width': '3px'},
]

BG_DECLS = [
    'not-array',
    {},
    {'background-color': '#fff'},
    {'background-color': ''},
    {'background-color': '#fff', 'background': 'linear-gradient(red, blue)'},
    {'background-color': '#fff', 'background-image': 'url(a.png)'},
    {'background-color': '#fff', 'background': '', 'background-image': ''},
    {'color': '#000'},
]

DIM_STYLES = [
    'not-array',
    {},
    {'dimensions': {}},
    {'dimensions': {'aspectRatio': '16/9'}},
    {'dimensions': {'aspectRatio': 'auto'}},
    {'dimensions': {'aspectRatio': ' AUTO '}},
    {'dimensions': {'aspectRatio': ''}},
    {'dimensions': {'aspectRatio': '1', 'minHeight': '100px'}},
    {'dimensions': {'minHeight': '200px'}},
    {'dimensions': {'height': '50vh'}},
    {'dimensions': {'minHeight': '  ', 'height': ''}},
    {'dimensions': {'height': 100}},
    {'color': {'text': '#000'}, 'dimensions': {'height': '10px'}},
]

SELECTORS_POOL = [
    None,
    '',
    '   ',
    '.wp-block-group',
    '.wp-block-button, .wp-block-buttons',
    'a:where(:not(.wp-element-button))',
    'h1',
    '.wp-block-post-content :where(p, div)',
]


def programs_for(name):
    rng = random.Random(f'block-states-editor:{name}:v1')
    out = []

    fns = [
        'wp_normalize_state_preset_vars',
        'wp_normalize_state_style_for_css_output',
        'wp_get_state_declarations_with_fallback_border_styles',
        'wp_get_state_declarations_with_background_resets',
        'wp_get_state_style_with_fallback_dimension_styles',
        'wp_add_state_style_group',
        'wp_get_state_style_groups',
        'wp_get_root_state_style',
        'wp_get_block_state_element_selectors',
        'get_default_block_categories',
        'get_block_categories',
        'get_allowed_block_types',
        'get_legacy_widget_block_editor_settings',
        'wp_get_first_block',
        'wp_initialize_site_preview_hooks',
        'block_core_archives_build_dropdown_script',
        'build_dropdown_script_block_core_categories',
        'comments_block_form_defaults',
        'block_core_navigation_block_contains_core_navigation',
        'block_core_navigation_link_build_css_font_sizes',
        'note_sidebar_being_rendered',
        'discard_sidebar_being_rendered',
        'WP_Theme::__wakeup',
    ]

    # Reserve last case for wp_initialize_site_preview_hooks defining IFRAME_REQUEST=true
    while len(out) < COUNTS[name] - 1:
        fn = rng.choice(fns)
        if fn == 'wp_normalize_state_preset_vars':
            out.append({'fn': fn, 'args': conv([rng.choice(PRESET_VALUES)])})
        elif fn == 'wp_normalize_state_style_for_css_output':
            st = rng.choice([
                {'layout': {'type': 'flex'}, 'color': {'text': 'var:preset|color|contrast'}},
                {'color': {'background': 'var:preset|color|base'}},
                {'layout': {'type': 'grid'}},
                {},
            ])
            out.append({'fn': fn, 'args': conv([st])})
        elif fn == 'wp_get_state_declarations_with_fallback_border_styles':
            out.append({'fn': fn, 'args': conv([rng.choice(BORDER_DECLS)])})
        elif fn == 'wp_get_state_declarations_with_background_resets':
            out.append({'fn': fn, 'args': conv([rng.choice(BG_DECLS)])})
        elif fn == 'wp_get_state_style_with_fallback_dimension_styles':
            out.append({'fn': fn, 'args': conv([rng.choice(DIM_STYLES)])})
        elif fn == 'wp_add_state_style_group':
            groups = rng.choice([
                {},
                {'.wp-block-foo': {'selector': '.wp-block-foo', 'style': {'color': {'text': 'red'}}}},
                {'': {'selector': None, 'style': {'spacing': {'padding': '10px'}}}},
            ])
            sel = rng.choice([None, '.wp-block-foo', '.wp-block-bar', ''])
            st = rng.choice([{'color': {'background': 'blue'}}, {'border': {'width': '1px'}}])
            out.append({'fn': fn, 'args': conv([groups, sel, st])})
        elif fn == 'wp_get_state_style_groups':
            st = rng.choice([
                {'color': {'text': '#000', 'background': '#fff'}, 'border': {'radius': '4px', 'color': 'red'}},
                {'typography': {'fontSize': '18px'}, 'spacing': {'margin': '0'}},
                {},
            ])
            bs = rng.choice([
                {},
                {'root': '.wp-block-box'},
                {'root': '.wp-block-box', 'color': '.wp-block-box__inner', 'border': {'root': '.wp-block-box__border', 'radius': '.wp-block-box__img'}},
                {'typography': {'fontSize': '.wp-block-box__text'}},
            ])
            out.append({'fn': fn, 'args': conv([st, bs])})
        elif fn == 'wp_get_root_state_style':
            st = rng.choice([
                'not-array',
                {'color': {'text': 'red'}, ':hover': {'color': {'text': 'blue'}}, '@mobile': {'spacing': {}}},
                {'a': 1, 'b': 2},
            ])
            nk = rng.choice([[], [':hover'], [':hover', '@mobile'], ['missing']])
            out.append({'fn': fn, 'args': conv([st, nk])})
        elif fn == 'wp_get_block_state_element_selectors':
            out.append({'fn': fn, 'args': conv([rng.choice(SELECTORS_POOL)])})
        elif fn == 'get_default_block_categories':
            out.append({'fn': fn, 'args': conv([])})
        elif fn == 'get_block_categories':
            out.append({
                'fn': fn,
                'filter_all': rng.random() < 0.5,
                'filter_old': rng.random() < 0.5,
                'has_post': rng.random() < 0.5,
                'args': conv([]),
            })
        elif fn == 'get_allowed_block_types':
            out.append({
                'fn': fn,
                'filter_all': rng.random() < 0.5,
                'filter_old': rng.random() < 0.5,
                'has_post': rng.random() < 0.5,
                'args': conv([]),
            })
        elif fn == 'get_legacy_widget_block_editor_settings':
            out.append({'fn': fn, 'filter': rng.random() < 0.5, 'args': conv([])})
        elif fn == 'wp_get_first_block':
            tree = rng.choice([
                [],
                [{'blockName': 'core/paragraph', 'attrs': {'a': 1}, 'innerBlocks': []}],
                [{'blockName': 'core/group', 'attrs': {}, 'innerBlocks': [
                    {'blockName': 'core/heading', 'attrs': {'level': 2}, 'innerBlocks': []},
                    {'blockName': 'core/paragraph', 'attrs': {'k': 'v'}, 'innerBlocks': []},
                ]}],
            ])
            target = rng.choice(['core/paragraph', 'core/heading', 'core/image'])
            out.append({'fn': fn, 'args': conv([tree, target])})
        elif fn == 'wp_initialize_site_preview_hooks':
            # Non-defining cases (so IFRAME_REQUEST stays undefined until the final case)
            param = rng.choice([None, '0', '2', 'abc', '1'])
            can_edit = False if param == '1' else rng.random() < 0.5
            out.append({
                'fn': fn,
                'already_defined': False,
                'wp_site_preview': conv(param),
                'can_edit': can_edit,
                'args': conv([]),
            })
        elif fn in ('block_core_archives_build_dropdown_script', 'build_dropdown_script_block_core_categories'):
            did = rng.choice(['wp-block-archives-1', 'cat-dropdown', 'id<script>'])
            url = rng.choice(['http://example.test/', 'https://site.local/blog'])
            out.append({'fn': fn, 'args': conv([did, url])})
        elif fn == 'comments_block_form_defaults':
            fields = rng.choice([{}, {'title_reply': 'Leave a Reply', 'submit_button': 'old'}])
            out.append({'fn': fn, 'is_block_theme': rng.random() < 0.6, 'args': conv([fields])})
        elif fn == 'block_core_navigation_block_contains_core_navigation':
            tree = rng.choice([
                [],
                [{'name': 'core/paragraph', 'inner_blocks': []}],
                [{'name': 'core/navigation', 'inner_blocks': []}],
                [{'name': 'core/group', 'inner_blocks': [{'name': 'core/navigation', 'inner_blocks': []}]}],
                [{'name': 'core/group', 'inner_blocks': [{'name': 'core/spacer', 'inner_blocks': []}]}],
            ])
            out.append({'fn': fn, 'args': conv([tree])})
        elif fn == 'block_core_navigation_link_build_css_font_sizes':
            ctx = rng.choice([
                {},
                {'fontSize': 'large'},
                {'fontSize': 'small', 'style': {'typography': {'fontSize': '2em'}}},
                {'style': {'typography': {'fontSize': '2em'}}},
                {'style': {'typography': {'fontSize': 'clamp(1rem, 2vw, 2rem)'}}},
                {'style': {'typography': {}}},
            ])
            out.append({'fn': fn, 'args': conv([ctx])})
        elif fn == 'note_sidebar_being_rendered':
            out.append({'fn': fn, 'args': conv([rng.choice(['sidebar-1', 'footer-2', 1, ''])])})
        elif fn == 'discard_sidebar_being_rendered':
            out.append({'fn': fn, 'args': conv([rng.choice(['sidebar-1', None])])})
        elif fn == 'WP_Theme::__wakeup':
            kind = rng.choice(['ok', 'ok_parent', 'bad_parent', 'bad_headers_type', 'bad_header_val'])
            if kind == 'ok':
                out.append({'fn': fn, 'parent_falsy': True, 'parent_is_theme': False, 'headers': conv({'Name': 'T', 'Version': '1.0'}), 'args': conv([])})
            elif kind == 'ok_parent':
                out.append({'fn': fn, 'parent_falsy': False, 'parent_is_theme': True, 'headers': conv({'Name': 'Child'}), 'args': conv([])})
            elif kind == 'bad_parent':
                out.append({'fn': fn, 'parent_falsy': False, 'parent_is_theme': False, 'headers': conv({'Name': 'Bad'}), 'args': conv([])})
            elif kind == 'bad_headers_type':
                out.append({'fn': fn, 'parent_falsy': True, 'parent_is_theme': False, 'headers': conv('not-array'), 'args': conv([])})
            else:
                out.append({'fn': fn, 'parent_falsy': True, 'parent_is_theme': False, 'headers': conv({'Name': 'Ok', 'Bad': 123}), 'args': conv([])})

    # Final case: wp_initialize_site_preview_hooks actually defines IFRAME_REQUEST = true
    out.append({
        'fn': 'wp_initialize_site_preview_hooks',
        'already_defined': False,
        'wp_site_preview': conv('1'),
        'can_edit': True,
        'args': conv([]),
    })
    return out
