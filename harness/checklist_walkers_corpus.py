"""Golden inputs for Walker_Category_Checklist, Walker_Nav_Menu_Checklist, Walker_Nav_Menu_Edit
start_lvl/end_lvl and WP_Theme::_name_sort_i18n."""
import random

SCRIPT = 'harness/php/checklist-walkers-golden.php'
COUNTS = {
    'Walker_Category_Checklist::start_el': 96,
    'Walker_Nav_Menu_Checklist::start_el': 128,
    'Walker_Nav_Menu_Edit::start_lvl': 4,
    'WP_Theme::_name_sort_i18n': 32,
}
SOURCES = {
    'Walker_Category_Checklist::start_el': 'wp-admin/includes/class-walker-category-checklist.php',
    'Walker_Nav_Menu_Checklist::start_el': 'wp-admin/includes/class-walker-nav-menu-checklist.php',
    'Walker_Nav_Menu_Edit::start_lvl': 'wp-admin/includes/class-walker-nav-menu-edit.php',
    'WP_Theme::_name_sort_i18n': 'wp-includes/class-wp-theme.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode('utf-8')).hex()}


def conv(v):
    if isinstance(v, (str, bytes)):
        return hx(v)
    if isinstance(v, dict):
        if len(v) == 1 and ('array' in v or 'hex' in v):
            return v
        return arr(list(v.items()))
    if isinstance(v, list):
        return seq(v)
    return v


def arr(pairs):
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


NAMES = ['Uncategorized', 'News & <b>Views</b>', '', '0', 'Ünï "cat"', "It's", 'a<script>']


def category_programs(count, rng):
    out = []
    for _ in range(12):
        out.append({'mode': 'lvl', 'depth': rng.choice([0, 1, 2, 5]), 'args': arr([])})
    while len(out) < count:
        pairs = []
        if rng.random() < 0.6:
            pairs.append(('taxonomy', rng.choice(['category', 'post_tag', 'genre', '', '0', 'a b'])))
        if rng.random() < 0.7:
            pairs.append(('popular_cats', rng.choice([[], [3, 5], ['3', '5', 'x'], [7]])))
        if rng.random() < 0.7:
            pairs.append(('selected_cats', rng.choice([[], [3], ['5'], [3, 5, 7], 0])))
        if rng.random() < 0.4:
            pairs.append(('list_only', rng.choice([True, False, 1, 0, ''])))
        if rng.random() < 0.4:
            pairs.append(('disabled', rng.choice([True, False, 1, 0, ''])))
        term_id = rng.choice([3, 5, 7, 11, 900001])
        out.append({'mode': 'el', 'depth': rng.choice([0, 1, 2]), 'args': arr(pairs),
                    'category': arr([('term_id', rng.choice([term_id, term_id, str(term_id)])),
                                     ('name', rng.choice(NAMES))]),
                    'hook': rng.choice([False, True])})
    return out


def item(rng):
    pairs = []
    post_type = rng.choice([None, 'nav_menu_item', 'page', 'post'])
    if post_type:
        pairs.append(('post_type', post_type))
        pairs.append(('post_title', rng.choice(NAMES)))
        pairs.append(('post_status', 'publish'))
    pairs.append(('ID', rng.choice([0, 9, 42, 900002])))
    pairs.append(('object_id', rng.choice([0, 5, 77, '12', 900003])))
    if rng.random() < 0.4:
        pairs.append(('front_or_home', rng.choice([True, False, 1, 0])))
    if rng.random() < 0.4:
        pairs.append(('label', rng.choice(['Home', '', '0', 'A & B'])))
    pairs.append(('title', rng.choice(NAMES)))
    pairs.append(('object', rng.choice(['page', 'category', 'custom', 'a"b'])))
    pairs.append(('menu_item_parent', rng.choice([0, 3, '7', ''])))
    pairs.append(('type', rng.choice(['post_type', 'taxonomy', 'custom'])))
    pairs.append(('url', rng.choice(['https://example.com/a?b=1&c=2', '', 'javascript:alert(1)', '/relative', 'http://x.test/ü'])))
    pairs.append(('target', rng.choice(['', '_blank'])))
    pairs.append(('attr_title', rng.choice(['', 'Tip "q" & <b>', "it's"])))
    pairs.append(('classes', rng.choice([[], ['a', 'b'], ['x y', "z'"]])))
    pairs.append(('xfn', rng.choice(['', 'nofollow noopener', 'a&b'])))
    return arr(pairs)


def nav_checklist_programs(count, rng):
    out = []
    for fields in [False, None, arr([('parent', 'p'), ('id', 'i')]), arr([]), 0, 'x', arr([('parent', 'only')])]:
        out.append({'mode': 'construct', 'fields': fields})
    for _ in range(8):
        out.append({'mode': 'lvl', 'fields': False, 'depth': rng.choice([0, 1, 3])})
    while len(out) < count:
        out.append({'mode': 'el', 'fields': False, 'depth': rng.choice([0, 0, 1, 2]),
                    'placeholder': rng.choice([None, 0, -1, -5, 3]),
                    'selected': rng.choice([0, '0', 5, '', None]),
                    'no_menus': rng.choice([False, False, True]),
                    'states': rng.choice([[], [], ['Draft'], ['Front Page', 'Private']]),
                    'item': item(rng), 'hook': rng.choice([False, True])})
    return out


def edit_programs(count, rng):
    return [{'out': rng.choice(['', 'seed']), 'depth': rng.choice([0, 1, 2])} for _ in range(count)]


def sort_programs(count, rng):
    pool = ['Twenty Ten', 'twenty ten', 'Twenty Eleven', 'Theme 10', 'Theme 9', 'theme 009', 'Ünï', 'abc', 'ABC', '',
            '1.5', '1.10', 'a b', 'a  b', ' x', 'Z', '10', '9']
    return [{'a': rng.choice(pool), 'b': rng.choice(pool)} for _ in range(count)]


def programs_for(name):
    rng = random.Random(f'checklist-walkers:{name}:v1')
    count = COUNTS[name]
    return {
        'Walker_Category_Checklist::start_el': category_programs,
        'Walker_Nav_Menu_Checklist::start_el': nav_checklist_programs,
        'Walker_Nav_Menu_Edit::start_lvl': edit_programs,
        'WP_Theme::_name_sort_i18n': sort_programs,
    }[name](count, rng)
