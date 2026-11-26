"""Golden inputs for Walker, Walker_Page, Walker_PageDropdown, the emoji helpers and the
link-template helpers (theme file paths, edit_bookmark_link, comments navigation/pagination)."""
import random

SCRIPT = 'harness/php/page-walkers-golden.php'
COUNTS = {
    'Walker::start_el': 8,
    'Walker_Page::start_el': 128,
    'Walker_PageDropdown::start_el': 64,
    'wp_enqueue_emoji_styles': 9,
    'print_emoji_detection_script': 4,
    'get_theme_file_path': 32,
    'get_parent_theme_file_path': 24,
    'edit_bookmark_link': 32,
    'get_the_comments_navigation': 48,
    'get_the_comments_pagination': 32,
}
SOURCES = {
    'Walker::start_el': 'wp-includes/class-wp-walker.php',
    'Walker_Page::start_el': 'wp-includes/class-walker-page.php',
    'Walker_PageDropdown::start_el': 'wp-includes/class-walker-page-dropdown.php',
    'wp_enqueue_emoji_styles': 'wp-includes/formatting.php',
    'print_emoji_detection_script': 'wp-includes/formatting.php',
    'get_theme_file_path': 'wp-includes/link-template.php',
    'get_parent_theme_file_path': 'wp-includes/link-template.php',
    'edit_bookmark_link': 'wp-includes/link-template.php',
    'get_the_comments_navigation': 'wp-includes/link-template.php',
    'get_the_comments_pagination': 'wp-includes/link-template.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': (text if isinstance(text, bytes) else text.encode('utf-8')).hex()}


def arr(pairs):
    def conv(v):
        return hx(v) if isinstance(v, (str, bytes)) else v
    return {'array': [[conv(k), conv(v)] for k, v in pairs]}


def seq(items):
    return arr(list(enumerate(items)))


TITLES = ['About', 'Contact Us', '', '<b>Bold</b> & "quoted"', '0', 'Ünïcode ☃', "it's"]
SPACING = ['preserve', 'discard', 'other', None]
BASE = 900000


def page(i, rng, parent=0, **extra):
    pairs = [('ID', BASE + i), ('post_title', rng.choice(TITLES)), ('post_parent', BASE + parent if parent else 0),
             ('post_date', rng.choice(['2024-01-02 03:04:05', '2023-12-31 23:59:59', '2020-02-29 12:00:00'])),
             ('post_modified', rng.choice(['2024-05-06 07:08:09', '2021-07-01 00:00:00']))]
    for k, v in extra.items():
        pairs.append((k, v))
    return arr(pairs)


def page_set(rng):
    """1 -> 2 -> 3 chain, 4 child of 1, 5 loops with 6, 7 standalone."""
    return [page(1, rng), page(2, rng, parent=1), page(3, rng, parent=2), page(4, rng, parent=1),
            page(5, rng, parent=6), page(6, rng, parent=5), page(7, rng,
                                                              permalink='https://example.test/a?b=1&c="2"')]


def walker_args(rng, with_children=True):
    pairs = []
    sp = rng.choice(SPACING)
    if sp is not None:
        pairs.append(('item_spacing', sp))
    if rng.random() < 0.5:
        pairs.append(('link_before', rng.choice(['', '<b>', '0'])))
    if rng.random() < 0.5:
        pairs.append(('link_after', rng.choice(['', '</b>', '0'])))
    if rng.random() < 0.5:
        pairs.append(('show_date', rng.choice(['', 'modified', 'created', 1, 0])))
        pairs.append(('date_format', rng.choice(['', 'Y-m-d', 'F j, Y', 'D, d M Y H:i'])))
    if with_children and rng.random() < 0.6:
        ids = rng.sample([1, 2, 3, 4, 5, 6, 7], rng.randrange(1, 4))
        pairs.append(('pages_with_children', arr([(BASE + i, True) for i in ids])))
    return arr(pairs)


def walker_page_programs(count, rng):
    out = []
    for _ in range(12):
        out.append({'mode': 'lvl', 'pages': [], 'page': BASE + 1, 'page_for_posts': 0, 'hooks': [],
                    'depth': rng.choice([0, 1, 2, 5]), 'args': walker_args(rng, False), 'current': 0})
    while len(out) < count:
        hooks = rng.choice([[], [], ['css'], ['atts'], ['title'], ['css_strip'], ['css', 'atts', 'title']])
        cur = rng.choice([0, 0, BASE + 1, BASE + 2, BASE + 3, BASE + 4, BASE + 5, BASE + 6, BASE + 7, BASE + 999])
        out.append({'mode': 'el', 'pages': page_set(rng), 'page': BASE + rng.randrange(1, 8),
                    'page_for_posts': rng.choice([0, 0, BASE + 1, BASE + 4, BASE + 7]), 'hooks': hooks,
                    'depth': rng.choice([0, 0, 1, 2, 3]), 'args': walker_args(rng), 'current': cur})
    return out


def dropdown_programs(count, rng):
    out = []
    while len(out) < count:
        pairs = [('selected', rng.choice([0, BASE + 1, BASE + 2, BASE + 5, '900003', '', 'x']))]
        vf = rng.choice([None, 'ID', 'post_title', 'post_date', 'nope', '', 'post_parent'])
        if vf is not None:
            pairs.append(('value_field', vf))
        out.append({'pages': page_set(rng), 'page': BASE + rng.randrange(1, 8), 'depth': rng.choice([0, 1, 2, 4]),
                    'args': arr(pairs), 'hook': rng.choice([False, True])})
    return out


def base_programs(count, rng):
    return [{'out': rng.choice(['', 'seed', '<ul>']), 'depth': rng.choice([0, 1, 3]),
             'args': arr([('item_spacing', rng.choice(['preserve', 'discard']))])} for _ in range(count)]


def emoji_styles_programs(count, rng):
    out = []
    combos = [
        (False, [['wp_print_styles', 10]]), (True, [['admin_print_styles', 10]]),
        (False, []), (True, []),
        (False, [['wp_print_styles', 7], ['admin_print_styles', 10]]),
        (True, [['wp_print_styles', 10], ['admin_print_styles', 3]]),
        (False, [['admin_print_styles', 10]]), (True, [['wp_print_styles', 10]]),
        (False, [['wp_print_styles', 0]]),
    ]
    for admin, hooked in combos[:count]:
        out.append({'admin': admin, 'hooked': hooked})
    return out


def emoji_script_programs(count, rng):
    # print_emoji_detection_script() keeps a static: only the first call of a process prints or hooks.
    return [{'admin': a, 'did_footer': d} for a, d in [(False, 0), (False, 1), (True, 0), (True, 1)][:count]]


def theme_path_programs(count, rng, parent):
    out = []
    files = ['', 'style.css', '/style.css', '//assets/a.js', 'inc/x.php', '0', 'sub/dir/file.txt', '/', 'ünï.txt']
    while len(out) < count:
        sheet, template = rng.choice([('__TMP__/child', '__TMP__/parent'), ('__TMP__/same', '__TMP__/same'),
                                      ('__TMP__/child/', '__TMP__/parent')])
        existing = rng.sample(['child/style.css', 'child/inc/x.php', 'parent/style.css', 'child/assets/a.js',
                               'child/sub/dir/file.txt', 'same/style.css', 'child/ünï.txt'], rng.randrange(0, 4))
        out.append({'stylesheet_dir': hx(sheet), 'template_dir': hx(template), 'file': hx(rng.choice(files)),
                    'existing': existing, 'hook': rng.choice([False, True])})
    return out


def bookmark_programs(count, rng):
    out = []
    while len(out) < count:
        out.append({'can': rng.choice([True, True, False]), 'id': rng.choice([3, 17, 900001]),
                    'link': hx(rng.choice(['', '0', 'Edit it', '<em>Edit</em>', 'Ünï'])),
                    'before': hx(rng.choice(['', '<p>', '['])), 'after': hx(rng.choice(['', '</p>', ']'])),
                    'hook': rng.choice([False, True])})
    return out


def nav_args(rng):
    pairs = []
    for k, choices in [('prev_text', ['Older', '<<', '0', '']), ('next_text', ['Newer', '>>', '0', '']),
                       ('screen_reader_text', ['Read this', '', '0', 'a & b']),
                       ('aria_label', ['Aria', '', '"q"']), ('class', ['my-class', '', 'a b%20c!', 'x_y-z'])]:
        if rng.random() < 0.5:
            pairs.append((k, rng.choice(choices)))
    return arr(pairs)


def comments_navigation_programs(count, rng):
    out = []
    while len(out) < count:
        pages = rng.choice([0, 1, 2, 3, 5])
        out.append({'singular': rng.choice([True, True, False]), 'cpage': rng.choice([0, 1, 2, 3, 5, 6]),
                    'pages': pages, 'args': nav_args(rng), 'echo': rng.choice([False, True]),
                    'template_hook': rng.choice([False, False, True]), 'prev_attr': rng.choice([False, True])})
    return out


def comments_pagination_programs(count, rng):
    out = []
    while len(out) < count:
        pairs = nav_args(rng)['array']
        if rng.random() < 0.4:
            pairs.append([hx('type'), hx(rng.choice(['array', 'plain', 'list']))])
        out.append({'singular': True, 'cpage': 1, 'pages': 3, 'args': {'array': pairs},
                    'echo': rng.choice([False, True]), 'template_hook': rng.choice([False, False, True]),
                    'empty_links': rng.choice([False, False, False, 'empty', 'zero'])})
    return out


def programs_for(name):
    rng = random.Random(f'page-walkers:{name}:v1')
    count = COUNTS[name]
    if name == 'Walker::start_el':
        return base_programs(count, rng)
    if name == 'Walker_Page::start_el':
        return walker_page_programs(count, rng)
    if name == 'Walker_PageDropdown::start_el':
        return dropdown_programs(count, rng)
    if name == 'wp_enqueue_emoji_styles':
        return emoji_styles_programs(count, rng)
    if name == 'print_emoji_detection_script':
        return emoji_script_programs(count, rng)
    if name == 'get_theme_file_path':
        return theme_path_programs(count, rng, False)
    if name == 'get_parent_theme_file_path':
        return theme_path_programs(count, rng, True)
    if name == 'edit_bookmark_link':
        return bookmark_programs(count, rng)
    if name == 'get_the_comments_navigation':
        return comments_navigation_programs(count, rng)
    if name == 'get_the_comments_pagination':
        return comments_pagination_programs(count, rng)
    raise KeyError(name)
