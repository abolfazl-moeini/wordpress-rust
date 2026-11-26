"""Golden inputs for pure helpers of block-template-utils.php."""
import random

COUNTS = {
    'get_template_hierarchy': 192,
    'wp_is_theme_directory_ignored': 24,
    '_flatten_blocks': 24,
    '_inject_theme_attribute_in_template_part_block': 32,
    '_remove_theme_attribute_from_template_part_block': 32,
    '_filter_block_template_part_area': 24,
}
GOLDENS = {n: ('wp-includes/block-template-utils.php', c) for n, c in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def conv(v):
    if isinstance(v, str):
        return hx(v)
    if isinstance(v, dict):
        if len(v) == 1 and ('array' in v or 'hex' in v):
            return v
        return arr(list(v.items()))
    if isinstance(v, list):
        return arr(list(enumerate(v)))
    return v


def arr(pairs):
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


SLUGS = ['index', 'front-page', 'home', '404', 'search', 'archive', 'author', 'author-jane', 'category', 'category-news', 'tag', 'tag-x', 'date',
         'page', 'page-about', 'page-', 'single', 'single-post', 'single-page', 'single-post-hello', 'single-product-x', 'single-pos', 'taxonomy',
         'taxonomy-category', 'taxonomy-post_tag-x', 'taxonomy-genre', 'taxonomy-genre-rock', 'attachment', 'privacy-policy', 'singular', 'custom-thing',
         'single-wp_template-x', 'taxonomy-nav_menu', 'archive-movie', 'paged', 'embed', 'single-attachment', 'page-1', 'author-', '', 'Single-Post']
PREFIXES = ['', '', '', 'page', 'single', 'single-post', 'taxonomy-category', 'category', 'x-y-z', 'archive', 'home-x', '0']


def hierarchy(rng, n):
    out = []
    for _ in range(n):
        out.append({'slug': rng.choice(SLUGS), 'custom': rng.choice([False, False, False, True]), 'prefix': rng.choice(PREFIXES),
                    'hook': rng.choice([False, False, True])})
    return out


def block_tree(rng, depth):
    name = rng.choice(['core/template-part', 'core/group', 'core/paragraph', 'core/template-part'])
    attrs = {}
    if rng.random() < 0.6:
        attrs['slug'] = rng.choice(['header', 'footer'])
    if rng.random() < 0.3:
        attrs['theme'] = rng.choice(['other', '', 'my-theme'])
    if rng.random() < 0.1:
        attrs['theme'] = None
    inner = [block_tree(rng, depth - 1) for _ in range(rng.randrange(0, 3))] if depth > 0 else []
    return {'blockName': name, 'attrs': attrs, 'innerBlocks': inner, 'innerHTML': '', 'innerContent': []}


def raw_programs(name):
    rng = random.Random(f'block-template-helpers:{name}:v1')
    n = COUNTS[name]
    if name == 'get_template_hierarchy':
        return hierarchy(rng, n)
    if name == 'wp_is_theme_directory_ignored':
        paths = ['.git', '.gitignore', 'node_modules', 'node_modules/x', 'vendor/y', 'src', '', '.DS_Store', 'Vendor', 'a/vendor', '.svnx', 'bower_components', '.hg', '.bzr/x']
        return [{'path': rng.choice(paths)} for _ in range(n)]
    if name == '_flatten_blocks':
        return [{'blocks': [block_tree(rng, 2) for _ in range(rng.randrange(0, 4))]} for _ in range(n)]
    if name in ('_inject_theme_attribute_in_template_part_block', '_remove_theme_attribute_from_template_part_block'):
        return [{'block': block_tree(rng, 0)} for _ in range(n)]
    if name == '_filter_block_template_part_area':
        areas = ['uncategorized', 'header', 'footer', 'navigation-overlay', 'sidebar', 'bogus', '', 'Header', '0']
        return [{'area': rng.choice(areas), 'hook': rng.choice([False, True])} for _ in range(n)]
    raise KeyError(name)


def programs_for(name):
    return [{k: (conv(v) if k not in ('custom', 'hook') else v) for k, v in item.items()} for item in raw_programs(name)]
