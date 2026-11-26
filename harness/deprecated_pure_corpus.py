"""Golden inputs for the self-contained deprecated.php functions."""
import random

NAME = '_search_terms_tidy'
COUNTS = {NAME: 300}
GOLDENS = {NAME: ('wp-includes/deprecated.php', 300)}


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


NOTICE_ONLY = ['_get_post_ancestors', 'block_core_file_ensure_interactivity_dependency', 'block_core_image_ensure_interactivity_dependency',
               'block_core_query_ensure_interactivity_dependency', 'wlwmanifest_link', 'comments_popup_script', 'links_popup_script', 'preview_theme',
               'wp_add_iframed_editor_assets_html', 'wp_unregister_GLOBALS', 'get_autotoggle', '_preview_theme_stylesheet_filter',
               '_preview_theme_template_filter', 'preview_theme_ob_filter_callback']
TEXTS = ['', 'Hello', 'Cat|Context', 'a|b|c', '|', 'x|', '|y', '"quoted"', " 'single' \n", '\r\n  spaced  \t', 'Ünï|ctx', '0', '"', ' "\'\n\r "']
NUMBERS = [0, 1, 2, 5, -1, '1', '2', '1.0', 1.0, 1.5, None, True, False, '', 'abc']
DOMAINS = ['default', 'my-domain', '', 'x y']
BLOCKS = [{'blockName': 'core/paragraph', 'attrs': {}, 'innerBlocks': [], 'innerHTML': '<p>x</p>', 'innerContent': ['<p>x</p>']},
          {'blockName': None, 'attrs': {'a': 1, 'b': True, 'c': 1.5, 'd': None, 'e': 'é'}, 'innerBlocks': [], 'innerHTML': '', 'innerContent': []},
          {}, [], {'x': {'y': ['z', 1]}}]


def programs_for(name):
    rng = random.Random(f'deprecated-pure:{name}:v1')
    out = []
    for _ in range(COUNTS[name]):
        fn = rng.choice(['_c', 'translate_with_context', '_nc', '__ngettext', '__ngettext_noop', '_search_terms_tidy', '_search_terms_tidy', '_usort_terms_by_name', 'wp_explain_nonce',
                         'wp_render_elements_support', '_wp_multiple_block_styles', 'wp_create_block_style_variation_instance_name', 'preview_theme_ob_filter'] + NOTICE_ONLY)
        if fn in ('_c', 'translate_with_context'):
            args = [rng.choice(TEXTS)] + ([rng.choice(DOMAINS)] if rng.random() < 0.6 else [])
        elif fn in ('_nc', '__ngettext'):
            args = [rng.choice(TEXTS), rng.choice(TEXTS), rng.choice(NUMBERS)] + ([rng.choice(DOMAINS)] if rng.random() < 0.6 else [])
        elif fn == '__ngettext_noop':
            args = [rng.choice(TEXTS), rng.choice(TEXTS)] + ([rng.choice(DOMAINS + [None])] if rng.random() < 0.5 else [])
        elif fn == '_search_terms_tidy':
            args = [rng.choice(TEXTS)]
        elif fn == '_usort_terms_by_name':
            args = [rng.choice(TEXTS), rng.choice(TEXTS)]
        elif fn == 'wp_explain_nonce':
            args = [rng.choice(TEXTS)]
        elif fn in ('wp_render_elements_support',):
            args = [rng.choice(TEXTS), {}]
        elif fn == '_wp_multiple_block_styles':
            args = [rng.choice([{}, {'a': 'b'}, 'str', 5, None, ['x']])]
        elif fn == 'wp_create_block_style_variation_instance_name':
            args = [rng.choice(BLOCKS), rng.choice(['default', 'dark', '', 'v1'])]
        elif fn == 'preview_theme_ob_filter':
            args = [rng.choice(TEXTS)]
        else:
            args = []
        out.append({'fn': fn, 'args': conv(args), 'filter': rng.random() < 0.3})
    return out
