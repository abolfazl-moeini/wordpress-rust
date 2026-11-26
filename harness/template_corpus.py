"""Golden inputs for wp-includes/template.php (all 26 functions + 6 hooks)."""
import random

SCRIPT = 'harness/php/template-golden.php'
COUNTS = {
    'get_query_template': 40,
    'locate_template': 28,
    'wp_finalize_template_enhancement_output_buffer': 24,
}
SOURCES = {
    'get_query_template': 'wp-includes/template.php',
    'locate_template': 'wp-includes/template.php',
    'wp_finalize_template_enhancement_output_buffer': 'wp-includes/template.php',
}
GOLDENS = {name: (SOURCES[name], count) for name, count in COUNTS.items()}


def hx(text):
    return {'hex': text.encode('utf-8').hex()}


def query_template_programs(count, rng):
    """Exercises all 19 get_*_template functions + hierarchy/template filters."""
    base_files = [
        'child/index.php', 'child/404.php', 'child/archive-book.php', 'child/author-alice.php',
        'child/category-news.php', 'child/tag-rust.php', 'child/taxonomy-genre-scifi.php',
        'child/date.php', 'child/home.php', 'child/front-page.php', 'child/privacy-policy.php',
        'child/page-about.php', 'child/search.php', 'child/single-book-dune.php',
        'child/embed-post-aside.php', 'child/singular.php', 'child/image-jpeg.php',
        'parent/index.php', 'parent/archive.php', 'parent/author.php', 'parent/category.php',
        'parent/tag.php', 'parent/taxonomy.php', 'parent/page.php', 'parent/single.php',
        'parent/embed.php', 'parent/attachment.php', 'parent/custom-tpl.php',
    ]
    cases = [
        {'fn': 'get_query_template', 'type': 'My_Custom!42', 'templates': [], 'files': ['child/mycustom42.php'], 'hooks': ['hierarchy', 'template']},
        {'fn': 'get_index_template', 'files': base_files, 'hooks': []},
        {'fn': 'get_404_template', 'files': base_files, 'hooks': ['hierarchy']},
        {'fn': 'get_archive_template', 'post_types': ['book'], 'files': base_files, 'hooks': []},
        {'fn': 'get_archive_template', 'post_types': ['book', 'post'], 'files': base_files, 'hooks': []},
        {'fn': 'get_post_type_archive_template', 'post_types': ['book'], 'has_archive': True, 'files': base_files, 'hooks': []},
        {'fn': 'get_post_type_archive_template', 'post_types': ['book'], 'has_archive': False, 'files': base_files, 'hooks': []},
        {'fn': 'get_author_template', 'author': {'nicename': 'alice', 'id': 7}, 'files': base_files, 'hooks': []},
        {'fn': 'get_author_template', 'author': {'nicename': 'bob', 'id': 9}, 'files': base_files + ['child/author-9.php'], 'hooks': []},
        {'fn': 'get_category_template', 'term': {'taxonomy': 'category', 'slug': 'news', 'id': 3}, 'files': base_files, 'hooks': []},
        {'fn': 'get_category_template', 'term': {'taxonomy': 'category', 'slug': '%d0%bc%d0%b8%d1%80', 'id': 4}, 'files': ['parent/category.php', 'child/category-4.php'], 'hooks': ['hierarchy']},
        {'fn': 'get_tag_template', 'term': {'taxonomy': 'post_tag', 'slug': 'rust', 'id': 5}, 'files': base_files, 'hooks': []},
        {'fn': 'get_taxonomy_template', 'term': {'taxonomy': 'genre', 'slug': 'scifi', 'id': 11}, 'files': base_files, 'hooks': []},
        {'fn': 'get_taxonomy_template', 'term': {'taxonomy': 'genre', 'slug': 'other', 'id': 12}, 'files': ['child/taxonomy-genre-12.php', 'parent/taxonomy.php'], 'hooks': []},
        {'fn': 'get_date_template', 'files': base_files, 'hooks': []},
        {'fn': 'get_home_template', 'files': base_files, 'hooks': []},
        {'fn': 'get_home_template', 'files': ['parent/index.php'], 'hooks': []},
        {'fn': 'get_front_page_template', 'files': base_files, 'hooks': []},
        {'fn': 'get_privacy_policy_template', 'files': base_files, 'hooks': []},
        {'fn': 'get_page_template', 'page_id': 10, 'page_tpl': 'custom-tpl.php', 'pagename': 'about', 'post_name': 'about', 'files': base_files, 'hooks': []},
        {'fn': 'get_page_template', 'page_id': 10, 'page_tpl': '../evil.php', 'pagename': '', 'post_name': 'about', 'files': base_files, 'hooks': ['hierarchy']},
        {'fn': 'get_search_template', 'files': base_files, 'hooks': []},
        {'fn': 'get_single_template', 'post_type': 'book', 'post_name': 'dune', 'page_tpl': '', 'files': base_files, 'hooks': []},
        {'fn': 'get_single_template', 'post_type': 'post', 'post_name': 'hello', 'page_tpl': 'custom-tpl.php', 'files': base_files, 'hooks': ['template']},
        {'fn': 'get_embed_template', 'post_type': 'post', 'post_format': 'aside', 'files': base_files, 'hooks': []},
        {'fn': 'get_embed_template', 'post_type': 'book', 'post_format': '', 'files': base_files, 'hooks': []},
        {'fn': 'get_singular_template', 'files': base_files, 'hooks': []},
        {'fn': 'get_attachment_template', 'mime': 'image/jpeg', 'files': base_files, 'hooks': []},
        {'fn': 'get_attachment_template', 'mime': 'application/pdf', 'files': ['child/pdf.php', 'parent/attachment.php'], 'hooks': []},
        {'fn': 'get_attachment_template', 'mime': 'plain', 'files': ['child/plain.php', 'parent/attachment.php'], 'hooks': []},
    ]
    fns = [
        'get_index_template', 'get_404_template', 'get_archive_template', 'get_author_template',
        'get_category_template', 'get_tag_template', 'get_taxonomy_template', 'get_date_template',
        'get_home_template', 'get_front_page_template', 'get_privacy_policy_template',
        'get_page_template', 'get_search_template', 'get_single_template', 'get_embed_template',
        'get_singular_template', 'get_attachment_template',
    ]
    while len(cases) < count:
        fn = rng.choice(fns)
        sub_files = rng.sample(base_files, rng.randint(2, 10))
        hooks = rng.sample(['hierarchy', 'template'], rng.randint(0, 2))
        cases.append({
            'fn': fn,
            'files': sub_files,
            'hooks': hooks,
            'post_types': rng.choice([[], ['book'], ['post', 'book']]),
            'has_archive': rng.choice([True, False]),
            'author': rng.choice([None, {'nicename': 'alice', 'id': 7}]),
            'term': rng.choice([None, {'taxonomy': 'genre', 'slug': 'scifi', 'id': 11}]),
            'page_id': rng.choice([0, 10]),
            'page_tpl': rng.choice(['', 'custom-tpl.php', '../bad.php']),
            'pagename': rng.choice(['', 'about']),
            'post_type': rng.choice(['', 'post', 'book']),
            'post_name': rng.choice(['', 'dune']),
            'post_format': rng.choice(['', 'aside']),
            'mime': rng.choice([None, 'image/jpeg', 'text/plain', 'raw']),
        })
    return cases[:count]


def locate_template_programs(count, rng):
    """Exercises locate_template, load_template, wp_set_template_globals, _wp_is_template_path_allowed, and load hooks."""
    cases = [
        # Child beats parent
        {'child_theme': True, 'subdir': False, 'files': ['child/alpha.php', 'parent/alpha.php'], 'names': ['alpha.php'], 'load': False, 'load_once': True, 'args': {'k': 'v'}},
        # Parent fallback when child lacks file
        {'child_theme': True, 'subdir': False, 'files': ['parent/beta.php'], 'names': ['', '0', 'missing.php', 'beta.php'], 'load': False, 'load_once': True, 'args': {}},
        # Non-child theme skips parent check
        {'child_theme': False, 'subdir': False, 'files': ['parent/only.php'], 'names': ['only.php'], 'load': False, 'load_once': True, 'args': {}},
        # Missing file returns empty string
        {'child_theme': True, 'subdir': False, 'files': ['child/other.php'], 'names': ['nope.php'], 'load': False, 'load_once': True, 'args': {}},
        # Traversal escaping theme dir is blocked by _wp_is_template_path_allowed
        {'child_theme': True, 'subdir': False, 'files': ['outside.php', 'parent/fallback.php'], 'names': ['../outside.php', 'fallback.php'], 'load': False, 'load_once': True, 'args': {}},
        # Traversal staying inside theme dir is allowed!
        {'child_theme': True, 'subdir': False, 'files': ['child/sub/a.php', 'child/b.php'], 'names': ['sub/../b.php'], 'load': False, 'load_once': True, 'args': {}},
        # Subdirectory theme allows ../sibling inside parent of theme dir!
        {'child_theme': True, 'subdir': True, 'files': ['themes/group/sibling.php'], 'names': ['../sibling.php'], 'load': False, 'load_once': True, 'args': {}},
        # load=true, load_once=true vs false (triggers wp_before_load_template & wp_after_load_template)
        {'child_theme': True, 'subdir': False, 'files': ['child/part.php'], 'names': ['part.php'], 'load': True, 'load_once': True, 'repeat': 2, 'args': {'x': '1'}},
        {'child_theme': True, 'subdir': False, 'files': ['child/part.php'], 'names': ['part.php'], 'load': True, 'load_once': False, 'repeat': 2, 'args': {'x': '2'}},
        # Direct _wp_is_template_path_allowed checks (dotdot variants)
        {'check_allowed': True, 'child_theme': True, 'subdir': False, 'files': ['child/ok.php', 'outside.php'], 'paths': ['child/ok.php', 'child/../outside.php', 'child/sub/../ok.php', 'child/.. /outside.php', 'child/missing/../nope.php']},
    ]
    pool_files = ['child/a.php', 'child/sub/x.php', 'parent/b.php', 'parent/c.php', 'outside.php']
    pool_names = ['', 'a.php', 'b.php', 'c.php', 'missing.php', '../outside.php', 'sub/../a.php']
    while len(cases) < count:
        cases.append({
            'child_theme': rng.choice([True, False]),
            'subdir': rng.choice([False, True]),
            'files': rng.sample(pool_files, rng.randint(1, len(pool_files))),
            'names': rng.sample(pool_names, rng.randint(1, 4)),
            'load': rng.choice([False, True]),
            'load_once': rng.choice([True, False]),
            'repeat': rng.choice([1, 2]),
            'args': {'n': str(rng.randint(0, 9))},
        })
    return cases[:count]


def enhancement_buffer_programs(count, rng):
    """Exercises wp_should_output_buffer_template_for_enhancement, wp_start_template_enhancement_output_buffer,
    wp_finalize_template_enhancement_output_buffer, and their 4 hooks."""
    cases = [
        # No hooks -> should=false, start=false
        {'mode': 'start', 'hooks': [], 'should_override': None, 'mimetype': 'text/html', 'output': hx('<html>hi</html>'), 'phase': 0},
        # Filter added -> should=true, start=true, fires started + filter + finalized
        {'mode': 'start', 'hooks': ['buffer'], 'should_override': None, 'mimetype': 'text/html', 'output': hx('<html>hi</html>'), 'phase': 0},
        # Finalized action only -> should=true, start=true
        {'mode': 'start', 'hooks': ['finalized'], 'should_override': None, 'mimetype': 'text/html', 'output': hx('<p>ok</p>'), 'phase': 0},
        # Override should_output_buffer to true even with no hooks
        {'mode': 'start', 'hooks': ['started'], 'should_override': True, 'mimetype': 'text/html', 'output': hx('<div>x</div>'), 'phase': 0},
        # Override should_output_buffer to false even with buffer filter
        {'mode': 'start', 'hooks': ['buffer', 'started'], 'should_override': False, 'mimetype': 'text/html', 'output': hx('<div>x</div>'), 'phase': 0},
        # Finalize with PHP_OUTPUT_HANDLER_CLEAN (2) -> returns untouched, no hooks
        {'mode': 'finalize', 'hooks': ['buffer', 'finalized'], 'should_override': None, 'mimetype': 'text/html', 'output': hx('<html>clean</html>'), 'phase': 2},
        # Finalize with non-HTML mimetype -> skips buffer filter, still fires finalized action!
        {'mode': 'finalize', 'hooks': ['buffer', 'finalized'], 'should_override': None, 'mimetype': 'application/json', 'output': hx('{"ok":true}'), 'phase': 0},
        # Finalize with application/xhtml+xml -> runs buffer filter AND finalized action!
        {'mode': 'finalize', 'hooks': ['buffer', 'finalized'], 'should_override': None, 'mimetype': 'application/xhtml+xml', 'output': hx('<html/>'), 'phase': 0},
    ]
    all_hooks = ['buffer', 'finalized', 'started']
    while len(cases) < count:
        cases.append({
            'mode': rng.choice(['start', 'finalize']),
            'hooks': rng.sample(all_hooks, rng.randint(0, 3)),
            'should_override': rng.choice([None, True, False]),
            'mimetype': rng.choice(['text/html', 'application/xhtml+xml', 'application/json', 'text/plain']),
            'output': hx(rng.choice(['<html><body>test</body></html>', '<p>hello</p>', '{"a":1}', ''])),
            'phase': rng.choice([0, 2, 8]),
        })
    return cases[:count]


def programs_for(name):
    rng = random.Random(f'template:{name}:v1')
    count = COUNTS[name]
    return {
        'get_query_template': query_template_programs,
        'locate_template': locate_template_programs,
        'wp_finalize_template_enhancement_output_buffer': enhancement_buffer_programs,
    }[name](count, rng)
