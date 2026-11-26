"""Differential suite for wp-includes/class-wp-term.php, class-wp-taxonomy.php,
class-wp-tax-query.php, class-wp-term-query.php, category.php, and taxonomy.php.
Runs against connection-local temporary tables shadowing terms, term_taxonomy,
term_relationships, termmeta, posts, and options on both PHP and wprs."""
import json
import os
import subprocess


def esc(s):
    return "'" + s.replace('\\', '\\\\').replace("'", "\\'") + "'"


def dataset():
    """Deterministic taxonomy hierarchy, tags, shared terms, link categories, and posts."""
    setup = []
    for table in ('terms', 'term_taxonomy', 'term_relationships', 'termmeta', 'posts', 'options'):
        setup.append(f'CREATE TEMPORARY TABLE {{prefix}}tax_probe_{table} LIKE {{prefix}}{table}')
        if table == 'options':
            setup.append(f'INSERT INTO {{prefix}}tax_probe_{table} SELECT * FROM {{prefix}}{table}')
        setup.append(f'ALTER TABLE {{prefix}}tax_probe_{table} RENAME TO {{prefix}}{table}')

    # Clear any stale *_children options inside the temp options table
    setup.append("DELETE FROM {prefix}options WHERE option_name LIKE '%_children'")

    # Terms:
    # Categories:
    #   10: News (slug=news, parent=0, count=2)
    #   11: World (slug=world, parent=10, count=1)
    #   12: Europe (slug=europe, parent=11, count=1)
    #   13: Tech & Science (slug=tech-science, parent=0, count=0)
    #   14: AI (slug=ai, parent=13, count=2)  -> empty parent 13 has non-empty child 14!
    #   15: EmptyCat (slug=empty-cat, parent=0, count=0)
    #   16: World Duplicate Leaf (slug=world, parent=13, count=0) -> wait, unique slug in WP or same slug under diff parent?
    #       Let's give 16 slug='sub-ai' under 14 (3-level: tech-science/ai/sub-ai) and 17 slug='cafe' (name='Café')
    # Tags:
    #   20: Rust (slug=rust, count=2)
    #   21: PHP (slug=php, count=1)
    #   22: EmptyTag (slug=empty-tag, count=0)
    #   23: Quotes "A" & <B> (slug=quotes-a-b, count=1)
    # Shared terms:
    #   30: SharedValid (slug=shared-valid) -> in BOTH 'category' (tt=130) AND 'post_tag' (tt=131)
    #   31: SharedOneInvalid (slug=shared-one-invalid) -> in 'category' (tt=132) AND 'bogus_tax' (tt=133)
    #   32: OnlyInvalid (slug=only-invalid) -> ONLY in 'bogus_tax' (tt=134)
    # Link categories:
    #   40: Blogroll (slug=blogroll, taxonomy=link_category, count=1)
    terms = [
        (10, 'News', 'news', 0),
        (11, 'World', 'world', 0),
        (12, 'Europe', 'europe', 0),
        (13, 'Tech & Science', 'tech-science', 0),
        (14, 'AI', 'ai', 0),
        (15, 'EmptyCat', 'empty-cat', 0),
        (16, 'Sub AI', 'sub-ai', 0),
        (17, 'Café', 'cafe', 0),
        (20, 'Rust', 'rust', 0),
        (21, 'PHP', 'php', 0),
        (22, 'EmptyTag', 'empty-tag', 0),
        (23, 'Quotes "A" & <B>', 'quotes-a-b', 0),
        (30, 'SharedValid', 'shared-valid', 0),
        (31, 'SharedOneInvalid', 'shared-one-invalid', 0),
        (32, 'OnlyInvalid', 'only-invalid', 0),
        (40, 'Blogroll', 'blogroll', 0),
    ]
    setup.append(
        'INSERT INTO {prefix}terms (term_id, name, slug, term_group) VALUES '
        + ','.join(f'({tid},{esc(n)},{esc(s)},{g})' for tid, n, s, g in terms)
    )

    tt = [
        (110, 10, 'category', 'Top news', 0, 2),
        (111, 11, 'category', 'World news', 10, 1),
        (112, 12, 'category', 'Europe desk', 11, 1),
        (113, 13, 'category', 'Tech & <b>Science</b>', 0, 0),
        (114, 14, 'category', 'AI stories', 13, 2),
        (115, 15, 'category', 'Nothing here', 0, 0),
        (116, 16, 'category', 'Deep child', 14, 0),
        (117, 17, 'category', 'Coffee & tea', 0, 1),
        (120, 20, 'post_tag', 'Rust lang', 0, 2),
        (121, 21, 'post_tag', 'PHP lang', 0, 1),
        (122, 22, 'post_tag', 'Unused tag', 0, 0),
        (123, 23, 'post_tag', 'Desc "quote" & <tag>', 0, 1),
        (130, 30, 'category', 'Shared cat', 0, 1),
        (131, 30, 'post_tag', 'Shared tag', 0, 1),
        (132, 31, 'category', 'Valid side', 0, 0),
        (133, 31, 'bogus_tax', 'Invalid side', 0, 0),
        (134, 32, 'bogus_tax', 'Only invalid', 0, 0),
        (140, 40, 'link_category', 'Blogroll links', 0, 1),
    ]
    setup.append(
        'INSERT INTO {prefix}term_taxonomy (term_taxonomy_id, term_id, taxonomy, description, parent, count) VALUES '
        + ','.join(f'({ttid},{tid},{esc(tax)},{esc(desc)},{parent},{cnt})' for ttid, tid, tax, desc, parent, cnt in tt)
    )

    # Posts & term_relationships (for _pad_term_counts and object queries)
    posts = [
        (1001, 'Post 1', 'post-1', 'publish', 'post'),
        (1002, 'Post 2', 'post-2', 'publish', 'post'),
        (1003, 'Post 3', 'post-3', 'publish', 'post'),
        (1004, 'Post 4', 'post-4', 'publish', 'post'),
        (1005, 'Draft 5', 'draft-5', 'draft', 'post'),
    ]
    setup.append(
        'INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,'
        'post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,'
        'post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,comment_count) VALUES '
        + ','.join(
            f"({pid},1,'2025-01-01 00:00:00','2025-01-01 00:00:00','body',{esc(t)},'',{esc(st)},'open','open','',{esc(sl)},'','','2025-01-01 00:00:00','2025-01-01 00:00:00','',0,'',0,{esc(pt)},'',0)"
            for pid, t, sl, st, pt in posts
        )
    )
    rels = [
        (1001, 110, 0),  # Post 1 -> News
        (1002, 110, 0),  # Post 2 -> News
        (1002, 111, 0),  # Post 2 -> World (shared with parent News: pad count should deduplicate!)
        (1003, 112, 0),  # Post 3 -> Europe (child of World -> child of News)
        (1004, 114, 0),  # Post 4 -> AI (child of empty Tech & Science)
        (1001, 114, 0),  # Post 1 -> AI
        (1005, 115, 0),  # Draft 5 -> EmptyCat (draft shouldn't count in _pad_term_counts)
        (1001, 120, 0),  # Post 1 -> Rust
        (1002, 120, 0),  # Post 2 -> Rust
        (1003, 121, 0),  # Post 3 -> PHP
        (1004, 123, 0),  # Post 4 -> Quotes
        (1001, 130, 0),  # Post 1 -> SharedValid (cat)
        (1001, 131, 0),  # Post 1 -> SharedValid (tag)
    ]
    setup.append(
        'INSERT INTO {prefix}term_relationships (object_id, term_taxonomy_id, term_order) VALUES '
        + ','.join(f'({oid},{ttid},{ord_})' for oid, ttid, ord_ in rels)
    )
    return setup


def term_class_calls():
    sample = {
        'term_id': 13,
        'name': 'Tech & "Science" <script>',
        'slug': 'tech-science',
        'term_group': 0,
        'term_taxonomy_id': 113,
        'taxonomy': 'category',
        'description': 'A & B "quoted" <b>bold</b>',
        'parent': 0,
        'count': 5,
    }
    calls = [
        {'fn': 'wp_term_construct', 'args': [{}]},
        {'fn': 'wp_term_construct', 'args': [sample]},
        {'fn': 'wp_term_construct', 'args': [{**sample, 'extra_prop': 'kept', 'term_id': '42'}]},
        {'fn': 'wp_term_to_array', 'args': [{}]},
        {'fn': 'wp_term_to_array', 'args': [{**sample, 'custom': 7}]},
        {'fn': 'wp_term_get', 'args': [sample, 'data']},
        {'fn': 'wp_term_get', 'args': [{**sample, 'term_id': '13', 'count': '5', 'extra': 'ignored'}, 'data']},
        {'fn': 'wp_term_get', 'args': [sample, 'nonexistent']},
    ]
    for mode in ('raw', 'edit', 'db', 'display', 'attribute', 'js', 'rss'):
        calls.append({'fn': 'wp_term_filter', 'args': [sample, mode]})
    # WP_Term::get_instance edge cases
    for tid, tax in [
        (0, None),
        (-5, None),
        (99999, None),
        (10, None),
        (10, 'category'),
        (10, 'post_tag'),
        (20, None),
        (20, 'post_tag'),
        (30, None),            # ambiguous_term_id
        (30, 'category'),      # disambiguated shared term (not cached!)
        (30, 'post_tag'),      # disambiguated shared term
        (31, None),            # shared with invalid tax -> returns valid one
        (31, 'category'),      # explicit valid side
        (31, 'bogus_tax'),     # explicit invalid tax -> WP_Error invalid_taxonomy
        (32, None),            # only invalid tax -> WP_Error invalid_taxonomy
        ('11', 'category'),    # string numeric id
    ]:
        calls.append({'fn': 'wp_term_get_instance', 'args': [tid, tax]})
    return calls


def taxonomy_class_calls():
    calls = [
        {'fn': 'wp_taxonomy_construct', 'args': ['genre', 'post', {}, False, '']},
        {'fn': 'wp_taxonomy_construct', 'args': ['genre', ['post', 'page', 'post'], {
            'hierarchical': True, 'public': True, 'show_in_rest': True, 'rest_base': 'genres',
            'description': 'Book genres', 'rewrite': {'slug': 'book-genre', 'hierarchical': True},
            'default_term': 'Fiction', 'capabilities': {'manage_terms': 'manage_genres'},
        }, False, '/%postname%/']},
        {'fn': 'wp_taxonomy_construct', 'args': ['hidden_tax', 'post', {
            'public': False, 'query_var': 'should_be_false', 'rewrite': False,
        }, False, '/%postname%/']},
        {'fn': 'wp_taxonomy_construct', 'args': ['admin_tax', 'post', {
            'public': False, 'publicly_queryable': True, 'show_ui': False, 'show_in_menu': True,
            'meta_box_cb': False, 'default_term': {'name': 'Default', 'slug': 'def'},
        }, False, '']},
        {'fn': 'wp_taxonomy_construct', 'args': ['pretty_rw_tax', 'post', {
            'rewrite': True, 'public': True,
        }, False, '/%postname%/']},
        {'fn': 'wp_taxonomy_construct', 'args': ['filtered_tax', 'post', {'public': True}, False, ''],
         'filter_patch_array': {'register_taxonomy_args': {'description': 'from_global'},
                                'register_filtered_tax_taxonomy_args': {'hierarchical': True}}},
        {'fn': 'wp_taxonomy_set_props', 'args': ['reprop', 'post', {'public': False}, ['page'], {'public': True, 'hierarchical': True, 'show_in_rest': True}, '/%postname%/']},
        # Rewrite rules add & remove
        {'fn': 'wp_taxonomy_rewrite_rules', 'args': ['genre', 'post', {'hierarchical': False, 'rewrite': {'slug': 'genre'}, 'query_var': 'genre_qv'}, '/%postname%/']},
        {'fn': 'wp_taxonomy_rewrite_rules', 'args': ['topic', 'post', {'hierarchical': True, 'rewrite': {'slug': 'topic', 'hierarchical': True, 'with_front': False, 'ep_mask': 512}}, '/blog/%postname%/']},
        {'fn': 'wp_taxonomy_rewrite_rules', 'args': ['no_qv_tax', 'post', {'query_var': False, 'rewrite': {'slug': 'nqv'}}, '/%postname%/']},
        {'fn': 'wp_taxonomy_rewrite_rules', 'args': ['no_rw_tax', 'post', {'rewrite': False, 'query_var': 'only_qv'}, '/%postname%/']},
        {'fn': 'wp_taxonomy_rewrite_rules', 'args': ['plain_perm_tax', 'post', {'rewrite': True}, '']},
        # Hooks add & remove
        {'fn': 'wp_taxonomy_hooks', 'args': ['genre']},
        {'fn': 'wp_taxonomy_hooks', 'args': ['category']},
        # REST controller
        {'fn': 'wp_taxonomy_rest_controller', 'args': ['no_rest', {'show_in_rest': False}]},
        {'fn': 'wp_taxonomy_rest_controller', 'args': ['with_rest', {'show_in_rest': True}]},
        {'fn': 'wp_taxonomy_rest_controller', 'args': ['custom_ctrl', {'show_in_rest': True, 'rest_controller_class': 'WP_REST_Terms_Controller'}]},
        {'fn': 'wp_taxonomy_rest_controller', 'args': ['bad_class', {'show_in_rest': True, 'rest_controller_class': 'No_Such_Controller_Class'}]},
        {'fn': 'wp_taxonomy_rest_controller', 'args': ['non_subclass', {'show_in_rest': True, 'rest_controller_class': 'WP_Term'}]},
        {'fn': 'wp_taxonomy_rest_controller', 'args': ['stdclass_ctrl', {'show_in_rest': True, 'rest_controller_class': 'stdClass'}]},
        # Default labels + reset
        {'fn': 'wp_taxonomy_default_labels', 'args': []},
    ]
    return calls


def tax_query_calls():
    queries = [
        [{'taxonomy': 'category', 'field': 'term_id', 'terms': [10, 11]}],
        {'relation': 'OR',
         '0': {'taxonomy': 'category', 'field': 'term_id', 'terms': [10]},
         '1': {'taxonomy': 'post_tag', 'field': 'slug', 'terms': ['rust']}},
        {'relation': 'AND',
         '0': {'taxonomy': 'category', 'field': 'slug', 'terms': ['news'], 'include_children': True},
         '1': {'taxonomy': 'post_tag', 'field': 'term_id', 'terms': [21], 'operator': 'NOT IN'}},
        [{'taxonomy': 'category', 'operator': 'EXISTS'}],
        [{'taxonomy': 'post_tag', 'operator': 'NOT EXISTS'}],
        [{'taxonomy': 'category', 'field': 'term_id', 'terms': [10, 11], 'operator': 'AND'}],
        [{'taxonomy': 'bogus_tax', 'field': 'term_id', 'terms': [1]}],
        [],
    ]
    calls = []
    for q in queries:
        calls.append({'fn': 'tax_query_get_sql_clauses', 'args': [q, 'wp_posts', 'ID']})
        calls.append({'fn': 'get_tax_sql', 'args': [q, 'custom_tbl', 'obj_id']})

    # Direct find_compatible_table_alias cases
    compat_cases = [
        ({'operator': 'IN'}, {'relation': 'OR', '0': {'taxonomy': 'category', 'terms': [1], 'operator': 'IN', 'alias': 'wp_term_relationships'}}),
        ({'operator': 'IN'}, {'relation': 'AND', '0': {'taxonomy': 'category', 'terms': [1], 'operator': 'IN', 'alias': 'tt1'}}),
        ({'operator': 'NOT IN'}, {'relation': 'OR', '0': {'taxonomy': 'category', 'terms': [1], 'operator': 'IN', 'alias': 'tt1'}}),
        ({'operator': 'IN'}, {'relation': 'OR', '0': {'taxonomy': 'category', 'terms': [1], 'operator': 'NOT IN', 'alias': 'tt1'}, '1': {'taxonomy': 'post_tag', 'terms': [2], 'operator': 'in', 'alias': 'tt-2.x'}}),
        ({'operator': 'IN'}, {'relation': 'OR', '0': {'taxonomy': 'category', 'terms': [1], 'operator': 'IN', 'alias': ''}}),
        ({'operator': 'IN'}, {'relation': 'OR', '0': {'relation': 'AND', '0': {'taxonomy': 'category', 'terms': [1], 'operator': 'IN', 'alias': 'nested'}}}),
        ({}, {'relation': 'OR'}),
    ]
    for clause, parent in compat_cases:
        calls.append({'fn': 'tax_query_find_compatible_table_alias', 'args': [clause, parent]})
    return calls


def category_calls():
    raw_obj = {'__class': 'stdClass', 'term_id': 13, 'name': 'Tech & "Science"', 'slug': 'tech-science',
               'term_group': 0, 'term_taxonomy_id': 113, 'taxonomy': 'category',
               'description': '<b>Desc</b> & more', 'parent': 10, 'count': 3}
    raw_arr = {k: v for k, v in raw_obj.items() if k != '__class'}
    calls = [
        # _make_cat_compat
        {'fn': '_make_cat_compat', 'args': [{'__class': 'WP_Term', **raw_arr}]},
        {'fn': '_make_cat_compat', 'args': [raw_obj]},
        {'fn': '_make_cat_compat', 'args': [raw_arr]},
        {'fn': '_make_cat_compat', 'args': [{'name': 'no_term_id'}]},
        {'fn': '_make_cat_compat', 'args': [{'__class': 'WP_Error', 'errors': {'bad': ['err']}}]},
        {'fn': '_make_cat_compat', 'args': [None]},
        # sanitize_category & sanitize_category_field
        {'fn': 'sanitize_category', 'args': [raw_arr, 'display']},
        {'fn': 'sanitize_category', 'args': [raw_arr, 'edit']},
        {'fn': 'sanitize_category', 'args': [raw_obj, 'attribute']},
        {'fn': 'sanitize_category', 'args': [raw_obj, 'raw']},
        {'fn': 'sanitize_category_field', 'args': ['name', 'Tech & "Science"', 13, 'display']},
        {'fn': 'sanitize_category_field', 'args': ['name', 'Tech & "Science"', 13, 'attribute']},
        {'fn': 'sanitize_category_field', 'args': ['name', 'Tech & "Science"', 13, 'js']},
        {'fn': 'sanitize_category_field', 'args': ['term_id', '13', 13, 'raw']},
        {'fn': 'sanitize_category_field', 'args': ['parent', '10', 13, 'db']},
        # get_category
        {'fn': 'get_category', 'args': [10, 'OBJECT', 'raw']},
        {'fn': 'get_category', 'args': [13, 'OBJECT', 'display']},
        {'fn': 'get_category', 'args': [13, 'ARRAY_A', 'raw']},
        {'fn': 'get_category', 'args': [13, 'ARRAY_N', 'raw']},
        {'fn': 'get_category', 'args': [0, 'OBJECT', 'raw']},
        {'fn': 'get_category', 'args': [99999, 'OBJECT', 'raw']},
        {'fn': 'get_category', 'args': [20, 'OBJECT', 'raw']},  # tag id queried as category -> null
        # get_tag
        {'fn': 'get_tag', 'args': [20, 'OBJECT', 'raw']},
        {'fn': 'get_tag', 'args': [23, 'OBJECT', 'display']},
        {'fn': 'get_tag', 'args': [20, 'ARRAY_A', 'raw']},
        {'fn': 'get_tag', 'args': [20, 'ARRAY_N', 'raw']},
        {'fn': 'get_tag', 'args': [0, 'OBJECT', 'raw']},
        {'fn': 'get_tag', 'args': [10, 'OBJECT', 'raw']},  # category id queried as post_tag -> null
        # get_cat_name & get_cat_ID
        {'fn': 'get_cat_name', 'args': [10]},
        {'fn': 'get_cat_name', 'args': [13]},
        {'fn': 'get_cat_name', 'args': [0]},
        {'fn': 'get_cat_name', 'args': [99999]},
        {'fn': 'get_cat_name', 'args': [20]},
        {'fn': 'get_cat_ID', 'args': ['News']},
        {'fn': 'get_cat_ID', 'args': ['Europe']},
        {'fn': 'get_cat_ID', 'args': ['Café']},
        {'fn': 'get_cat_ID', 'args': ['NoSuchCat']},
        {'fn': 'get_cat_ID', 'args': ['']},
        # get_category_by_slug
        {'fn': 'get_category_by_slug', 'args': ['news']},
        {'fn': 'get_category_by_slug', 'args': ['tech-science']},
        {'fn': 'get_category_by_slug', 'args': ['rust']},  # tag slug -> false
        {'fn': 'get_category_by_slug', 'args': ['missing']},
        {'fn': 'get_category_by_slug', 'args': ['']},
        # get_category_by_path
        {'fn': 'get_category_by_path', 'args': ['news', True, 'OBJECT']},
        {'fn': 'get_category_by_path', 'args': ['/news/world/', True, 'OBJECT']},
        {'fn': 'get_category_by_path', 'args': ['news/world/europe', True, 'OBJECT']},
        {'fn': 'get_category_by_path', 'args': ['news/world/europe', True, 'ARRAY_A']},
        {'fn': 'get_category_by_path', 'args': ['news/world/europe', True, 'ARRAY_N']},
        {'fn': 'get_category_by_path', 'args': ['tech-science/ai/sub-ai', True, 'OBJECT']},
        {'fn': 'get_category_by_path', 'args': ['wrong/europe', True, 'OBJECT']},
        {'fn': 'get_category_by_path', 'args': ['wrong/europe', False, 'OBJECT']},
        {'fn': 'get_category_by_path', 'args': ['wrong/europe', False, 'ARRAY_A']},
        {'fn': 'get_category_by_path', 'args': ['NEWS/WORLD', True, 'OBJECT']},
        {'fn': 'get_category_by_path', 'args': ['missing/path', False, 'OBJECT']},
        # cat_is_ancestor_of
        {'fn': 'cat_is_ancestor_of', 'args': [10, 11]},
        {'fn': 'cat_is_ancestor_of', 'args': [10, 12]},
        {'fn': 'cat_is_ancestor_of', 'args': [11, 12]},
        {'fn': 'cat_is_ancestor_of', 'args': [12, 10]},
        {'fn': 'cat_is_ancestor_of', 'args': [10, 10]},
        {'fn': 'cat_is_ancestor_of', 'args': [13, 16]},
        {'fn': 'cat_is_ancestor_of', 'args': [10, 14]},
        {'fn': 'cat_is_ancestor_of', 'args': [999, 12]},
        # get_categories (with hooks and back-compat)
        {'fn': 'get_categories', 'args': ['']},
        {'fn': 'get_categories', 'args': [{'hide_empty': False, 'orderby': 'term_id'}]},
        {'fn': 'get_categories', 'args': [{'child_of': 10, 'hide_empty': False, 'orderby': 'term_id'}]},
        {'fn': 'get_categories', 'args': [{'parent': 0, 'hide_empty': False, 'orderby': 'name'}]},
        {'fn': 'get_categories', 'args': [{'pad_counts': True, 'hide_empty': False, 'orderby': 'term_id'}]},
        {'fn': 'get_categories', 'args': [{'taxonomy': 'bogus_tax'}]},
        {'fn': 'get_categories', 'args': [{'type': 'link', 'hide_empty': False}]},
        {'fn': 'get_categories', 'args': [{'hide_empty': False}],
         'filters': {'get_categories_taxonomy': 'post_tag'}, 'record_hooks': ['get_categories_taxonomy']},
        # get_tags (with hook)
        {'fn': 'get_tags', 'args': ['']},
        {'fn': 'get_tags', 'args': [{'hide_empty': False, 'orderby': 'term_id'}]},
        {'fn': 'get_tags', 'args': [{'search': 'rust'}]},
        {'fn': 'get_tags', 'args': [{'search': 'no_such_tag_xyz'}]},
        {'fn': 'get_tags', 'args': [{'hide_empty': False, 'orderby': 'term_id'}], 'record_hooks': ['get_tags']},
        # Cache functions + hooks
        {'fn': 'clean_category_cache', 'args': [10], 'record_hooks': ['clean_term_cache', 'clean_taxonomy_cache']},
        {'fn': 'clean_term_cache', 'args': [[10, 11], 'category', True, [10, 11, 12]],
         'record_hooks': ['clean_term_cache', 'clean_taxonomy_cache']},
        {'fn': 'clean_term_cache', 'args': [[10], 'category', False, [10, 11]],
         'record_hooks': ['clean_term_cache', 'clean_taxonomy_cache']},
        {'fn': 'clean_term_cache', 'args': [[110, 120], '', True, [10, 20, 11]],
         'record_hooks': ['clean_term_cache', 'clean_taxonomy_cache']},
        {'fn': 'clean_taxonomy_cache', 'args': ['category'], 'record_hooks': ['clean_taxonomy_cache']},
        {'fn': 'clean_taxonomy_cache', 'args': ['post_tag'], 'record_hooks': ['clean_taxonomy_cache']},
        # _prime_term_caches, _pad_term_counts, get_term hook
        {'fn': '_prime_term_caches', 'args': [[10, 11, 20, 99999]]},
        {'fn': '_pad_term_counts', 'args': ['category']},
        {'fn': '_pad_term_counts', 'args': ['post_tag']},
        {'fn': 'get_term', 'args': [10, 'category', 'OBJECT', 'raw'], 'record_hooks': ['get_term', 'get_category']},
        {'fn': 'get_term_by', 'args': ['term_taxonomy_id', 112, '', 'OBJECT', 'raw']},
        {'fn': 'get_term_by', 'args': ['id', 11, 'category', 'ARRAY_A', 'display']},
        {'fn': 'get_terms', 'args': ['category', {'hide_empty': False, 'fields': 'ids', 'orderby': 'term_id'}],
         'record_hooks': ['get_terms']},
    ]
    return calls


def run_suite(suite, native, root, local, binary, config, selected, calls):
    if selected is not None and selected != suite:
        return []
    payload = {'setup': dataset(), 'calls': calls}
    inputs = local / f'taxonomy-api-{suite.replace(":", "-")}-{os.getpid()}.json'
    inputs.write_text(json.dumps(payload))
    try:
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/taxonomy-api-check.php'), str(inputs)))
        result = subprocess.run([str(binary), 'taxonomy-api-check', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=600)
    finally:
        inputs.unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError(f'taxonomy-api-check failed: {result.stderr}')
    actual = json.loads(result.stdout)
    differences = []
    for call, want, got in zip(calls, expected, actual):
        if want != got:
            differences.append({'call': call, 'reference': want, 'wprs': got})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    return [{
        'id': suite,
        'kind': 'taxonomy-api',
        'passed': not differences,
        'programs': len(calls),
        'differences': differences[:int(os.environ.get('WPRS_DIFF_LIMIT', 25))],
    }]


def cases(native, root, local, binary, config, selected, fetch=None):
    return (
        run_suite('taxonomy-api:term-class', native, root, local, binary, config, selected, term_class_calls())
        + run_suite('taxonomy-api:taxonomy-class', native, root, local, binary, config, selected, taxonomy_class_calls())
        + run_suite('taxonomy-api:tax-query', native, root, local, binary, config, selected, tax_query_calls())
        + run_suite('taxonomy-api:category', native, root, local, binary, config, selected, category_calls())
    )
