"""Golden inputs for wp-includes/author-template.php (14 functions + 7 hooks)
and get_header/get_footer/get_sidebar (3 functions + 3 hooks)."""
import random

SCRIPT = 'harness/php/author-template-golden.php'
COUNTS = {
    'get_the_author': 32,
    'wp_list_authors': 24,
    'get_header': 24,
}
SOURCES = {
    'get_the_author': 'wp-includes/author-template.php',
    'wp_list_authors': 'wp-includes/author-template.php',
    'get_header': 'wp-includes/general-template.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def author_tags_programs(count, rng):
    """Exercises get_the_author, the_author, get_the_modified_author, the_modified_author,
    the_author_meta, get_the_author_link, the_author_link, get_the_author_posts,
    the_author_posts, get_the_author_posts_link, the_author_posts_link,
    is_multi_author, __clear_multi_author_cache, and their hooks."""
    cases = [
        # Full author with URL, modified author, hooks
        {
            'has_author': True, 'has_url': True, 'use_title_attr': True,
            'deprecated': '', 'deprecated_echo': True,
            'has_post': True, 'has_edit_last': True, 'meta_field': 'email',
            'hooks': ['the_author', 'the_author_link', 'the_author_posts_link', 'the_modified_author', 'is_multi_author'],
            'clear_cache': True,
        },
        # Author without URL, no title attr, deprecated_echo=false, deprecated arg
        {
            'has_author': True, 'has_url': False, 'use_title_attr': False,
            'deprecated': 'old', 'deprecated_echo': False,
            'has_post': True, 'has_edit_last': False, 'meta_field': 'display_name',
            'hooks': [], 'clear_cache': False,
        },
        # Missing authordata & missing post
        {
            'has_author': False, 'has_url': False, 'use_title_attr': True,
            'deprecated': '', 'deprecated_echo': True,
            'has_post': False, 'has_edit_last': False, 'meta_field': 'login',
            'hooks': ['the_author', 'is_multi_author'], 'clear_cache': True,
        },
        # Author with URL, use_title_attr=false
        {
            'has_author': True, 'has_url': True, 'use_title_attr': False,
            'deprecated': '', 'deprecated_echo': True,
            'has_post': True, 'has_edit_last': True, 'meta_field': 'nicename',
            'hooks': ['the_author_link'], 'clear_cache': True,
        },
    ]
    all_hooks = ['the_author', 'the_author_link', 'the_author_posts_link', 'the_modified_author', 'is_multi_author']
    fields = ['display_name', 'email', 'url', 'login', 'nicename', 'description', 'first_name']
    while len(cases) < count:
        cases.append({
            'has_author': rng.choice([True, True, False]),
            'has_url': rng.choice([True, False]),
            'use_title_attr': rng.choice([True, False]),
            'deprecated': rng.choice(['', '', 'dep']),
            'deprecated_echo': rng.choice([True, True, False]),
            'has_post': rng.choice([True, True, False]),
            'has_edit_last': rng.choice([True, False]),
            'meta_field': rng.choice(fields),
            'hooks': rng.sample(all_hooks, rng.randint(0, len(all_hooks))),
            'clear_cache': rng.choice([True, False]),
        })
    return cases[:count]


def list_authors_programs(count, rng):
    """Exercises wp_list_authors + wp_list_authors_args + pre_wp_list_authors_post_counts_query."""
    cases = [
        {'args': {'echo': False, 'exclude_admin': False, 'hide_empty': False}, 'hooks': []},
        {'args': {'echo': True, 'exclude_admin': False, 'hide_empty': True, 'optioncount': True}, 'hooks': ['wp_list_authors_args', 'pre_counts']},
        {'args': {'echo': False, 'exclude_admin': False, 'hide_empty': False, 'html': False}, 'hooks': []},
        {'args': {'echo': False, 'exclude_admin': False, 'hide_empty': False, 'style': 'none', 'show_fullname': True}, 'hooks': []},
        {'args': {'echo': False, 'exclude_admin': False, 'hide_empty': False, 'feed': 'RSS', 'optioncount': True}, 'hooks': ['pre_counts']},
        {'args': {'echo': False, 'exclude_admin': False, 'hide_empty': False, 'feed_image': 'https://example.test/rss.png', 'feed': 'Feed'}, 'hooks': []},
        {'args': {'echo': False, 'exclude_admin': True, 'hide_empty': False, 'orderby': 'ID', 'order': 'DESC'}, 'hooks': ['wp_list_authors_args']},
    ]
    all_hooks = ['wp_list_authors_args', 'pre_counts']
    while len(cases) < count:
        args = {
            'echo': rng.choice([True, False]),
            'exclude_admin': rng.choice([True, False]),
            'hide_empty': rng.choice([True, False]),
            'show_fullname': rng.choice([True, False]),
            'optioncount': rng.choice([True, False]),
            'html': rng.choice([True, True, False]),
            'style': rng.choice(['list', 'none']),
            'orderby': rng.choice(['name', 'ID', 'user_login']),
            'order': rng.choice(['ASC', 'DESC']),
        }
        if rng.random() < 0.35:
            args['feed'] = rng.choice(['RSS', 'Atom'])
        if rng.random() < 0.25:
            args['feed_image'] = 'https://example.test/feed.gif'
        cases.append({
            'args': args,
            'hooks': rng.sample(all_hooks, rng.randint(0, len(all_hooks))),
        })
    return cases[:count]


def header_footer_sidebar_programs(count, rng):
    """Exercises get_header, get_footer, get_sidebar + their 3 hooks."""
    cases = [
        {'fn': 'get_header', 'name': None, 'files': ['child/header.php'], 'args': {'k': 'v'}},
        {'fn': 'get_header', 'name': 'shop', 'files': ['child/header-shop.php', 'parent/header.php'], 'args': {}},
        {'fn': 'get_header', 'name': 'missing', 'files': ['parent/header.php'], 'args': {'x': '1'}},
        {'fn': 'get_footer', 'name': None, 'files': ['child/footer.php'], 'args': {}},
        {'fn': 'get_footer', 'name': 'minimal', 'files': ['parent/footer-minimal.php'], 'args': {'m': '2'}},
        {'fn': 'get_sidebar', 'name': None, 'files': ['child/sidebar.php'], 'args': {}},
        {'fn': 'get_sidebar', 'name': 'blog', 'files': ['child/sidebar-blog.php'], 'args': {'s': '3'}},
        # Fallback to theme-compat when neither child nor parent has the file!
        {'fn': 'get_header', 'name': 'nope', 'files': [], 'args': {}},
        {'fn': 'get_footer', 'name': None, 'files': [], 'args': {}},
        {'fn': 'get_sidebar', 'name': 'nope', 'files': [], 'args': {}},
    ]
    fns = ['get_header', 'get_footer', 'get_sidebar']
    pool = ['child/header.php', 'child/header-alt.php', 'parent/header.php',
            'child/footer.php', 'parent/footer-alt.php',
            'child/sidebar.php', 'parent/sidebar-alt.php']
    while len(cases) < count:
        cases.append({
            'fn': rng.choice(fns),
            'name': rng.choice([None, '', 'alt', 'missing']),
            'files': rng.sample(pool, rng.randint(0, 4)),
            'args': {'n': str(rng.randint(0, 5))},
        })
    return cases[:count]


def programs_for(name):
    rng = random.Random(f'author-template:{name}:v1')
    count = COUNTS[name]
    return {
        'get_the_author': author_tags_programs,
        'wp_list_authors': list_authors_programs,
        'get_header': header_footer_sidebar_programs,
    }[name](count, rng)
