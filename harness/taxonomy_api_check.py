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
    for table in ('terms', 'term_taxonomy', 'term_relationships', 'termmeta', 'posts', 'postmeta', 'options', 'links'):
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
    setup.append(
        'INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,'
        'post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,'
        'post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,comment_count) VALUES '
        + ','.join(
            f"({pid},1,'2025-01-01 00:00:00','2025-01-01 00:00:00','body','Page {pid}','','publish','open','open','','page-{pid}','','','2025-01-01 00:00:00','2025-01-01 00:00:00','',{par},'',0,'page','',0)"
            for pid, par in [(1006, 0), (1007, 1006), (1008, 1007), (1009, 1010), (1010, 1009), (1011, 1011)]
        )
    )
    setup.append(
        'INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,'
        'post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,'
        'post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,comment_count) VALUES '
        "(1012,1,'2025-03-05 00:00:00','2025-03-05 00:00:00','a<!--nextpage-->b<!--nextpage-->c','Num','','publish','open','open','','2025','','','2025-03-05 00:00:00','2025-03-05 00:00:00','',0,'',0,'post','',0),"
        "(1013,1,'2024-07-01 00:00:00','2024-07-01 00:00:00','single page','Num2','','publish','open','open','','07','','','2024-07-01 00:00:00','2024-07-01 00:00:00','',0,'',0,'post','',0)"
    )
    def php_ser(v):
        if isinstance(v, dict):
            return 'a:%d:{' % len(v) + ''.join(php_ser(k) + php_ser(x) for k, x in v.items()) + '}'
        if isinstance(v, int):
            return 'i:%d;' % v
        b = v.encode()
        return 's:%d:"%s";' % (len(b), v)
    jpeg_meta = {'width': 1000, 'height': 800, 'file': '2025/01/a.jpg', 'sizes': {
        'thumbnail': {'file': 'a-150x150.jpg', 'width': 150, 'height': 150, 'mime-type': 'image/jpeg'},
        'medium': {'file': 'a-300x240.jpg', 'width': 300, 'height': 240, 'mime-type': 'image/jpeg'},
        'medium_large': {'file': 'a-768x614.jpg', 'width': 768, 'height': 614, 'mime-type': 'image/jpeg'}},
        'image_meta': {'aperture': '0', 'credit': ''}}
    png_meta = {'width': 64, 'height': 48, 'file': '2025/01/b.png', 'sizes': {}}
    att_rows = [(2001, 'a', 'image/jpeg', '2025/01/a.jpg', jpeg_meta, 1001), (2002, 'b', 'image/png', '2025/01/b.png', png_meta, 0),
                (2003, 'c', 'application/pdf', '2025/01/c.pdf', None, 1001), (2004, 'd', 'image/jpeg', '2025/01/d.jpg', None, 0)]
    setup.append(
        'INSERT INTO {prefix}posts (ID,post_author,post_date,post_date_gmt,post_content,post_title,post_excerpt,'
        'post_status,comment_status,ping_status,post_password,post_name,to_ping,pinged,post_modified,'
        'post_modified_gmt,post_content_filtered,post_parent,guid,menu_order,post_type,post_mime_type,comment_count) VALUES '
        + ','.join(
            f"({pid},1,'2025-01-01 00:00:00','2025-01-01 00:00:00','','Att {nm}','','inherit','open','closed','','att-{nm}','','','2025-01-01 00:00:00','2025-01-01 00:00:00','',{parent},'http://127.0.0.1:8081/wp-content/uploads/{rel}',0,'attachment',{esc(mime)},0)"
            for pid, nm, mime, rel, _, parent in att_rows
        )
        + ",(2009,1,'2025-01-01 00:00:00','2025-01-01 00:00:00','[gallery ids=\"2001\"]','Gallery Post','','publish','open','open','','gallery-post','','','2025-01-01 00:00:00','2025-01-01 00:00:00','',0,'',0,'post','',0)"
    )
    for pid, nm, mime, rel, meta, _ in att_rows:
        setup.append(f"-- both:INSERT INTO {{prefix}}postmeta (post_id, meta_key, meta_value) VALUES ({pid}, '_wp_attached_file', {esc(rel)})")
        if meta is not None:
            setup.append(f"-- php:INSERT INTO {{prefix}}postmeta (post_id, meta_key, meta_value) VALUES ({pid}, '_wp_attachment_metadata', {esc(php_ser(meta))})")
            setup.append(f"-- rust:INSERT INTO {{prefix}}postmeta (post_id, meta_key, meta_value) VALUES ({pid}, '_wp_attachment_metadata', {esc(json.dumps(meta, separators=(',', ':')))})")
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
        {'fn': 'sanitize_category_field', 'args': ['slug', 'Hello World', 13, 'db'], 'record_hooks': ['pre_category_nicename']},
        {'fn': 'sanitize_category_field', 'args': ['slug', 'Hello World', 13, 'db'],
         'filters': {'pre_category_nicename': 'filtered-slug'}},
        {'fn': 'sanitize_category_field', 'args': ['slug', 'Hello World', 13, 'display']},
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


def term_meta_calls():
    meta_hooks = ['add_term_meta', 'added_term_meta', 'update_term_meta', 'updated_term_meta',
                  'delete_term_meta', 'deleted_term_meta']
    calls = [
        {'fn': 'wp_term_is_shared', 'args': [30]},
        {'fn': 'wp_term_is_shared', 'args': [31]},
        {'fn': 'wp_term_is_shared', 'args': [32]},
        {'fn': 'wp_term_is_shared', 'args': [10]},
        {'fn': 'wp_term_is_shared', 'args': [99999]},
        {'fn': 'wp_term_is_shared', 'args': [0]},
        {'fn': 'has_term_meta', 'args': [10]},
        {'fn': 'has_term_meta', 'args': [0]},
        {'fn': 'get_term_meta', 'args': [10, '', False]},
        {'fn': 'get_term_meta', 'args': [10, 'color', True]},
        {'fn': 'get_term_meta', 'args': [10, 'color', False]},
        {'fn': 'get_term_meta', 'args': [0, 'color', True]},
        {'fn': 'get_term_meta', 'args': [-1, 'color', True]},
        {'fn': 'get_term_meta', 'args': ['abc', 'color', True]},
        # add (hooks, unique, arrays, slashes)
        {'fn': 'add_term_meta', 'args': [10, 'color', 'red', False], 'record_hooks': meta_hooks},
        {'fn': 'add_term_meta', 'args': [10, 'color', 'blue', False], 'record_hooks': meta_hooks},
        {'fn': 'add_term_meta', 'args': [10, 'color', 'green', True], 'record_hooks': meta_hooks},
        {'fn': 'add_term_meta', 'args': [10, 'size', 12, True], 'record_hooks': meta_hooks},
        {'fn': 'add_term_meta', 'args': [11, 'list', ['a', 'b', {'k': 1}], False], 'record_hooks': meta_hooks},
        {'fn': 'add_term_meta', 'args': [11, 'slash', 'back\\slash "q"', False]},
        {'fn': 'add_term_meta', 'args': [11, 'empty', '', False]},
        {'fn': 'add_term_meta', 'args': [11, 'flag', True, False]},
        {'fn': 'add_term_meta', 'args': [11, 'nothing', None, False]},
        {'fn': 'add_term_meta', 'args': [0, 'color', 'x', False]},
        {'fn': 'add_term_meta', 'args': ['', 'color', 'x', False]},
        {'fn': 'add_term_meta', 'args': [10, '', 'x', False]},
        {'fn': 'add_term_meta', 'args': [99999, 'color', 'x', False]},
        {'fn': 'add_term_meta', 'args': [20, 'hook_blocked', 'x', False], 'filters': {'add_term_metadata': 777}},
        {'fn': 'add_term_meta', 'args': [21, '_private', 'x', False]},
        # reads after writes
        {'fn': 'has_term_meta', 'args': [10]},
        {'fn': 'has_term_meta', 'args': [11]},
        {'fn': 'has_term_meta', 'args': [20]},
        {'fn': 'get_term_meta', 'args': [10, '', False]},
        {'fn': 'get_term_meta', 'args': [10, 'color', True]},
        {'fn': 'get_term_meta', 'args': [10, 'color', False]},
        {'fn': 'get_term_meta', 'args': [10, 'size', True]},
        {'fn': 'get_term_meta', 'args': [11, 'list', True]},
        {'fn': 'get_term_meta', 'args': [11, 'slash', True]},
        {'fn': 'get_term_meta', 'args': [11, 'empty', True]},
        {'fn': 'get_term_meta', 'args': [11, 'flag', True]},
        {'fn': 'get_term_meta', 'args': [11, 'nothing', False]},
        {'fn': 'get_term_meta', 'args': [10, 'missing', True]},
        {'fn': 'get_term_meta', 'args': [10, 'missing', False]},
        {'fn': 'get_term_meta', 'args': [10, 'color', True], 'filters': {'get_term_metadata': 'filtered'}},
        {'fn': 'update_termmeta_cache', 'args': [[10, 11, 20]]},
        {'fn': 'update_termmeta_cache', 'args': [[]]},
        {'fn': 'update_termmeta_cache', 'args': [[10, 10, 0]]},
        # update
        {'fn': 'update_term_meta', 'args': [10, 'size', 24], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [10, 'size', 24], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [10, 'color', 'purple', 'red'], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [10, 'color', 'cyan', 'nonexistent'], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [10, 'color', 'orange'], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [20, 'fresh', 'new'], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [20, 'fresh_arr', ['x', 'y']], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [20, 'fresh_arr', ['x', 'y']], 'record_hooks': meta_hooks},
        {'fn': 'update_term_meta', 'args': [0, 'z', 1]},
        {'fn': 'update_term_meta', 'args': [20, '', 1]},
        {'fn': 'update_term_meta', 'args': [20, 'fresh', 'blocked'], 'filters': {'update_term_metadata': 5}},
        {'fn': 'get_term_meta', 'args': [10, '', False]},
        {'fn': 'get_term_meta', 'args': [20, '', False]},
        # delete
        {'fn': 'delete_term_meta', 'args': [10, 'color', 'purple'], 'record_hooks': meta_hooks},
        {'fn': 'delete_term_meta', 'args': [10, 'color', 'nonexistent'], 'record_hooks': meta_hooks},
        {'fn': 'delete_term_meta', 'args': [10, 'color'], 'record_hooks': meta_hooks},
        {'fn': 'delete_term_meta', 'args': [10, 'color'], 'record_hooks': meta_hooks},
        {'fn': 'delete_term_meta', 'args': [10, 'size', 24], 'record_hooks': meta_hooks},
        {'fn': 'delete_term_meta', 'args': [0, 'size']},
        {'fn': 'delete_term_meta', 'args': [10, '']},
        {'fn': 'delete_term_meta', 'args': [20, 'fresh'], 'filters': {'delete_term_metadata': 9}},
        {'fn': 'delete_term_meta', 'args': [20, 'fresh_arr', ['x', 'y']]},
        {'fn': 'get_term_meta', 'args': [10, '', False]},
        {'fn': 'get_term_meta', 'args': [20, '', False]},
        {'fn': 'has_term_meta', 'args': [10]},
    ]
    return calls


def object_term_calls():
    ot_hooks = ['wp_get_object_terms', 'get_object_terms', 'wp_get_object_terms_args']
    calls = []
    for objs, tax, args in [
        (1001, 'category', {}),
        (1001, ['category', 'post_tag'], {}),
        ([1001, 1002], 'category', {'fields': 'all_with_object_id'}),
        ([1001, 1002, 1003], ['category', 'post_tag'], {'fields': 'all_with_object_id', 'orderby': 'term_id'}),
        (1001, 'category', {'fields': 'ids'}),
        (1001, 'category', {'fields': 'names'}),
        (1001, 'category', {'fields': 'slugs'}),
        (1001, 'category', {'fields': 'tt_ids'}),
        (1001, 'category', {'fields': 'id=>parent'}),
        (1001, 'category', {'fields': 'id=>name'}),
        (1001, 'category', {'fields': 'id=>slug'}),
        (1001, 'category', {'orderby': 'term_id', 'order': 'DESC'}),
        (1001, 'category', {'orderby': 'name', 'order': 'ASC'}),
        (1002, 'category', {'orderby': 'term_order'}),
        (1001, 'post_tag', {'orderby': 'count', 'order': 'DESC'}),
        (1005, 'category', {}),
        (1005, 'post_tag', {}),
        (99999, 'category', {}),
        ([], 'category', {}),
        ([1001], [], {}),
        (1001, 'bogus_tax', {}),
        (1001, ['category', 'bogus_tax'], {}),
        (0, 'category', {}),
        ('1001', 'category', {'fields': 'ids'}),
        (1001, 'category', {'update_term_meta_cache': False}),
        (1001, 'category', {'fields': 'ids', 'orderby': 'none'}),
        (1001, 'link_category', {}),
        (1001, 'category', {'hide_empty': True, 'fields': 'ids'}),
        ([1001, 1002], 'category', {'fields': 'ids'}),
        (1001, 'category', {'fields': 'all', 'orderby': 'slug'}),
    ]:
        calls.append({'fn': 'wp_get_object_terms', 'args': [objs, tax, args]})
    calls.append({'fn': 'wp_get_object_terms', 'args': [1001, 'category', {}], 'record_hooks': ot_hooks})
    calls.append({'fn': 'wp_get_object_terms', 'args': [[1001, 1002], ['category', 'post_tag'], {'fields': 'ids'}],
                  'record_hooks': ot_hooks})
    calls.append({'fn': 'wp_get_object_terms', 'args': [1001, 'bogus_tax', {}], 'record_hooks': ot_hooks})
    calls.append({'fn': 'wp_get_object_terms', 'args': [1001, 'category', {}],
                  'filters': {'wp_get_object_terms_args': {'fields': 'ids'}}, 'record_hooks': ['wp_get_object_terms_args']})
    for term_ids, taxes, args in [
        (10, 'category', {}),
        ([10, 11], 'category', {}),
        ([10, 11], 'category', {'order': 'DESC'}),
        (20, 'post_tag', {}),
        ([20, 21, 23], ['post_tag'], {'order': 'DESC'}),
        (20, ['category', 'post_tag'], {}),
        (30, ['category', 'post_tag'], {}),
        (110, 'category', {}),
        (99999, 'category', {}),
        ([], 'category', {}),
        (10, 'bogus_tax', {}),
        ('10', 'category', {}),
        (10, [], {}),
        ([10, 14], 'category', {'order': 'asc'}),
        ([10, 14], 'category', {'order': 'sideways'}),
    ]:
        calls.append({'fn': 'get_objects_in_term', 'args': [term_ids, taxes, args]})
    calls.append({'fn': 'get_objects_in_term', 'args': [10, 'category', {}], 'record_hooks': ['get_objects_in_term']})
    calls.append({'fn': 'get_objects_in_term', 'args': [10, 'category', {}],
                  'filters': {'get_objects_in_term': [5, 6]}})
    for obj, tax, terms in [
        (1001, 'category', 10),
        (1001, 'category', 'news'),
        (1001, 'category', 'News'),
        (1001, 'category', [10, 11]),
        (1001, 'category', [11, 12]),
        (1001, 'category', ['world', 'europe']),
        (1002, 'category', [10]),
        (1002, 'category', 111),
        (1003, 'category', 'europe'),
        (1003, 'category', 10),
        (1001, 'post_tag', 'rust'),
        (1001, 'post_tag', 20),
        (1001, 'post_tag', 21),
        (1001, 'category', 130),
        (1001, 'category', 30),
        (1001, 'bogus_tax', 10),
        (99999, 'category', 10),
        (0, 'category', 10),
        (1001, 'category', None),
        (1001, 'category', ''),
        (1001, 'category', []),
        (1001, 'category', 0),
        ('1001', 'category', '10'),
        (1001, 'category', 'nonexistent-term'),
        (1001, 'category', [999, 'news']),
    ]:
        calls.append({'fn': 'is_object_in_term', 'args': [obj, tax, terms]})
    calls.append({'fn': 'is_object_in_term', 'args': [1001, 'category', 10], 'record_hooks': ['get_object_terms']})
    return calls


def slug_link_calls():
    link_hooks = ['pre_term_link', 'term_link', 'category_link', 'tag_link']
    calls = []
    for term, tax, parent in [
        (10, 'category', None),
        (10, '', None),
        ('10', 'category', None),
        ('news', 'category', None),
        ('News', 'category', None),
        ('NEWS', 'category', None),
        ('world', 'category', 10),
        ('world', 'category', 11),
        ('world', 'category', 0),
        (11, 'category', 10),
        (11, 'category', 99),
        ('europe', 'category', 11),
        ('Café', 'category', None),
        ('cafe', 'category', None),
        ('rust', 'post_tag', None),
        ('Rust', 'post_tag', None),
        ('rust', 'category', None),
        (20, 'post_tag', None),
        (20, 'category', None),
        (110, 'category', None),
        (0, 'category', None),
        ('', 'category', None),
        (None, 'category', None),
        (' ', 'category', None),
        ('  news  ', 'category', None),
        ('missing', 'category', None),
        (99999, 'category', None),
        (-3, 'category', None),
        ('shared-valid', 'category', None),
        ('shared-valid', 'post_tag', None),
        (30, 'category', None),
        (30, 'bogus_tax', None),
        ('shared-valid', '', None),
        ('news', 'bogus_tax', None),
        ('Quotes "A" & <B>', 'post_tag', None),
        ('quotes-a-b', 'post_tag', None),
        (10, 'category', ''),
        (10, 'category', 0),
    ]:
        calls.append({'fn': 'term_exists', 'args': [term, tax, parent]})
    calls.append({'fn': 'term_exists', 'args': ['news', 'category'],
                  'record_hooks': ['term_exists_default_query_args']})
    calls.append({'fn': 'term_exists', 'args': ['news', 'category'],
                  'filters': {'term_exists_default_query_args': {'hide_empty': True}}})
    # wp_unique_term_slug
    def tobj(taxonomy, parent=0, term_id=0, name='x', slug=''):
        return {'__class': 'stdClass', 'taxonomy': taxonomy, 'parent': parent, 'term_id': term_id,
                'name': name, 'slug': slug}
    for slug, term in [
        ('free-slug', tobj('category')),
        ('news', tobj('category')),
        ('news', tobj('category', 0, 10)),
        ('news', tobj('category', 11, 0)),
        ('news', tobj('category', 11, 55)),
        ('world', tobj('category', 10, 0)),
        ('world', tobj('category', 13, 0)),
        ('world', tobj('category', 0, 0)),
        ('world-2', tobj('category', 10, 0)),
        ('rust', tobj('post_tag')),
        ('rust', tobj('post_tag', 0, 20)),
        ('rust', tobj('post_tag', 0, 99)),
        ('rust', tobj('category')),
        ('shared-valid', tobj('post_tag')),
        ('europe', tobj('category', 11, 0)),
        ('europe', tobj('category', 12, 0)),
        ('news', tobj('category', 0, 0, 'News')),
        ('', tobj('category')),
    ]:
        calls.append({'fn': 'wp_unique_term_slug', 'args': [slug, term]})
    calls.append({'fn': 'wp_unique_term_slug', 'args': ['news', tobj('category')],
                  'record_hooks': ['wp_unique_term_slug_is_bad_slug', 'wp_unique_term_slug']})
    calls.append({'fn': 'wp_unique_term_slug', 'args': ['free-slug', tobj('category')],
                  'record_hooks': ['wp_unique_term_slug_is_bad_slug', 'wp_unique_term_slug']})
    calls.append({'fn': 'wp_unique_term_slug', 'args': ['free-slug', tobj('category')],
                  'filters': {'wp_unique_term_slug_is_bad_slug': True}})
    # term links
    for term, tax in [
        (10, 'category'), (11, 'category'), (12, 'category'), (20, 'post_tag'), ('rust', 'post_tag'),
        ('news', 'category'), (10, ''), (20, ''), (23, 'post_tag'), (40, 'link_category'),
        (10, 'post_tag'), (99999, 'category'), (0, 'category'), ('missing', 'category'),
        (10, 'bogus_tax'), (30, 'category'), (30, 'post_tag'), (17, 'category'),
        ({'__class': 'WP_Term', 'term_id': 11, 'name': 'World', 'slug': 'world', 'term_group': 0,
          'term_taxonomy_id': 111, 'taxonomy': 'category', 'description': '', 'parent': 10, 'count': 1}, 'category'),
        ({'__class': 'WP_Error', 'errors': {'bad': ['x']}}, 'category'),
    ]:
        calls.append({'fn': 'get_term_link', 'args': [term, tax]})
    calls.append({'fn': 'get_term_link', 'args': [10, 'category'], 'record_hooks': link_hooks})
    calls.append({'fn': 'get_term_link', 'args': [20, 'post_tag'], 'record_hooks': link_hooks})
    calls.append({'fn': 'get_term_link', 'args': [40, 'link_category'], 'record_hooks': link_hooks})
    calls.append({'fn': 'get_term_link', 'args': [10, 'category'], 'filters': {'pre_term_link': '/custom/%category%'}})
    # taxonomies of a post
    for post in [1001, 1005, 99999, 0, '1002', {'__class': 'stdClass', 'ID': 1001, 'post_type': 'post'},
                 {'__class': 'stdClass', 'ID': 5, 'post_type': 'page'},
                 {'__class': 'stdClass', 'ID': 5, 'post_type': 'attachment'},
                 {'__class': 'stdClass', 'ID': 5, 'post_type': 'nav_menu_item'}]:
        calls.append({'fn': 'get_post_taxonomies', 'args': [post]})
    for post, args in [
        (1001, {}),
        (1002, {}),
        (1003, {'template': '%s -> %l', 'term_template': '<i>%2$s</i>'}),
        (1004, {'template': '<b>%s</b>: %l.', 'term_template': '<a href="%1$s">%2$s</a>'}),
        (1001, {'term_template': '%2$s'}),
        (1005, {}),
        (99999, {}),
        (1001, {'template': '%s'}),
        (1001, {'term_template': '[%1$s|%2$s]'}),
        (0, {}),
    ]:
        calls.append({'fn': 'get_the_taxonomies', 'args': [post, args]})
    calls.append({'fn': 'get_the_taxonomies', 'args': [1001, {}], 'record_hooks': link_hooks})
    for args in [{'post': 1001}, {'post': 1002, 'before': '<p>', 'sep': '; ', 'after': '</p>'},
                 {'post': 1003, 'template': '%s -- %l'}, {'post': 1005}, {'post': 99999}]:
        calls.append({'fn': 'the_taxonomies', 'args': [args]})
    calls.append({'fn': 'wp_term_query_helpers',
                  'args': [['ASC', 'asc', 'DESC', 'desc', '', None, 'bogus', ['ASC'], 5, True],
                           ['rust', '50% off', 'a_b', "o'neil", 'back\\slash', '', 'a%b_c']]})
    return calls


def term_query_calls():
    calls = []
    hooks = ['parse_term_query', 'pre_get_terms', 'terms_pre_query', 'terms_clauses', 'get_terms_orderby',
             'get_terms_fields', 'get_terms_args', 'get_terms_defaults', 'list_terms_exclusions', 'get_terms']
    base = {'hide_empty': False, 'orderby': 'term_id'}
    queries = [
        {'taxonomy': 'category', **base},
        {'taxonomy': ['category', 'post_tag'], **base},
        {'taxonomy': 'post_tag', 'hide_empty': True, 'orderby': 'name'},
        {'taxonomy': 'category', **base, 'fields': 'ids'},
        {'taxonomy': 'category', **base, 'fields': 'names'},
        {'taxonomy': 'category', **base, 'fields': 'slugs'},
        {'taxonomy': 'category', **base, 'fields': 'tt_ids'},
        {'taxonomy': 'category', **base, 'fields': 'id=>parent'},
        {'taxonomy': 'category', **base, 'fields': 'id=>name'},
        {'taxonomy': 'category', **base, 'fields': 'id=>slug'},
        {'taxonomy': 'category', **base, 'fields': 'count'},
        {'taxonomy': 'category', **base, 'number': 3},
        {'taxonomy': 'category', **base, 'number': 3, 'offset': 2},
        {'taxonomy': 'category', **base, 'order': 'DESC'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'name'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'slug', 'order': 'DESC'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'count'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'description'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'parent'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'term_group'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'include', 'include': [14, 10, 11]},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'slug__in', 'slug': ['news', 'europe', 'ai']},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'none'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'id'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'bogus_col'},
        {'taxonomy': 'category', **base, 'include': [10, 11, 12]},
        {'taxonomy': 'category', **base, 'exclude': [10, 11]},
        {'taxonomy': 'category', **base, 'exclude_tree': [10]},
        {'taxonomy': 'category', **base, 'exclude': [10], 'exclude_tree': [13]},
        {'taxonomy': 'category', **base, 'include': [10], 'exclude': [11]},
        {'taxonomy': 'category', **base, 'name': 'News'},
        {'taxonomy': 'category', **base, 'name': ['News', 'AI']},
        {'taxonomy': 'category', **base, 'slug': 'world'},
        {'taxonomy': 'category', **base, 'slug': ['world', 'ai']},
        {'taxonomy': 'category', **base, 'term_taxonomy_id': [110, 112]},
        {'taxonomy': 'category', **base, 'term_taxonomy_id': 114},
        {'taxonomy': 'category', **base, 'parent': 0},
        {'taxonomy': 'category', **base, 'parent': 10},
        {'taxonomy': 'category', **base, 'child_of': 10},
        {'taxonomy': 'category', **base, 'child_of': 13},
        {'taxonomy': 'category', **base, 'child_of': 99999},
        {'taxonomy': 'category', **base, 'childless': True},
        {'taxonomy': 'category', **base, 'hierarchical': False},
        {'taxonomy': 'category', 'hide_empty': True, 'orderby': 'term_id'},
        {'taxonomy': 'category', 'hide_empty': True, 'orderby': 'term_id', 'hierarchical': False},
        {'taxonomy': 'category', 'hide_empty': True, 'orderby': 'term_id', 'pad_counts': True},
        {'taxonomy': 'category', **base, 'pad_counts': True},
        {'taxonomy': 'category', **base, 'search': 'ne'},
        {'taxonomy': 'category', **base, 'search': 'AI'},
        {'taxonomy': 'category', **base, 'name__like': 'Eu'},
        {'taxonomy': 'category', **base, 'name__like': 'o'},
        {'taxonomy': 'category', **base, 'description__like': 'news'},
        {'taxonomy': 'category', **base, 'description__like': 'Coffee'},
        {'taxonomy': 'post_tag', **base, 'search': 'ust'},
        {'taxonomy': 'post_tag', **base, 'search': '"'},
        {'taxonomy': 'post_tag', **base, 'search': '%'},
        {'taxonomy': 'post_tag', **base, 'get': 'all'},
        {'taxonomy': 'post_tag', 'get': 'all', 'hide_empty': True},
        {'taxonomy': 'post_tag', **base, 'object_ids': 1001},
        {'taxonomy': 'post_tag', **base, 'object_ids': [1001, 1002]},
        {'taxonomy': 'category', **base, 'object_ids': [1001, 1002, 1003], 'fields': 'ids'},
        {'taxonomy': 'category', **base, 'object_ids': 99999},
        {'taxonomy': 'category', **base, 'cache_results': False},
        {'taxonomy': 'category', **base, 'update_term_meta_cache': False},
        {'taxonomy': 'category', **base, 'fields': 'all_with_object_id', 'object_ids': [1001, 1002]},
        {'taxonomy': 'bogus_tax', **base},
        {'taxonomy': ['category', 'bogus_tax'], **base},
        {'taxonomy': [], **base},
        {'taxonomy': '', **base},
        {'taxonomy': 'category', **base, 'number': -5},
        {'taxonomy': 'category', **base, 'number': 'abc'},
        {'taxonomy': 'category', **base, 'offset': 3},
        {'taxonomy': 'category', **base, 'include': 'bad'},
        {'taxonomy': 'category', **base, 'include': '10,11'},
        {'taxonomy': 'category', **base, 'exclude': '10,11'},
        {'taxonomy': 'category', **base, 'order': 'sideways'},
        {'taxonomy': 'category', **base, 'orderby': 'meta_value', 'meta_key': 'color'},
        {'taxonomy': 'category', **base, 'meta_key': 'color'},
        {'taxonomy': 'category', **base, 'meta_key': 'color', 'meta_value': 'red'},
        {'taxonomy': 'category', **base, 'meta_query': [{'key': 'color', 'value': 'red', 'compare': '='}]},
        {'taxonomy': 'category', **base, 'meta_query': [{'key': 'color', 'compare': 'NOT EXISTS'}]},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'meta_value_num', 'meta_key': 'size'},
        {'taxonomy': 'category', 'hide_empty': False, 'orderby': 'color', 'meta_query': {'color': {'key': 'color', 'compare': 'EXISTS'}}},
        'taxonomy=category&hide_empty=0&orderby=term_id',
        'taxonomy[]=category&taxonomy[]=post_tag&hide_empty=0',
        '',
    ]
    for q in queries:
        calls.append({'fn': 'wp_term_query', 'args': [q]})
    for fields in ('all', 'ids', 'names', 'count', 'all_with_object_id', 'id=>slug'):
        calls.append({'fn': 'wp_term_query_cache_key', 'args': [
            {'taxonomy': ['category'], 'fields': fields, 'cache_results': True, 'update_term_meta_cache': True,
             'orderby': 'name', 'order': 'ASC', 'number': 5, 'hide_empty': False, 'include': [1, 2],
             'meta_query': [{'key': 'color', 'value': 'red'}], 'unrelated': 'dropped'},
            "SELECT  t.*, tt.* FROM wp_terms AS t WHERE t.name LIKE '%x%' ORDER BY t.name ASC"]})
    # get_terms (function) including hooks and legacy signatures
    for q in [
        {'taxonomy': 'category', **base},
        {'taxonomy': 'category', **base, 'fields': 'ids'},
        {'taxonomy': ['category', 'post_tag'], 'hide_empty': True, 'orderby': 'name'},
    ]:
        calls.append({'fn': 'get_terms', 'args': [q], 'record_hooks': hooks})
    calls.append({'fn': 'get_terms', 'args': [{'taxonomy': 'category', **base}],
                  'filters': {'terms_pre_query': [1, 2]}, 'record_hooks': hooks})
    calls.append({'fn': 'get_terms', 'args': [{'taxonomy': 'category', **base}],
                  'filters': {'get_terms_orderby': 't.name'}})
    calls.append({'fn': 'get_terms', 'args': [{'taxonomy': 'category', **base}],
                  'filters': {'get_terms_fields': ['t.term_id', 'tt.parent']}})
    calls.append({'fn': 'get_terms', 'args': [{'taxonomy': 'category', 'hide_empty': False, 'orderby': 'name', 'exclude': [10]}],
                  'record_hooks': ['list_terms_exclusions']})
    calls.append({'fn': 'get_terms', 'args': [{'taxonomy': 'category', **base}],
                  'filters': {'list_terms_exclusions': " AND t.term_id <> 10"}})
    return calls


def write_calls():
    ot_hooks = ['wp_set_object_terms', 'set_object_terms', 'added_term_relationship', 'add_term_relationship',
                'created_term', 'create_term', 'pre_insert_term', 'term_id_filter']
    del_hooks = ['pre_delete_term', 'delete_term', 'deleted_term', 'delete_category', 'deleted_category',
                 'delete_term_taxonomy', 'deleted_term_taxonomy']
    calls = []
    calls.append({'fn': '_update_generic_term_count', 'args': [[110, 111, 112, 113, 114], 'category']})
    calls.append({'fn': '_update_generic_term_count', 'args': [110, 'category']})
    calls.append({'fn': '_update_generic_term_count', 'args': [[120, 121, 122, 123], 'post_tag']})
    calls.append({'fn': '_update_generic_term_count', 'args': [[], 'post_tag']})
    calls.append({'fn': '_update_generic_term_count', 'args': [[9999, 130], 'category']})
    calls.append({'fn': 'wp_add_object_terms', 'args': [1004, [10], 'category']})
    calls.append({'fn': 'wp_add_object_terms', 'args': [1004, [10], 'category']})
    calls.append({'fn': 'wp_add_object_terms', 'args': [1004, [11, 12], 'category']})
    calls.append({'fn': 'wp_add_object_terms', 'args': [1004, ['brand-new', 'another'], 'post_tag']})
    calls.append({'fn': 'wp_add_object_terms', 'args': [1004, ['rust', 21], 'post_tag']})
    calls.append({'fn': 'wp_add_object_terms', 'args': [1004, [], 'post_tag']})
    calls.append({'fn': 'wp_add_object_terms', 'args': [1004, [999999], 'category']})
    calls.append({'fn': 'wp_get_object_terms', 'args': [1004, ['category', 'post_tag'], {'fields': 'all_with_object_id'}]})
    calls.append({'fn': 'get_terms', 'args': [{'taxonomy': 'category', 'hide_empty': False, 'fields': 'id=>count'}]})
    calls.append({'fn': 'wp_delete_category', 'args': [10]})
    calls.append({'fn': 'get_categories', 'args': [{'hide_empty': False, 'orderby': 'term_id'}]})
    calls.append({'fn': 'wp_delete_category', 'args': [10]})
    calls.append({'fn': 'wp_delete_category', 'args': [0]})
    calls.append({'fn': 'wp_delete_category', 'args': [99999]})
    calls.append({'fn': 'wp_delete_category', 'args': [20]})
    calls.append({'fn': 'wp_delete_category', 'args': [14]})
    calls.append({'fn': 'wp_delete_category', 'args': [13]})
    calls.append({'fn': 'get_categories', 'args': [{'hide_empty': False, 'orderby': 'term_id'}]})
    return calls


def term_write_calls():
    all_hooks = ['pre_insert_term', 'wp_insert_term_data', 'wp_insert_term_duplicate_term_check', 'edit_terms', 'edited_terms',
                 'create_term', 'create_category', 'term_id_filter', 'created_term', 'created_category', 'saved_term',
                 'saved_category', 'wp_update_term_data', 'wp_update_term_parent', 'edit_term_taxonomy', 'edited_term_taxonomy',
                 'edit_term', 'edit_category', 'edited_term', 'edited_category', 'split_shared_term']
    del_hooks = ['pre_delete_term', 'delete_term', 'deleted_term', 'delete_category', 'deleted_category', 'delete_term_taxonomy',
                 'deleted_term_taxonomy', 'edit_term_taxonomies', 'edited_term_taxonomies', 'delete_term_relationships',
                 'deleted_term_relationships', 'set_object_terms', 'clean_term_cache', 'clean_object_term_cache']
    rel_hooks = ['add_term_relationship', 'added_term_relationship', 'delete_term_relationships', 'deleted_term_relationships',
                 'set_object_terms', 'update_term_count', 'edit_term_taxonomy', 'edited_term_taxonomy']
    calls = []

    def add(fn, args, **extra):
        calls.append({'fn': fn, 'args': args, 'snapshot': True, **extra})

    # --- wp_insert_term ---
    add('wp_insert_term', ['Brand New', 'category'], record_hooks=all_hooks)
    add('wp_insert_term', ['Brand New', 'category'])
    add('wp_insert_term', ['News', 'category'])
    add('wp_insert_term', ['News', 'category', {'parent': 10}])
    add('wp_insert_term', ['Sub Of News', 'category', {'parent': 10, 'slug': 'sub-of-news', 'description': 'Desc <b>x</b>'}])
    add('wp_insert_term', ['Orphan', 'category', {'parent': 99999}])
    add('wp_insert_term', ['Tag One', 'post_tag'], record_hooks=all_hooks)
    add('wp_insert_term', ['rust', 'post_tag'])
    add('wp_insert_term', ['RUST', 'post_tag'])
    add('wp_insert_term', ['Rusty', 'post_tag', {'slug': 'rust'}])
    add('wp_insert_term', ['', 'category'])
    add('wp_insert_term', [0, 'category'])
    add('wp_insert_term', ['   ', 'category'])
    add('wp_insert_term', [5, 'category'])
    add('wp_insert_term', ['x', 'bogus_tax'])
    add('wp_insert_term', ['Alias Member', 'category', {'alias_of': 'news'}])
    add('wp_insert_term', ['Alias Member 2', 'category', {'alias_of': 'world'}])
    add('wp_insert_term', ['Alias Member 3', 'category', {'alias_of': 'missing-alias'}])
    add('wp_insert_term', ['Same Slug', 'category', {'slug': 'world'}])
    add('wp_insert_term', ['World', 'category', {'parent': 0}])
    add('wp_insert_term', ['World', 'category', {'parent': 10}])
    add('wp_insert_term', ['Caf\u00e9 D\u00e9j\u00e0 <i>vu</i>', 'category'])
    add('wp_insert_term', ['Quote "q" & \'s\'', 'post_tag'])
    add('wp_insert_term', ['!!!', 'category'], record_hooks=all_hooks)
    add('wp_insert_term', ['Slashed \\\\ name', 'post_tag'])
    add('wp_insert_term', ['Link Cat', 'link_category', {'description': 'links'}])
    add('wp_insert_term', ['Str Parent', 'category', {'parent': '10'}])
    add('wp_insert_term', ['Hooked Data', 'category'], filters={'wp_insert_term_data': {'name': 'Filtered', 'slug': 'filtered-slug', 'term_group': 0}})
    add('wp_insert_term', ['Hooked Pre', 'category'], filters={'pre_insert_term': 'Replaced name'})
    add('wp_insert_term', ['Hooked Err', 'category'], filters={'pre_insert_term': {'__class': 'WP_Error', 'errors': {'nope': ['No']}}})
    add('wp_insert_term', ['Hooked Dup', 'category'], filters={'wp_insert_term_duplicate_term_check': {'__class': 'stdClass', 'term_id': 10, 'term_taxonomy_id': 110, 'slug': 'news', 'taxonomy': 'category'}})
    add('wp_insert_term', ['Hooked Id', 'category'], filters={'term_id_filter': 777}, record_hooks=['created_term'])
    # --- wp_update_term ---
    add('wp_update_term', [10, 'category', {'name': 'News Renamed'}], record_hooks=all_hooks)
    add('wp_update_term', [10, 'category', {'slug': 'world'}])
    add('wp_update_term', [10, 'category', {'slug': 'world', 'parent': 13}])
    add('wp_update_term', [13, 'category', {'parent': 13}])
    add('wp_update_term', [12, 'category', {'parent': 10}])
    add('wp_update_term', [10, 'category', {'parent': 12}])
    add('wp_update_term', [99999, 'category'])
    add('wp_update_term', [10, 'bogus_tax'])
    add('wp_update_term', [10, 'category', {'name': ''}])
    add('wp_update_term', [10, 'post_tag', {'name': 'x'}])
    add('wp_update_term', [14, 'category', {'name': 'AI Renamed', 'description': 'd', 'slug': ''}], record_hooks=all_hooks)
    add('wp_update_term', [20, 'post_tag', {'description': 'new desc', 'alias_of': 'php'}])
    add('wp_update_term', [21, 'post_tag', {'alias_of': 'rust'}])
    add('wp_update_term', [15, 'category', {'parent': 99999}])
    add('wp_update_term', [17, 'category', {'name': 'Caf\u00e9 Renamed', 'description': '<b>bold</b> & more'}])
    add('wp_update_term', [30, 'category', {'name': 'Shared renamed'}], record_hooks=all_hooks)
    add('wp_update_term', [31, 'category', {'name': 'Shared two renamed'}])
    add('wp_update_term', [16, 'category', {'name': 'Hooked update'}], filters={'wp_update_term_data': {'name': 'Hooked Name', 'slug': 'hooked-name', 'term_group': 0}})
    add('wp_update_term', [16, 'category', {'name': 'Hooked parent'}], filters={'wp_update_term_parent': 13})
    # --- wp_delete_term ---
    add('wp_delete_term', [15, 'category'], record_hooks=del_hooks)
    add('wp_delete_term', [11, 'category'], record_hooks=del_hooks)
    add('wp_delete_term', [11, 'category'])
    add('wp_delete_term', [99999, 'category'])
    add('wp_delete_term', [0, 'category'])
    add('wp_delete_term', [10, 'bogus_tax'])
    add('wp_delete_term', [20, 'category'])
    add('wp_delete_term', [20, 'post_tag'], record_hooks=del_hooks)
    add('wp_delete_term', [21, 'post_tag', {'default': 22}])
    add('wp_delete_term', [123, 'post_tag'])
    add('wp_delete_term', [22, 'post_tag', {'default': 23, 'force_default': True}])
    add('wp_delete_term', [1, 'category'])
    calls.append({'fn': 'add_term_meta', 'args': [14, 'doomed', 'v', False], 'snapshot': True})
    add('wp_delete_term', [14, 'category', {'default': 13}], record_hooks=del_hooks)
    add('wp_delete_term', [13, 'category', {'default': 99999}])
    add('wp_delete_term', [40, 'link_category'])
    add('wp_delete_term', [30, 'post_tag'])
    # --- relationships ---
    add('wp_set_object_terms', [1004, [10], 'category'], record_hooks=rel_hooks)
    add('wp_set_object_terms', [1004, [10], 'category'], record_hooks=rel_hooks)
    add('wp_set_object_terms', [1004, [17], 'category', True], record_hooks=rel_hooks)
    add('wp_set_object_terms', [1004, [17, 20], 'category'])
    add('wp_set_object_terms', [1004, ['brand-new-tag', 'another tag', 20], 'post_tag'], record_hooks=rel_hooks)
    add('wp_set_object_terms', [1004, ['rust', 21], 'post_tag', True])
    add('wp_set_object_terms', [1004, [], 'post_tag'])
    add('wp_set_object_terms', [1004, 'solo', 'post_tag'])
    add('wp_set_object_terms', [1004, [999999], 'category'])
    add('wp_set_object_terms', [1004, [' ', ''], 'category'])
    add('wp_set_object_terms', [1004, [10], 'bogus_tax'])
    add('wp_set_object_terms', [1003, ['', 'x'], 'category'])
    add('wp_set_object_terms', [1002, [110, 111], 'category'])
    add('wp_add_object_terms', [1001, [11], 'category'])
    add('wp_add_object_terms', [1001, ['new add tag'], 'post_tag'])
    add('wp_remove_object_terms', [1001, [10, 'ai'], 'category'], record_hooks=rel_hooks)
    add('wp_remove_object_terms', [1001, [999], 'category'])
    add('wp_remove_object_terms', [1001, 'rust', 'post_tag'])
    add('wp_remove_object_terms', [1001, [10], 'bogus_tax'])
    add('wp_remove_object_terms', [1001, [' '], 'post_tag'])
    add('wp_delete_object_term_relationships', [1002, ['category', 'post_tag']], record_hooks=rel_hooks)
    add('wp_delete_object_term_relationships', [1003, 'category'])
    add('wp_delete_object_term_relationships', [99999, 'category'])
    # --- term counts ---
    add('wp_update_term_count', [[110, 111, 112], 'category'], record_hooks=rel_hooks)
    add('wp_update_term_count', [[120, 121], 'post_tag'])
    add('wp_update_term_count', [[140], 'link_category'], record_hooks=rel_hooks)
    add('wp_update_term_count', [[], 'category'])
    add('wp_update_term_count', [110, 'category'])
    add('wp_update_term_count_deferred', [[110, 111], 'category'])
    add('wp_update_term_count_now', [[110, '111', 'x'], 'category'], record_hooks=rel_hooks)
    add('wp_update_term_count_now', [[120], 'post_tag'], filters={'update_post_term_count_statuses': ['publish', 'draft']})
    add('_update_post_term_count', [[110, 114], 'category'], record_hooks=['update_term_count', 'edit_term_taxonomy'])
    # --- loops, splits ---
    for parent, term in [(0, 10), (10, 10), (11, 10), (12, 10), (13, 10), (99999, 10), (14, 13), (10, 14), (16, 13)]:
        add('wp_check_term_hierarchy_for_loops', [parent, term, 'category'])
    add('_split_shared_term', [30, 131], record_hooks=['split_shared_term'])
    add('_split_shared_term', [30, 130, False])
    add('_split_shared_term', [31, 132])
    add('_split_shared_term', [10, 110])
    add('_split_shared_term', [10, 111])
    add('_wp_check_split_default_terms', [1, 55, 1, 'category'])
    add('_wp_check_split_default_terms', [1, 56, 1, 'post_tag'])
    return calls


def admin_taxonomy_calls():
    calls = []

    def read(fn, args, **extra):
        calls.append({'fn': fn, 'args': args, **extra})

    def write(fn, args, **extra):
        calls.append({'fn': fn, 'args': args, 'snapshot': True, **extra})

    for name, parent in [('News', None), ('News', 0), ('World', 10), ('World', 0), ('world', 10), (10, None), ('10', None),
                         ('missing', None), ('', None), (0, None), ('Caf\u00e9', None), ('rust', None), (20, None), (' news ', None)]:
        read('category_exists', [name, parent])
    for cid in (10, 13, 17, 99999, 0, 20, '11'):
        read('get_category_to_edit', [cid])
    write('wp_create_category', ['News'])
    write('wp_create_category', ['Fresh Category'], record_hooks=['created_term', 'edited_term'])
    write('wp_create_category', ['Child Cat', 10])
    write('wp_create_category', ['Child Cat', 10])
    write('wp_create_category', ['Orphan Cat', 99999])
    write('wp_create_category', ['', 0])
    write('wp_create_category', ['Parent Str', '11'])
    write('wp_create_categories', [['News', 'Brand New', 'Another', 'Brand New', '', 'World']])
    write('wp_create_categories', [[]])
    for cat, wp_error in [
        ({'cat_name': 'Inserted'}, False),
        ({'cat_name': 'Inserted Full', 'category_description': 'Desc <b>x</b>', 'category_nicename': 'inserted-full', 'category_parent': 10}, False),
        ({'cat_name': ''}, False),
        ({'cat_name': '   '}, True),
        ({'cat_name': 'Neg Parent', 'category_parent': -4}, False),
        ({'cat_name': 'Missing Parent', 'category_parent': 99999}, False),
        ({'cat_name': 'News'}, False),
        ({'cat_name': 'News'}, True),
        ({'cat_name': 'Tag via cat', 'taxonomy': 'post_tag'}, False),
        ({'cat_name': 'Bad Tax', 'taxonomy': 'bogus_tax'}, True),
        ({'cat_name': 'Bad Tax', 'taxonomy': 'bogus_tax'}, False),
        ({'cat_ID': 10, 'cat_name': 'News Updated', 'category_parent': 0}, False),
        ({'cat_ID': 10, 'cat_name': 'News Looped', 'category_parent': 12}, False),
        ({'cat_ID': 12, 'cat_name': 'Europe Moved', 'category_parent': 10}, False),
        ({'cat_ID': 99999, 'cat_name': 'Ghost'}, True),
        ({'cat_ID': 99999, 'cat_name': 'Ghost'}, False),
        ({'cat_ID': 11, 'cat_name': 'World', 'category_nicename': 'europe'}, True),
    ]:
        write('wp_insert_category', [cat, wp_error])
    for cat in [
        {'cat_ID': 13, 'cat_name': 'Tech Updated'},
        {'cat_ID': 13, 'category_parent': 13},
        {'cat_ID': 14, 'category_parent': 10, 'category_description': 'moved'},
        {'cat_ID': 17},
        {'cat_ID': 11, 'cat_name': ''},
    ]:
        write('wp_update_category', [cat])
    for tag in ('rust', 'Rust', 'zzz', 20, '21', '', 'Quotes "A" & <B>'):
        read('tag_exists', [tag])
    write('wp_create_tag', ['rust'])
    write('wp_create_tag', ['Fresh Tag'])
    write('wp_create_tag', ['Fresh Tag'])
    write('wp_create_tag', [''])
    write('wp_create_term', ['Link X', 'link_category'])
    write('wp_create_term', ['News', 'category'])
    write('wp_create_term', ['Term Y', 'bogus_tax'])
    for post, tax in [(1001, 'post_tag'), (1001, 'category'), (1002, 'post_tag'), (1003, 'post_tag'), (1005, 'post_tag'),
                      (1005, 'category'), (0, 'post_tag'), (99999, 'post_tag'), ('1001', 'post_tag'), (1004, 'post_tag')]:
        read('get_terms_to_edit', [post, tax])
        read('get_tags_to_edit', [post, tax])
        read('get_terms_to_edit_twice', [post, tax])
    read('get_tags_to_edit', [1001])
    read('get_terms_to_edit', [1001, 'bogus_tax'])
    read('get_terms_to_edit', [1004, 'post_tag'], filters={'terms_to_edit': 'filtered'}, record_hooks=['terms_to_edit'])
    read('get_terms_to_edit', [1004, 'post_tag'], record_hooks=['terms_to_edit'])
    return calls


def file_helper_calls(root_dir):
    d = str(root_dir)
    calls = []
    for plugin in ('hello.php', 'akismet/akismet.php'):
        calls.append({'fn': 'wp_get_plugin_file_editable_extensions', 'args': [plugin]})
        calls.append({'fn': 'wp_get_plugin_file_editable_extensions', 'args': [plugin],
                      'filters': {'editable_extensions': ['txt', 'php']}, 'record_hooks': ['editable_extensions']})
    calls.append({'fn': 'wp_get_plugin_file_editable_extensions', 'args': ['x'], 'filters': {'editable_extensions': 'single'}})
    calls.append({'fn': 'wp_get_plugin_file_editable_extensions', 'args': ['x'], 'filters': {'editable_extensions': None}})
    for theme in ('twentytwentyone', 'x'):
        calls.append({'fn': 'wp_get_theme_file_editable_extensions', 'args': [theme]})
        calls.append({'fn': 'wp_get_theme_file_editable_extensions', 'args': [theme],
                      'filters': {'wp_theme_editor_filetypes': ['pdf', 'txt', 'pdf', 'twig']},
                      'record_hooks': ['wp_theme_editor_filetypes']})
    calls.append({'fn': 'wp_get_theme_file_editable_extensions', 'args': ['x'], 'filters': {'wp_theme_editor_filetypes': []}})
    for name in ('img.png', 'img.gif', 'img.bmp', 'trunc.png', 'text.png', 'icon.svg', 'empty.txt', 'missing.png'):
        calls.append({'fn': 'file_is_displayable_image', 'args': [d + '/' + name]})
    calls.append({'fn': 'file_is_displayable_image', 'args': [d + '/img.png'], 'record_hooks': ['file_is_displayable_image']})
    calls.append({'fn': 'file_is_displayable_image', 'args': [d + '/img.png'], 'filters': {'file_is_displayable_image': False}})
    calls.append({'fn': 'file_is_displayable_image', 'args': [d + '/text.png'], 'filters': {'file_is_displayable_image': True}})
    allowed = {'tpl.php': d + '/tpl.php', 'tpl2.php': d + '/tpl2.php', 'plain.php': d + '/plain.php', 'crlf.php': d + '/crlf.php',
               'functions.php': d + '/plain.php', 'sub/functions.php': d + '/tpl.php', 'sub/tpl.php': d + '/tpl.php',
               'missing.php': d + '/missing.php', ' padded .php ': d + '/plain.php', './style.css': d + '/plain.php'}
    for name in ('functions.php', 'style.css', 'tpl.php', 'tpl2.php', 'plain.php', 'crlf.php', 'sub/functions.php', 'sub/tpl.php', 'missing.php',
                 ' padded .php ', './style.css', 'theme.json', '.htaccess', 'unlisted.php', 'wp-comments-popup.php', 'a/b/c/index.php'):
        calls.append({'fn': 'get_file_description', 'args': [name, allowed]})
    calls.append({'fn': 'wp_trusted_keys', 'args': []})
    calls.append({'fn': 'wp_trusted_keys', 'args': [], 'filters': {'wp_trusted_keys': ['k1', 'k2']}, 'record_hooks': ['wp_trusted_keys']})
    # md5 of "hello\n" is b1946ac92492d2347c6235b4d2611184
    hello = d + '/hello.txt'
    empty = d + '/empty.txt'
    for path, expected in [
        (hello, 'b1946ac92492d2347c6235b4d2611184'),
        (hello, 'B1946AC92492D2347C6235B4D2611184'),
        (hello, 'sZRqySSS0jR8YjW00mERhA=='),
        (hello, '0' * 32),
        (hello, 'AAAAAAAAAAAAAAAAAAAAAA=='),
        (hello, 'short'),
        (hello, ''),
        (empty, 'd41d8cd98f00b204e9800998ecf8427e'),
        (empty, 'b1946ac92492d2347c6235b4d2611184'),
    ]:
        calls.append({'fn': 'verify_file_md5', 'args': [path, expected]})
    for folder, levels, exclusions, hidden in [
        (d + '/tree', 100, [], False),
        (d + '/tree/', 100, [], False),
        (d + '/tree', 1, [], False),
        (d + '/tree', 2, [], False),
        (d + '/tree', 100, ['skip'], False),
        (d + '/tree', 100, [], True),
        (d + '/tree', 100, ['.hidden', 'skip'], True),
        (d + '/tree/empty-dir', 100, [], False),
        (d + '/missing', 100, [], False),
        ('', 100, [], False),
        (d + '/tree', 0, [], False),
        (d + '/tree//', 100, [], False),
    ]:
        calls.append({'fn': 'list_files', 'args': [folder, levels, exclusions, hidden]})
    return calls


def category_template_calls():
    """get_the_terms, get_the_category(_list), get_the_tags, the tag/term lists and wp_generate_tag_cloud with their filters."""
    calls = []
    posts = (1002, 1003, 1004, 1005, 99999, 0)
    for pid in posts:
        calls.append({'fn': 'get_the_terms', 'args': [pid, 'category']})
        calls.append({'fn': 'get_the_terms', 'args': [pid, 'post_tag']})
        calls.append({'fn': 'get_the_category', 'args': [pid]})
        calls.append({'fn': 'get_the_tags', 'args': [pid]})
        calls.append({'fn': 'get_the_category_list', 'args': [', ', '', pid]})
        calls.append({'fn': 'get_the_tag_list', 'args': ['<p>', ', ', '</p>', pid]})
        calls.append({'fn': 'get_the_term_list', 'args': [pid, 'category', 'in: ', ' | ', '.']})
        calls.append({'fn': 'the_terms', 'args': [pid, 'post_tag', 'tags: ', ', ', '.']})
    for pid in (1002, 1003, 99999):
        for hook, tail in (('get_the_terms', None), ('get_the_categories', None), ('the_category_list', None), ('get_the_tags', None),
                           ('the_tags', None), ('the_terms', None), ('the_category', None), ('term_links-category', None), ('term_links-post_tag', None)):
            fn = {'get_the_terms': 'get_the_terms', 'get_the_categories': 'get_the_category', 'the_category_list': 'get_the_category_list',
                  'get_the_tags': 'get_the_tags', 'the_tags': 'get_the_tag_list', 'the_terms': 'the_terms', 'the_category': 'get_the_category_list',
                  'term_links-category': 'get_the_term_list', 'term_links-post_tag': 'get_the_term_list'}[hook]
            args = {'get_the_terms': [pid, 'category'], 'get_the_category': [pid], 'get_the_category_list': [', ', '', pid], 'get_the_tags': [pid],
                    'get_the_tag_list': ['<p>', ', ', '</p>', pid], 'the_terms': [pid, 'post_tag', 'x', ',', 'y'],
                    'get_the_term_list': [pid, 'category' if hook.endswith('category') else 'post_tag', 'a', 'b', 'c']}[fn]
            calls.append({'fn': fn, 'args': args, 'record_hooks': [hook]})
    calls.append({'fn': 'get_the_terms', 'args': [1002, 'category'], 'filters': {'get_the_terms': []}})
    calls.append({'fn': 'get_the_terms', 'args': [1002, 'category'], 'filters': {'get_the_terms': 'replaced'}})
    calls.append({'fn': 'get_the_category', 'args': [1002], 'filters': {'get_the_categories': []}})
    calls.append({'fn': 'get_the_category', 'args': [1002], 'filters': {'get_the_categories': 'x'}})
    calls.append({'fn': 'get_the_category_list', 'args': [', ', '', 1002], 'filters': {'the_category_list': []}})
    calls.append({'fn': 'get_the_category_list', 'args': [', ', '', 1002], 'filters': {'the_category': '<b>cat</b>'}})
    calls.append({'fn': 'get_the_category_list', 'args': [', ', '', 1004], 'filters': {'the_category_list': []}})
    calls.append({'fn': 'get_the_tags', 'args': [1002], 'filters': {'get_the_tags': False}})
    calls.append({'fn': 'get_the_tag_list', 'args': ['<p>', ', ', '</p>', 1002], 'filters': {'the_tags': 'tags!'}})
    calls.append({'fn': 'get_the_tag_list', 'args': ['<p>', ', ', '</p>', 99999], 'filters': {'the_tags': 'none!'}})
    calls.append({'fn': 'get_the_term_list', 'args': [1002, 'category', 'a', 'b', 'c'], 'filters': {'term_links-category': ['<i>one</i>', '<i>two</i>']}})
    calls.append({'fn': 'the_terms', 'args': [1002, 'category', 'a', 'b', 'c'], 'filters': {'the_terms': 'terms!'}})

    def tag(i, name, count, link='http://t/%d', slug=None, with_id=True):
        t = {'__class': 'stdClass', 'name': name, 'count': count, 'link': link % i if '%d' in link else link, 'slug': slug or name.lower()}
        if with_id:
            t['id'] = i
        return t
    tags = [tag(1, 'Beta', 5), tag(2, 'alpha', 1), tag(3, 'Gamma <b>', 12), tag(4, 'delta', 5, link='#')]
    tags_noid = [tag(1, 'Beta', 5, with_id=False), tag(2, 'alpha', 1, with_id=False)]
    for targs in ({}, {'format': 'array'}, {'format': 'list'}, {'orderby': 'count', 'order': 'DESC'}, {'orderby': 'count', 'order': 'ASC'},
                  {'order': 'DESC'}, {'number': 2}, {'show_count': 1}, {'smallest': 10, 'largest': 10, 'unit': 'px'}, {'separator': ' | ', 'filter': 0},
                  {'topic_count_text': {'singular': '%s thing', 'plural': '%s things', 'context': None, 'domain': None}}):
        calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, targs]})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags_noid, {}]})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [[], {}]})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [[], {'format': 'array'}]})
    for hook in ('tag_cloud_sort', 'wp_generate_tag_cloud_data', 'wp_generate_tag_cloud'):
        calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {}], 'record_hooks': [hook]})
        calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {'filter': 0}], 'record_hooks': [hook]})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {}], 'filters': {'tag_cloud_sort': []}})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {}], 'filters': {'tag_cloud_sort': [tags[2], tags[0]]}})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {'format': 'array'}], 'filters': {'tag_cloud_sort': []}})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {}], 'filters': {'wp_generate_tag_cloud': '<nav/>'}})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {'filter': 0}], 'filters': {'wp_generate_tag_cloud': '<nav/>'}})
    data = [{'id': 9, 'url': 'http://d/9', 'role': '', 'name': 'Nine & co', 'formatted_count': '1 item', 'slug': 'nine', 'real_count': 1,
             'class': 'tag-cloud-link tag-link-9', 'font_size': 11.5, 'aria_label': ' aria-label="Nine"', 'show_count': '<b>1</b>'},
            {'id': 8, 'url': '#', 'role': ' role="button"', 'name': 'Eight', 'formatted_count': '2 items', 'slug': 'eight', 'real_count': 2,
             'class': 'tag-cloud-link tag-link-8', 'font_size': 8, 'aria_label': '', 'show_count': ''}]
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {}], 'filters': {'wp_generate_tag_cloud_data': data}})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {'format': 'list'}], 'filters': {'wp_generate_tag_cloud_data': data[:1]}})
    calls.append({'fn': 'wp_generate_tag_cloud', 'args': [tags, {'format': 'array'}], 'filters': {'wp_generate_tag_cloud_data': []}})
    return calls


def url_to_postid_calls():
    base = 'http://127.0.0.1:8081'
    calls = []
    for url in (base + '/?p=1002', base + '/?page_id=1006', base + '/?attachment_id=2001', base + '/?p=0', base + '/?p=abc',
                base + '/?cat=10', 'http://other.example/?p=1002', base + '/', base, '/?p=1003', base + '/?foo=1&p=1004#frag', base + '/2025/post-1/'):
        calls.append({'fn': 'url_to_postid', 'args': [url]})
    calls.append({'fn': 'url_to_postid', 'args': [base + '/?p=1002'], 'record_hooks': ['url_to_postid']})
    calls.append({'fn': 'url_to_postid', 'args': [base + '/?p=1002'], 'filters': {'url_to_postid': base + '/?p=1003'}})
    calls.append({'fn': 'url_to_postid', 'args': [base + '/?p=1002'], 'filters': {'url_to_postid': 'http://other.example/?p=1003'}})
    calls.append({'fn': 'url_to_postid', 'args': [base + '/'], 'filters': {'url_to_postid': base + '/?page_id=1007'}})
    return calls


def image_caption_calls():
    img = '<img src="http://x/a.jpg" alt="" width="300" height="200" class="alignleft size-medium wp-image-5" />'
    calls = []
    htmls = (img, '<a href="x">' + img + '</a>', '<img src="a.jpg" class="aligncenter" width=\'640\' />', '<img src="a.jpg" />', '', img.replace('alignleft', 'size-large alignnone'))
    captions = ('Plain caption', 'Line one\r\nLine two\rthree\n\n four', '<a  href="x"\n class="y">link</a> & <em  id="e"> text</em>', '0', '', ' ', 'caf\u00e9 <b>bold</b>')
    for html in htmls:
        for caption in captions:
            for id_, align in ((5, 'left'), (0, ''), (-3, 'center'), (123456, '0')):
                calls.append({'fn': 'image_add_caption', 'args': [html, id_, caption, 'Title', align, 'http://x/', 'medium', 'alt']})
    for hook in ('image_add_caption_text', 'disable_captions', 'image_add_caption_shortcode'):
        calls.append({'fn': 'image_add_caption', 'args': [img, 5, 'Caption', 'T', 'left', '', 'medium', ''], 'record_hooks': [hook]})
        calls.append({'fn': 'image_add_caption', 'args': [img, 5, '', 'T', 'left', '', 'medium', ''], 'record_hooks': [hook]})
    calls.append({'fn': 'image_add_caption', 'args': [img, 5, 'Caption', 'T', 'left', '', 'medium', ''], 'filters': {'image_add_caption_text': 'Replaced'}})
    calls.append({'fn': 'image_add_caption', 'args': [img, 5, 'Caption', 'T', 'left', '', 'medium', ''], 'filters': {'image_add_caption_text': ''}})
    calls.append({'fn': 'image_add_caption', 'args': [img, 5, '', 'T', 'left', '', 'medium', ''], 'filters': {'image_add_caption_text': 'From filter'}})
    calls.append({'fn': 'image_add_caption', 'args': [img, 5, 'Caption', 'T', 'left', '', 'medium', ''], 'filters': {'disable_captions': True}})
    calls.append({'fn': 'image_add_caption', 'args': [img, 5, 'Caption', 'T', 'left', '', 'medium', ''], 'filters': {'disable_captions': False}})
    calls.append({'fn': 'image_add_caption', 'args': [img, 5, 'Caption', 'T', 'left', '', 'medium', ''], 'filters': {'image_add_caption_shortcode': '[custom]'}})
    return calls


def sanitize_register_hook_calls():
    calls = []
    hooks_by_context = {
        'edit': ['edit_term_{f}', 'edit_{t}_{f}'],
        'db': ['pre_term_{f}', 'pre_{t}_{f}'],
        'rss': ['term_{f}_rss', '{t}_{f}_rss'],
        'display': ['term_{f}', '{t}_{f}'],
        'attribute': ['term_{f}', '{t}_{f}'],
        'js': ['term_{f}', '{t}_{f}'],
        'raw': ['term_{f}', '{t}_{f}'],
    }
    values = {'name': 'Tom & "Jerry" <b>', 'description': "It's <i>a</i> desc", 'slug': 'my slug', 'term_id': '17'}
    for field, value in values.items():
        for tax in ('category', 'post_tag'):
            for context, patterns in hooks_by_context.items():
                names = [p.format(f=field, t=tax) for p in patterns]
                calls.append({'fn': 'sanitize_term_field', 'args': [field, value, 7, tax, context]})
                calls.append({'fn': 'sanitize_term_field', 'args': [field, value, 7, tax, context], 'record_hooks': names})
                for name in names:
                    calls.append({'fn': 'sanitize_term_field', 'args': [field, value, 7, tax, context], 'filters': {name: 'FILTERED'}})
    for name, obj in (('genre', 'post'), ('Bad Name', 'post'), ('shelf', ['post', 'page']), ('', 'post')):
        calls.append({'fn': 'register_taxonomy', 'args': [name, obj, {'public': True, 'hierarchical': True}]})
        calls.append({'fn': 'register_taxonomy', 'args': [name, obj, {}], 'record_hooks': ['registered_taxonomy_' + name, 'registered_taxonomy', 'taxonomy_labels_' + name]})
    return calls


def walker_category_calls():
    def cat(term_id, name, parent, count, desc='', slug=None):
        return {'__class': 'stdClass', 'term_id': term_id, 'name': name, 'slug': slug or name.lower().replace(' ', '-'), 'parent': parent,
                'count': count, 'description': desc, 'term_taxonomy_id': term_id + 100, 'taxonomy': 'category', 'term_group': 0}
    cats = [cat(10, 'News & <b>Views</b>', 0, 2, 'Top news'), cat(11, 'World', 10, 1, ''), cat(12, 'Europe', 11, 1, 'Europe desk'), cat(13, 'Tech', 0, 0, 'It\'s "tech"')]
    calls = []
    for depth in (0, 1, -1, 2):
        for args in ({}, {'style': 'list'}, {'style': 'none'}, {'show_count': 1}, {'use_desc_for_title': 0}, {'current_category': 11, 'style': 'list'},
                     {'show_count': 1, 'style': 'list', 'hierarchical': 0}, {'show_last_update': 0, 'title_li': ''}):
            calls.append({'fn': 'walk_category_tree', 'args': [cats, depth, args]})
    calls.append({'fn': 'walk_category_tree', 'args': [[], 0, {}]})
    calls.append({'fn': 'walk_category_tree', 'args': [cats, 0, {'style': 'list'}], 'record_hooks': ['list_cats']})
    calls.append({'fn': 'walk_category_tree', 'args': [cats, 0, {'style': 'list'}], 'filters': {'list_cats': 'LISTED'}})
    return calls


def adjacent_image_calls():
    calls = []
    for pid in (2001, 2002, 2004, 2003, 1002):
        for prev in (True, False):
            for size, text in (('thumbnail', False), ('medium', 'Text <b>x</b>'), ('full', '')):
                calls.append({'fn': 'get_adjacent_image_link', 'args': [pid, prev, size, text]})
    for hook in ('previous_image_link', 'next_image_link'):
        for pid in (2002, 2004, 2001):
            calls.append({'fn': 'get_adjacent_image_link', 'args': [pid, hook.startswith('previous'), 'thumbnail', False], 'record_hooks': [hook]})
            calls.append({'fn': 'get_adjacent_image_link', 'args': [pid, hook.startswith('previous'), 'thumbnail', False], 'filters': {hook: '<i>filtered</i>'}})
    return calls


def insert_url_form_calls():
    calls = []
    for view in ('image', 'generic', 'audio', ''):
        calls.append({'fn': 'wp_media_insert_url_form', 'args': [view]})
    calls.append({'fn': 'wp_media_insert_url_form', 'args': []})
    for hook in ('disable_captions', 'wp_required_field_indicator', 'wp_required_field_message'):
        calls.append({'fn': 'wp_media_insert_url_form', 'args': ['image'], 'record_hooks': [hook]})
    calls.append({'fn': 'wp_media_insert_url_form', 'args': ['image'], 'filters': {'disable_captions': True}})
    calls.append({'fn': 'wp_media_insert_url_form', 'args': ['generic'], 'filters': {'wp_required_field_indicator': '<b>REQ</b>'}})
    calls.append({'fn': 'wp_media_insert_url_form', 'args': ['image'], 'filters': {'wp_required_field_message': '<i>msg</i>'}})
    return calls


def fs_direct_calls():
    T = '<T>'
    t0 = 1700000000
    scenarios = [
        # files: write, read, list, copy, move, delete
        [['mkdir', T + '/a'], ['mkdir', T + '/a'], ['mkdir', T + '/a/b/'], ['mkdir', T + '/x/y'], ['mkdir', ''], ['mkdir', T + '/m', 0o700],
         ['getchmod', T + '/a'], ['getchmod', T + '/m'], ['gethchmod', T + '/m'], ['getchmod', T + '/missing'], ['gethchmod', T + '/missing'],
         ['put_contents', T + '/a/f.txt', "line1\nline2\r\nline3"], ['put_contents', T + '/a/g.txt', '', 0o600], ['put_contents', T + '/nodir/f.txt', 'x'],
         ['get_contents', T + '/a/f.txt'], ['get_contents', T + '/a/none'], ['get_contents_array', T + '/a/f.txt'], ['get_contents_array', T + '/a/g.txt'],
         ['get_contents_array', T + '/a/none'], ['size', T + '/a/f.txt'], ['size', T + '/a/g.txt'], ['size', T + '/nope'],
         ['getchmod', T + '/a/f.txt'], ['getchmod', T + '/a/g.txt'], ['gethchmod', T + '/a/g.txt'], ['getnumchmodfromh', 'drwxr-xr-x'],
         ['exists', T + '/a/f.txt'], ['exists', T + '/nope'], ['exists', ''], ['is_file', T + '/a/f.txt'], ['is_file', T + '/a'], ['is_dir', T + '/a'],
         ['is_dir', T + '/a/f.txt'], ['is_readable', T + '/a/f.txt'], ['is_readable', T + '/nope'], ['is_writable', T + '/a/f.txt'], ['is_writable', T + '/a'],
         ['is_writable', T + '/nope']],
        [['put_contents', T + '/src.txt', 'source'], ['copy', T + '/src.txt', T + '/dst.txt'], ['copy', T + '/src.txt', T + '/dst.txt'],
         ['put_contents', T + '/src.txt', 'changed'], ['copy', T + '/src.txt', T + '/dst.txt', True], ['get_contents', T + '/dst.txt'],
         ['copy', T + '/src.txt', T + '/dst2.txt', False, 0o640], ['getchmod', T + '/dst2.txt'], ['copy', T + '/nope', T + '/dst3.txt'],
         ['mkdir', T + '/dir'], ['copy', T + '/dir', T + '/dst4.txt'],
         ['move', T + '/src.txt', T + '/moved.txt'], ['exists', T + '/src.txt'], ['get_contents', T + '/moved.txt'], ['move', T + '/moved.txt', T + '/dst.txt'],
         ['move', T + '/moved.txt', T + '/dst.txt', True], ['get_contents', T + '/dst.txt'], ['move', T + '/nope', T + '/x'],
         ['move', T + '/dir', T + '/dir2'], ['is_dir', T + '/dir2'], ['move', T + '/dir2', T + '/dst.txt', True]],
        [['mkdir', T + '/tree'], ['mkdir', T + '/tree/sub'], ['put_contents', T + '/tree/sub/f', '1'], ['put_contents', T + '/tree/top', '2'],
         ['put_contents', T + '/tree/.hidden', '3'], ['delete', T + '/tree'], ['exists', T + '/tree'], ['rmdir', T + '/tree'],
         ['delete', T + '/tree', True], ['exists', T + '/tree'], ['delete', ''], ['delete', '0', True], ['delete', T + '/nope'], ['delete', T + '/nope', True],
         ['put_contents', T + '/file', 'x'], ['delete', T + '/file', False, 'f'], ['exists', T + '/file'], ['mkdir', T + '/e'], ['rmdir', T + '/e'],
         ['mkdir', T + '/e2'], ['rmdir', T + '/e2', True], ['exists', T + '/e2']],
        [['mkdir', T + '/d'], ['mkdir', T + '/d/sub'], ['put_contents', T + '/d/a.txt', 'aaa'], ['put_contents', T + '/d/.h', 'h'], ['put_contents', T + '/d/sub/deep', 'dd'],
         ['touch', T + '/d/a.txt', t0, t0 + 5], ['touch', T + '/d/.h', t0 + 3600 * 5, t0], ['touch', T + '/d/sub/deep', t0 - 86400 * 40, t0], ['touch', T + '/d/sub', t0 + 7, t0],
         ['touch', T + '/d', t0, t0], ['mtime', T + '/d/a.txt'], ['atime', T + '/d/a.txt'], ['mtime', T + '/nope'], ['atime', T + '/nope'],
         ['touch', T + '/new', t0, t0], ['exists', T + '/new'], ['size', T + '/new'], ['touch', T + '/nodir/new', t0, t0],
         ['dirlist', T + '/d'], ['dirlist', T + '/d', False], ['dirlist', T + '/d', True, True], ['dirlist', T + '/d', False, True], ['dirlist', T + '/d/a.txt'],
         ['dirlist', T + '/nope'], ['dirlist', T + '/new'], ['chmod', T + '/d/a.txt', 0o600], ['getchmod', T + '/d/a.txt'], ['chmod', T + '/d/a.txt'], ['getchmod', T + '/d/a.txt'],
         ['chmod', T + '/d', 0o750], ['getchmod', T + '/d'], ['chmod', T + '/d', 0o700, True], ['getchmod', T + '/d/sub'], ['getchmod', T + '/d/sub/deep'], ['chmod', T + '/nope', 0o600],
         ['chmod', T + '/nope'], ['chmod', T + '/d/a.txt', 0o644, True], ['dirlist', T + '/d', True, True]],
        [['put_contents', T + '/o.txt', 'o'], ['owner', T + '/o.txt'], ['group', T + '/o.txt'], ['owner', T + '/nope'], ['group', T + '/nope'],
         ['chown', T + '/o.txt', '<USER>'], ['chgrp', T + '/o.txt', '<GROUP>'], ['chown', T + '/nope', '<USER>'], ['chgrp', T + '/nope', '<GROUP>'],
         ['chown', T + '/o.txt', 'no-such-user-xyz'], ['mkdir', T + '/od'], ['put_contents', T + '/od/i', 'i'],
         ['chown', T + '/od', '<USER>', True], ['chgrp', T + '/od', '<GROUP>', True], ['mkdir', T + '/od2', 0o755, '<USER>', '<GROUP>'], ['owner', T + '/od2'], ['group', T + '/od2'],
         ['touch', T + '/od/i', t0, t0], ['dirlist', T + '/od', True, True]],
        [['cwd'], ['chdir', T], ['cwd'], ['chdir', T + '/nope'], ['cwd'], ['mkdir', T + '/sub'], ['chdir', T + '/sub'], ['cwd']],
    ]
    calls = [{'fn': 'fs_direct', 'args': [steps]} for steps in scenarios]
    for mode in ('urw-r--r--', 'drwxrwxrwx', 'lrwxrwxrwx', '', 'rwx', '-r-sr-sr-t', 'xyz-wr', '0755', 'urwxr-xr-x ', 'a-b-c-d-e-f-g-h-i-j-k'):
        calls.append({'fn': 'fs_direct', 'args': [[['getnumchmodfromh', mode]]]})
    stubs = ['get_contents', 'get_contents_array', 'put_contents', 'cwd', 'chdir', 'chgrp', 'chmod', 'chown', 'owner', 'getchmod', 'group', 'copy', 'move', 'delete',
             'exists', 'is_file', 'is_dir', 'is_readable', 'is_writable', 'atime', 'mtime', 'size', 'touch', 'mkdir', 'rmdir', 'dirlist', 'connect']
    calls.append({'fn': 'fs_base', 'args': ['direct', [['stub', m] for m in stubs]]})
    calls.append({'fn': 'fs_base', 'args': ['direct', [['is_binary', t] for t in ('plain', '', 'tab\there', 'new\nline', '\x7f', 'caf\u00e9', '~ok ~')]]})
    calls.append({'fn': 'fs_base', 'args': ['direct', [['find_folder', '/a/b'], ['find_folder', 'C:\\win\\dir'], ['find_folder', ''], ['find_folder', '<T>/x/'],
                                                       ['abspath'], ['wp_content_dir'], ['wp_plugins_dir'], ['wp_lang_dir'],
                                                       ['wp_themes_dir'], ['find_base_dir'], ['get_base_dir']]]})
    probe = [['mkdir', '<T>/a'], ['mkdir', '<T>/a/b'], ['mkdir', '<T>/a/b/c'], ['put_contents', '<T>/a/file', 'x'],
             ['find_folder', '<T>/a/b'], ['find_folder', '<T>/a/b/'], ['find_folder', '<T>/a/none'], ['find_folder', '<T>/a/file'],
             ['find_folder', 'a/b/c'], ['find_folder', 'b'], ['find_folder', 'nope/deeper'], ['find_folder', 'C:<T>/a'],
             ['chdir', '<T>/a'], ['search_for_folder', 'b/c'], ['search_for_folder', 'b'], ['search_for_folder', 'c'], ['search_for_folder', 'b/c/'],
             ['search_for_folder', 'zzz'], ['search_for_folder', 'a/b', '<T>'], ['search_for_folder', 'b/c', '<T>/a/'], ['search_for_folder', 'a/b', '<T>', True],
             ['search_for_folder', 'x/y/z', '/'], ['find_folder', 'b']]
    for method in ('test', 'ssh2'):
        calls.append({'fn': 'fs_base', 'args': [method, probe]})
    calls.append({'fn': 'fs_base', 'args': ['direct', probe + [['abspath'], ['wp_content_dir'], ['wp_plugins_dir'], ['wp_lang_dir'], ['wp_themes_dir'], ['find_base_dir'], ['get_base_dir']]]})
    # file.php: copy_dir, move_dir, wp_opcache_invalidate/_directory, get_filesystem_method, WP_Filesystem, wp_zip_file_is_valid
    # Minimal valid ZIP containing 1 file 'a.txt' with 'hi' (stored, uncompressed)
    valid_zip_hex = (
        '504b030414000000000000002100d8932806020000000200000005000000612e7478746869'
        '504b0102140014000000000000002100d89328060200000002000000050000000000000000000000000000000000612e747874'
        '504b0506000000000100010033000000250000000000'
    )
    calls.append({'fn': 'file_ops', 'args': [[
        ['mkdir', '<T>/src'], ['mkdir', '<T>/src/sub'], ['put_contents', '<T>/src/a.txt', 'hello'],
        ['put_contents', '<T>/src/skip.txt', 'no'], ['put_contents', '<T>/src/sub/b.php', '<?php'],
        ['copy_dir', '<T>/src', '<T>/dst', ['skip.txt']],
        ['get_contents', '<T>/dst/a.txt'], ['exists', '<T>/dst/skip.txt'], ['get_contents', '<T>/dst/sub/b.php'],
        ['copy_dir', '<T>/missing', '<T>/dst2'],
        ['move_dir', '<T>/dst', '<T>/dst'],
        ['mkdir', '<T>/existing'],
        ['move_dir', '<T>/dst', '<T>/existing', False],
        ['move_dir', '<T>/dst', '<T>/existing', True],
        ['exists', '<T>/dst'], ['get_contents', '<T>/existing/a.txt'],
        ['wp_opcache_invalidate', '<T>/existing/a.txt'],
        ['wp_opcache_invalidate', '<T>/existing/sub/b.php'],
        ['wp_opcache_invalidate_directory', '<T>/existing'],
        ['wp_opcache_invalidate_directory', ''],
        ['get_filesystem_method', [], '<T>', False],
        ['WP_Filesystem', False, '<T>', False],
        ['write_bytes', '<T>/good.zip', valid_zip_hex],
        ['write_bytes', '<T>/bad.zip', '6e6f742061207a6970'],
        ['wp_zip_file_is_valid', '<T>/good.zip'],
        ['wp_zip_file_is_valid', '<T>/bad.zip'],
        ['wp_zip_file_is_valid', '<T>/missing.zip'],
    ]]})
    calls.append({'fn': 'file_ops', 'args': [[['wp_opcache_invalidate', '/tmp/wprs-opcache-test.php']]], 'record_hooks': ['wp_opcache_invalidate_file']})
    calls.append({'fn': 'file_ops', 'args': [[['wp_opcache_invalidate', '/tmp/wprs-opcache-test.php']]], 'filters': {'wp_opcache_invalidate_file': False}})
    calls.append({'fn': 'file_ops', 'args': [[['get_filesystem_method', [], '/tmp', False]]], 'record_hooks': ['filesystem_method']})
    calls.append({'fn': 'file_ops', 'args': [[['get_filesystem_method', [], '/tmp', False]]], 'filters': {'filesystem_method': 'custom'}})
    calls.append({'fn': 'file_ops', 'args': [[['WP_Filesystem', False, '<T>', False]]], 'filters': {'filesystem_method': 'nonexistent_xyz'}})
    calls.append({'fn': 'file_ops', 'args': [[['WP_Filesystem', False, '<T>', False]]], 'record_hooks': ['filesystem_method_file'], 'filters': {'filesystem_method': 'nonexistent_xyz'}})
    calls.append({'fn': 'file_ops', 'args': [[['write_bytes', '<T>/good.zip', valid_zip_hex], ['wp_zip_file_is_valid', '<T>/good.zip']]], 'record_hooks': ['unzip_file_use_ziparchive']})
    calls.append({'fn': 'file_ops', 'args': [[['write_bytes', '<T>/good.zip', valid_zip_hex], ['wp_zip_file_is_valid', '<T>/good.zip']]], 'filters': {'unzip_file_use_ziparchive': False}})
    # category-template.php: the_tags, wp_tag_cloud, wp_list_categories, wp_dropdown_categories + hooks
    calls.append({'fn': 'the_tags', 'args': [1002]})
    calls.append({'fn': 'the_tags', 'args': [1002, 'Before: ', ' | ', ' :After']})
    calls.append({'fn': 'the_tags', 'args': [99999]})
    calls.append({'fn': 'wp_tag_cloud', 'args': [{'echo': False, 'taxonomy': 'category'}]})
    calls.append({'fn': 'wp_tag_cloud', 'args': [{'echo': True, 'taxonomy': 'category'}]})
    calls.append({'fn': 'wp_tag_cloud', 'args': [{'echo': False, 'taxonomy': 'category'}], 'record_hooks': ['wp_tag_cloud']})
    calls.append({'fn': 'wp_tag_cloud', 'args': [{'echo': False, 'taxonomy': 'category'}], 'filters': {'wp_tag_cloud': '<cloud/>'}})
    calls.append({'fn': 'wp_list_categories', 'args': [{'echo': False}]})
    calls.append({'fn': 'wp_list_categories', 'args': [{'echo': True, 'title_li': ''}]})
    calls.append({'fn': 'wp_list_categories', 'args': [{'echo': False, 'taxonomy': 'bogus_tax'}]})
    calls.append({'fn': 'wp_list_categories', 'args': [{'echo': False}], 'record_hooks': ['wp_list_categories']})
    calls.append({'fn': 'wp_list_categories', 'args': [{'echo': False}], 'filters': {'wp_list_categories': '<cats/>'}})
    calls.append({'fn': 'wp_dropdown_categories', 'args': [{'echo': False}]})
    calls.append({'fn': 'wp_dropdown_categories', 'args': [{'echo': True, 'show_option_all': 'All', 'show_option_none': 'None'}]})
    calls.append({'fn': 'wp_dropdown_categories', 'args': [{'echo': False}], 'record_hooks': ['wp_dropdown_cats']})
    calls.append({'fn': 'wp_dropdown_categories', 'args': [{'echo': False}], 'filters': {'wp_dropdown_cats': '<sel/>'}})
    return calls


def file_media_ops_calls():
    calls = []
    # Minimal valid ZIP containing 'a.txt' ('hi') (stored, method 0).
    valid_zip_hex = (
        '504b030414000000000000002100d8932806020000000200000005000000612e7478746869'
        '504b0102140014000000000000002100d89328060200000002000000050000000000000000000000000000000000612e747874'
        '504b0506000000000100010033000000250000000000'
    )
    # Empty ZIP (0 entries, valid EOCD).
    empty_zip_hex = '504b0506000000000000000000000000000000000000'
    # wp_tempnam
    calls.append({'fn': 'file_ops', 'args': [[
        ['wp_tempnam', 'hello.txt', '<T>/', '<T>/'],
        ['wp_tempnam', 'dir/sub/report.tar.gz', '<T>/', '<T>/'],
        ['wp_tempnam', '', '<T>/', '<T>/'],
        ['wp_tempnam', '.', '<T>/', '<T>/'],
        ['wp_tempnam', 'a' * 260 + '.txt', '<T>/', '<T>/'],
    ]]})
    # wp_handle_upload_error, wp_handle_upload, wp_handle_sideload + hooks
    calls.append({'fn': 'file_ops', 'args': [[
        ['wp_handle_upload_error', {'name': 'a.txt'}, 'Custom error'],
        ['wp_handle_upload', {'name': 'a.txt', 'tmp_name': '<T>/in.txt', 'size': 5, 'error': 0}, False, None, '<T>/uploads'],
        ['wp_handle_upload', {'name': 'a.txt', 'tmp_name': '<T>/in.txt', 'size': 5, 'error': 1}, {'test_form': False}, None, '<T>/uploads'],
        ['wp_handle_upload', {'name': 'a.txt', 'tmp_name': '<T>/in.txt', 'size': 5, 'error': 0}, {'test_form': False}, None, '<T>/uploads'],
        ['wp_handle_upload', {'name': 'a.txt', 'error': 'Prefilter error'}, {'test_form': False}, None, '<T>/uploads'],
        ['put_contents', '<T>/empty.txt', ''],
        ['wp_handle_sideload', {'name': 'empty.txt', 'tmp_name': '<T>/empty.txt', 'size': 0, 'error': 0}, {'test_form': False}, None, '<T>/uploads'],
        ['put_contents', '<T>/bad.exe', 'MZ'],
        ['wp_handle_sideload', {'name': 'bad.exe', 'tmp_name': '<T>/bad.exe', 'size': 2, 'error': 0}, {'test_form': False}, None, '<T>/uploads'],
        ['put_contents', '<T>/ok.txt', 'hello world'],
        ['mkdir', '<T>/uploads'],
        ['wp_handle_sideload', {'name': 'ok.txt', 'tmp_name': '<T>/ok.txt', 'size': 11, 'error': 0}, {'test_form': False}, None, '<T>/uploads'],
        ['get_contents', '<T>/uploads/ok.txt'],
        ['exists', '<T>/ok.txt'],
    ]]})
    calls.append({'fn': 'file_ops', 'args': [[
        ['mkdir', '<T>/uploads'],
        ['put_contents', '<T>/h.txt', 'abc'],
        ['wp_handle_sideload', {'name': 'h.txt', 'tmp_name': '<T>/h.txt', 'size': 3, 'error': 0}, {'test_form': False}, None, '<T>/uploads'],
    ]], 'filters': {'wp_handle_sideload_prefilter': {'name': 'h.txt', 'error': 'blocked by prefilter'}}})
    calls.append({'fn': 'file_ops', 'args': [[
        ['mkdir', '<T>/uploads'],
        ['put_contents', '<T>/o.txt', 'abc'],
        ['wp_handle_sideload', {'name': 'o.txt', 'tmp_name': '<T>/o.txt', 'size': 3, 'error': 0}, {'test_form': True}, None, '<T>/uploads'],
    ]], 'filters': {'wp_handle_sideload_overrides': {'test_form': False}}})
    calls.append({'fn': 'file_ops', 'args': [[
        ['mkdir', '<T>/uploads'],
        ['put_contents', '<T>/p.txt', 'abc'],
        ['wp_handle_sideload', {'name': 'p.txt', 'tmp_name': '<T>/p.txt', 'size': 3, 'error': 0}, {'test_form': False}, None, '<T>/uploads'],
    ]], 'filters': {'pre_move_uploaded_file': True}})
    calls.append({'fn': 'file_ops', 'args': [[
        ['mkdir', '<T>/uploads'],
        ['put_contents', '<T>/w.txt', 'abc'],
        ['wp_handle_sideload', {'name': 'w.txt', 'tmp_name': '<T>/w.txt', 'size': 3, 'error': 0}, {'test_form': False}, None, '<T>/uploads'],
    ]], 'filters': {'wp_handle_upload': {'file': 'filtered', 'url': 'u', 'type': 't'}}})
    # unzip_file, _unzip_file_ziparchive, _unzip_file_pclzip + pre_unzip_file, unzip_file hooks
    calls.append({'fn': 'file_ops', 'args': [[
        ['write_bytes', '<T>/good.zip', valid_zip_hex],
        ['write_bytes', '<T>/empty.zip', empty_zip_hex],
        ['write_bytes', '<T>/bad.zip', '6e6f74207a6970'],
        ['unzip_no_fs', '<T>/good.zip', '<T>/out0'],
        ['unzip_file', '<T>/good.zip', '<T>/out1'],
        ['get_contents', '<T>/out1/a.txt'],
        ['_unzip_file_ziparchive', '<T>/good.zip', '<T>/out2/'],
        ['get_contents', '<T>/out2/a.txt'],
        ['_unzip_file_pclzip', '<T>/good.zip', '<T>/out3/'],
        ['get_contents', '<T>/out3/a.txt'],
        ['_unzip_file_pclzip', '<T>/empty.zip', '<T>/out4/'],
    ]]})
    calls.append({'fn': 'file_ops', 'args': [[
        ['write_bytes', '<T>/good.zip', valid_zip_hex],
        ['unzip_file', '<T>/good.zip', '<T>/out_pre'],
    ]], 'filters': {'pre_unzip_file': True}})
    calls.append({'fn': 'file_ops', 'args': [[
        ['write_bytes', '<T>/good.zip', valid_zip_hex],
        ['unzip_file', '<T>/good.zip', '<T>/out_post'],
    ]], 'filters': {'unzip_file': False}})
    calls.append({'fn': 'file_ops', 'args': [[
        ['write_bytes', '<T>/good.zip', valid_zip_hex],
        ['unzip_file', '<T>/good.zip', '<T>/out_pcl'],
        ['get_contents', '<T>/out_pcl/a.txt'],
    ]], 'filters': {'unzip_file_use_ziparchive': False}})
    # request_filesystem_credentials + wp_print_request_filesystem_credentials_modal + hooks
    calls.append({'fn': 'request_filesystem_credentials', 'args': ['http://example.com/wp-admin/update.php', 'direct']})
    calls.append({'fn': 'request_filesystem_credentials', 'args': ['http://example.com/wp-admin/update.php', 'ftpext', False, '', None, False, 'update.php']})
    calls.append({'fn': 'request_filesystem_credentials', 'args': ['http://example.com/wp-admin/plugins.php', 'ftpext', True, '', None, False, 'plugins.php']})
    calls.append({'fn': 'request_filesystem_credentials', 'args': ['http://example.com/wp-admin/update.php', 'ftpext'], 'filters': {'request_filesystem_credentials': True}})
    calls.append({'fn': 'request_filesystem_credentials', 'args': ['http://example.com/wp-admin/update.php', 'ftpext'], 'record_hooks': ['request_filesystem_credentials']})
    calls.append({'fn': 'request_filesystem_credentials', 'args': ['http://example.com/wp-admin/update.php', 'ftpext'], 'filters': {'fs_ftp_connection_types': {'ftp': 'FTP', 'ssh': 'SSH2'}}})
    calls.append({'fn': 'request_filesystem_credentials', 'args': ['http://example.com/wp-admin/update.php', 'ftpext'], 'record_hooks': ['fs_ftp_connection_types']})
    calls.append({'fn': 'wp_print_request_filesystem_credentials_modal', 'args': ['update.php']})
    calls.append({'fn': 'wp_print_request_filesystem_credentials_modal', 'args': ['plugins.php'], 'filters': {'filesystem_method': 'ftpext'}})
    # media-template.php: wp_underscore_audio_template, wp_underscore_video_template
    calls.append({'fn': 'wp_underscore_audio_template', 'args': []})
    calls.append({'fn': 'wp_underscore_audio_template', 'args': [], 'filters': {'wp_audio_extensions': ['mp3', 'ogg']}})
    calls.append({'fn': 'wp_underscore_video_template', 'args': []})
    calls.append({'fn': 'wp_underscore_video_template', 'args': [], 'filters': {'wp_video_extensions': ['mp4', 'webm']}})
    return calls


def media_ops_calls():
    calls = []
    # is_gd_image + wp_imagecreatetruecolor
    for v in (None, False, True, 0, 42, 'gd', [], {'__class': 'stdClass'}):
        calls.append({'fn': 'is_gd_image', 'args': [v]})
    calls.append({'fn': 'wp_imagecreatetruecolor', 'args': [10, 8]})
    # wp_is_client_side_media_processing_enabled + hook
    calls.append({'fn': 'wp_is_client_side_media_processing_enabled', 'args': [False, 'example.com']})
    calls.append({'fn': 'wp_is_client_side_media_processing_enabled', 'args': [True, 'example.com']})
    calls.append({'fn': 'wp_is_client_side_media_processing_enabled', 'args': [False, 'localhost:8080']})
    calls.append({'fn': 'wp_is_client_side_media_processing_enabled', 'args': [False, 'sub.localhost']})
    calls.append({'fn': 'wp_is_client_side_media_processing_enabled', 'args': [False, 'example.com'], 'record_hooks': ['wp_client_side_media_processing_enabled']})
    calls.append({'fn': 'wp_is_client_side_media_processing_enabled', 'args': [False, 'example.com'], 'filters': {'wp_client_side_media_processing_enabled': True}})
    # _wp_image_editor_choose + wp_image_editors hook
    calls.append({'fn': '_wp_image_editor_choose', 'args': [{}]})
    calls.append({'fn': '_wp_image_editor_choose', 'args': [{'mime_type': 'image/png'}]})
    calls.append({'fn': '_wp_image_editor_choose', 'args': [{'mime_type': 'application/pdf'}]})
    calls.append({'fn': '_wp_image_editor_choose', 'args': [{}], 'record_hooks': ['wp_image_editors']})
    calls.append({'fn': '_wp_image_editor_choose', 'args': [{}], 'filters': {'wp_image_editors': ['WP_Image_Editor_GD']}})
    calls.append({'fn': '_wp_image_editor_choose', 'args': [{}], 'filters': {'wp_image_editors': []}})
    # media_upload_tabs + the_media_upload_tabs + hooks
    calls.append({'fn': 'media_upload_tabs', 'args': []})
    calls.append({'fn': 'media_upload_tabs', 'args': [], 'record_hooks': ['media_upload_tabs']})
    calls.append({'fn': 'media_upload_tabs', 'args': [], 'filters': {'media_upload_tabs': {'custom': 'Custom'}}})
    calls.append({'fn': 'the_media_upload_tabs', 'args': [None, None, '/wp-admin/media-upload.php']})
    calls.append({'fn': 'the_media_upload_tabs', 'args': ['gallery', None, '/wp-admin/media-upload.php']})
    calls.append({'fn': 'the_media_upload_tabs', 'args': [None, 'library', '/wp-admin/media-upload.php']})
    calls.append({'fn': 'the_media_upload_tabs', 'args': [None, None, '/wp-admin/media-upload.php'], 'record_hooks': ['media_upload_default_tab']})
    calls.append({'fn': 'the_media_upload_tabs', 'args': [None, None, '/wp-admin/media-upload.php'], 'filters': {'media_upload_default_tab': 'library'}})
    # get_image_send_to_editor + image_send_to_editor hook
    calls.append({'fn': 'get_image_send_to_editor', 'args': [0, 'cap', 'title', 'none', 'https://example.com/a.jpg', True, 'medium', 'alt']})
    calls.append({'fn': 'get_image_send_to_editor', 'args': [0, '', '', 'left', 'https://example.com/a.jpg', 'custom-rel', 'thumbnail', '']})
    calls.append({'fn': 'get_image_send_to_editor', 'args': [0, 'cap', 't', 'none', 'https://example.com/a.jpg', False, 'medium', ''], 'record_hooks': ['image_send_to_editor']})
    calls.append({'fn': 'get_image_send_to_editor', 'args': [0, '', '', 'none', '', False, 'medium', ''], 'filters': {'image_send_to_editor': '<img/>'}})
    # media_sideload_image + image_sideload_extensions hook
    calls.append({'fn': 'media_sideload_image', 'args': ['']})
    calls.append({'fn': 'media_sideload_image', 'args': ['https://example.com/doc.pdf']})
    calls.append({'fn': 'media_sideload_image', 'args': ['https://example.com/doc.pdf'], 'record_hooks': ['image_sideload_extensions']})
    calls.append({'fn': 'media_sideload_image', 'args': ['https://example.com/photo.jpg'], 'filters': {'image_sideload_extensions': ['bmp']}})
    # multisite_over_quota_message
    calls.append({'fn': 'multisite_over_quota_message', 'args': []})
    # get_compat_media_markup + get_media_item_args + attachment_fields_to_edit + media_meta hooks
    post_stub = None
    calls.append({'fn': 'get_compat_media_markup', 'args': [0, post_stub, None]})
    calls.append({'fn': 'get_compat_media_markup', 'args': [0, post_stub, None], 'record_hooks': ['get_media_item_args', 'media_meta']})
    calls.append({'fn': 'get_compat_media_markup', 'args': [0, post_stub, None], 'filters': {'media_meta': '<span>meta</span>'}})
    calls.append({'fn': 'get_compat_media_markup', 'args': [0, post_stub, None], 'filters': {
        'attachment_fields_to_edit': {
            'custom_txt': {'label': 'Custom', 'value': 'v1', 'helps': 'Help text'},
            'custom_ta': {'label': 'Bio', 'input': 'textarea', 'value': 'hello', 'required': True},
            'custom_hid': {'label': 'H', 'input': 'hidden', 'value': 'sec'},
            'post_title': {'label': 'Ignored', 'value': 'x'},
            '_final': '<b>Done</b>',
        },
    }})
    # wp_read_audio_metadata hook (minimal 48-byte PCM WAV: 8kHz mono 8-bit, 4 bytes silence)
    wav_hex = (
        '524946462800000057415645666d74201000000001000100401f0000401f000001000800646174610400000080808080'
    )
    calls.append({'fn': 'file_ops', 'args': [[
        ['write_bytes', '<T>/tone.wav', wav_hex],
        ['wp_read_audio_metadata', '<T>/tone.wav'],
    ]], 'filters': {'wp_read_audio_metadata': {'dataformat': 'wav', 'custom': True}}})
    # verify_file_signature + download_url + hooks
    calls.append({'fn': 'file_ops', 'args': [[
        ['put_contents', '<T>/pkg.zip', 'hello'],
        ['verify_file_signature', '<T>/pkg.zip', False, False],
        ['verify_file_signature', '<T>/pkg.zip', [], 'custom.zip'],
        ['download_url', '', 300, False, '<T>/'],
    ]]})
    fake_404 = {'response': {'code': 404, 'message': 'Not Found'}, 'body': 'err', 'headers': {}}
    calls.append({'fn': 'file_ops', 'args': [[
        ['download_url', 'https://example.com/missing.zip', 30, False, '<T>/'],
    ]], 'filters': {'pre_http_request': fake_404}, 'record_hooks': ['download_url_error_max_body_size']})
    fake_200 = {'response': {'code': 200, 'message': 'OK'}, 'body': 'ok', 'headers': {}}
    calls.append({'fn': 'file_ops', 'args': [[
        ['download_url', 'https://downloads.wordpress.org/pkg.zip', 30, True, '<T>/'],
    ]], 'filters': {'pre_http_request': fake_200, 'wp_signature_hosts': []}, 'record_hooks': ['wp_signature_hosts']})
    calls.append({'fn': 'file_ops', 'args': [[
        ['download_url', 'https://downloads.wordpress.org/pkg.zip', 30, True, '<T>/'],
    ]], 'filters': {'pre_http_request': fake_200, 'wp_signature_url': False}, 'record_hooks': ['wp_signature_url', 'wp_signature_softfail']})
    calls.append({'fn': 'file_ops', 'args': [[
        ['download_url', 'https://downloads.wordpress.org/pkg.zip', 30, True, '<T>/'],
    ]], 'filters': {'pre_http_request': fake_200, 'wp_signature_url': False, 'wp_signature_softfail': False}})
    return calls


def media_upload_hook_calls():
    calls = []
    # media_upload_form + 9 hooks
    calls.append({'fn': 'media_upload_form', 'args': [None, 0, '', '']})
    calls.append({'fn': 'media_upload_form', 'args': [{'upload_notice': '<p>Notice</p>'}, 5, 'image', 'type']})
    calls.append({'fn': 'media_upload_form', 'args': [None, 0, '', ''], 'record_hooks': [
        'pre-upload-ui', 'upload_post_params', 'wp_prevent_unsupported_mime_type_uploads',
        'plupload_init', 'pre-plupload-upload-ui', 'post-plupload-upload-ui',
        'pre-html-upload-ui', 'post-html-upload-ui', 'post-upload-ui',
    ]})
    calls.append({'fn': 'media_upload_form', 'args': [None, 0, '', ''], 'filters': {'upload_post_params': {'short': '2'}}})
    calls.append({'fn': 'media_upload_form', 'args': [None, 0, '', ''], 'filters': {'plupload_init': {'custom': True}}})
    # media_upload_type_url_form + media_upload_form_url + type_url_form_media + disable_captions
    calls.append({'fn': 'media_upload_type_url_form', 'args': [None, 0, '/wp-admin/media-upload.php']})
    calls.append({'fn': 'media_upload_type_url_form', 'args': ['audio', 7, '/wp-admin/media-upload.php']})
    calls.append({'fn': 'media_upload_type_url_form', 'args': ['image', 0, '/wp-admin/media-upload.php'], 'record_hooks': [
        'media_upload_form_url', 'disable_captions', 'type_url_form_media',
    ]})
    calls.append({'fn': 'media_upload_type_url_form', 'args': ['image', 0, '/wp-admin/media-upload.php'], 'filters': {
        'media_upload_form_url': 'http://example.com/custom', 'disable_captions': True, 'type_url_form_media': '<form/>',
    }})
    # wp_plupload_default_settings + plupload_default_settings + plupload_default_params
    calls.append({'fn': 'wp_plupload_default_settings', 'args': []})
    calls.append({'fn': 'wp_plupload_default_settings', 'args': [], 'record_hooks': ['plupload_default_settings', 'plupload_default_params']})
    calls.append({'fn': 'wp_plupload_default_settings', 'args': [], 'filters': {'plupload_default_params': {'action': 'custom'}}})
    # get_media_items
    calls.append({'fn': 'get_media_items', 'args': [0, []]})
    calls.append({'fn': 'get_media_items', 'args': [1002, []]})
    # get_attachment_fields_to_edit
    att_post = {'ID': 0, 'post_title': 'My File', 'post_excerpt': 'Cap', 'post_content': 'Desc', 'menu_order': 2, 'post_mime_type': 'text/plain'}
    calls.append({'fn': 'get_attachment_fields_to_edit', 'args': [att_post, None]})
    # wp_edit_theme_plugin_file
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{}]})
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{'file': '../etc/passwd'}]})
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{'file': 'style.css'}]})
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{'file': 'style.css', 'newcontent': 'x'}]})
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{'file': 'style.css', 'newcontent': 'x', 'nonce': 'n'}]})
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{'file': 'p.php', 'newcontent': 'x', 'nonce': 'n', 'plugin': 'p/p.php'}]})
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{'file': 'style.css', 'newcontent': 'x', 'nonce': 'n', 'theme': '../bad'}]})
    calls.append({'fn': 'wp_edit_theme_plugin_file', 'args': [{'file': 'style.css', 'newcontent': 'x', 'nonce': 'n', 'theme': 'twentytwentyone'}]})
    # wp_media_attach_action
    calls.append({'fn': 'wp_media_attach_action', 'args': [0, 'attach']})
    return calls


def media_more_calls():
    calls = []
    # media_buttons + wp_enqueue_media hooks (first call runs wp_enqueue_media!)
    calls.append({'fn': 'media_buttons', 'args': ['content', 1, True], 'record_hooks': [
        'media_library_show_audio_playlist',
        'media_library_show_video_playlist',
        'media_library_months_with_files',
        'media_library_infinite_scrolling',
        'wp_enqueue_media',
        'media_buttons_context',
    ]})
    calls.append({'fn': 'media_buttons', 'args': ['bio', 2, False], 'filters': {'media_buttons_context': '<span>extra</span>'}})
    calls.append({'fn': 'media_buttons', 'args': ['x', 3, False], 'filters': {'media_buttons_context': '</a>broken'}})
    # attachment_submitbox_metadata + media_submitbox_misc_sections + audio_submitbox_misc_sections
    aud_post = {'__class': 'stdClass', 'ID': 0, 'post_author': 0, 'post_parent': 0, 'post_mime_type': 'audio/mpeg'}
    img_post = {'__class': 'stdClass', 'ID': 0, 'post_author': 0, 'post_parent': 0, 'post_mime_type': 'image/jpeg'}
    calls.append({'fn': 'attachment_submitbox_metadata', 'args': [img_post]})
    calls.append({'fn': 'attachment_submitbox_metadata', 'args': [aud_post], 'record_hooks': [
        'media_submitbox_misc_sections', 'audio_submitbox_misc_sections',
    ]})
    calls.append({'fn': 'attachment_submitbox_metadata', 'args': [img_post], 'filters': {'media_meta': '100x200'}})
    # media_handle_sideload (error path)
    calls.append({'fn': 'media_handle_sideload', 'args': [{'name': 'missing.txt', 'tmp_name': '/nonexistent-wprs-file', 'size': 0, 'error': 0}, 0]})
    calls.append({'fn': 'media_handle_sideload', 'args': [{'name': 'err.txt', 'tmp_name': '', 'size': 0, 'error': 1}, 0]})
    # media_upload_form_handler
    calls.append({'fn': 'media_upload_form_handler', 'args': []})
    # taxonomy.php split helpers + post_format_rewrite_base hook
    calls.append({'fn': '_wp_check_for_scheduled_split_terms', 'args': []})
    calls.append({'fn': '_wp_check_split_nav_menu_terms', 'args': [10, 20, 30, 'category']})
    calls.append({'fn': 'post_format_rewrite_slug', 'args': [], 'record_hooks': ['post_format_rewrite_base']})
    calls.append({'fn': 'post_format_rewrite_slug', 'args': [], 'filters': {'post_format_rewrite_base': 'format'}})
    calls.append({'fn': 'post_format_rewrite_slug', 'args': [], 'filters': {'post_format_rewrite_base': False}})
    # class-wp-rewrite.php dynamic {$permastructname}_rewrite_rules hook
    calls.append({'fn': 'permastruct_rewrite_rules_hook', 'args': [], 'filters': {'category_rewrite_rules': {'custom-cat/?$': 'index.php?category_name=x'}}})
    return calls


def media_templates_calls():
    calls = []
    # wp_print_media_templates + 7 hooks in wp-includes/media-template.php
    calls.append({'fn': 'wp_print_media_templates', 'args': [], 'record_hooks': [
        'pre-upload-ui', 'pre-plupload-upload-ui', 'post-plupload-upload-ui',
        'post-upload-ui', 'image_size_names_choose', 'disable_captions',
        'print_media_templates',
    ]})
    # wp_get_image_encode_quality + wp_editor_set_quality + jpeg_quality
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/jpeg', {'width': 800, 'height': 600}, None]})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/webp', {}, None]})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/png', {}, 90]})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/jpeg', {'width': 100}, None], 'record_hooks': ['wp_editor_set_quality', 'jpeg_quality']})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/jpeg', {}, None], 'filters': {'wp_editor_set_quality': 75}})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/jpeg', {}, None], 'filters': {'jpeg_quality': 60}})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/jpeg', {}, None], 'filters': {'jpeg_quality': 0}})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/jpeg', {}, None], 'filters': {'jpeg_quality': 150}})
    calls.append({'fn': 'wp_get_image_encode_quality', 'args': ['image/jpeg', {}, None], 'filters': {'jpeg_quality': 'bad'}})
    # wp_get_image_editor_output_format + image_editor_output_format
    calls.append({'fn': 'wp_get_image_editor_output_format', 'args': ['/tmp/a.heic', 'image/heic']})
    calls.append({'fn': 'wp_get_image_editor_output_format', 'args': ['/tmp/a.jpg', 'image/jpeg'], 'record_hooks': ['image_editor_output_format']})
    calls.append({'fn': 'wp_get_image_editor_output_format', 'args': ['/tmp/a.jpg', 'image/jpeg'], 'filters': {'image_editor_output_format': {'image/png': 'image/webp'}}})
    # edit_form_image_editor + wp_edit_form_attachment_display + activate_tinymce_for_media_description
    ed_post = {'__class': 'stdClass', 'ID': 0, 'post_mime_type': 'text/plain', 'post_excerpt': 'Cap', 'post_content': 'Body', 'post_type': 'attachment'}
    calls.append({'fn': 'edit_form_image_editor', 'args': [ed_post], 'record_hooks': ['wp_edit_form_attachment_display', 'activate_tinymce_for_media_description']})
    # get_media_item
    calls.append({'fn': 'get_media_item', 'args': [0]})
    # wp_get_attachment_image_src icon fallback + icon_dir hook
    calls.append({'fn': 'wp_get_attachment_image_src_icon', 'args': [], 'filters': {'icon_dir': '/tmp'}})
    # media_upload_gallery_form
    calls.append({'fn': 'media_upload_gallery_form', 'args': [0, '', '', '']})
    return calls


def media_remaining_calls():
    calls = []
    # wp_enqueue_media: media_upload_tabs, media_view_settings, media_view_strings
    calls.append({
        'fn': 'wp_enqueue_media_views_check',
        'args': [],
        'record_hooks': ['media_upload_tabs'],
        'filter_patch_array': {
            'media_view_settings': {'wprs_test_setting': 'ok'},
            'media_view_strings': {'wprs_test_string': 'ok'},
        },
    })
    # media_upload_library_form + media_upload_mime_type_links
    calls.append({'fn': 'media_upload_library_form', 'args': [0, 'image', 'library', '', '__wprs_no_match__'], 'record_hooks': ['media_upload_mime_type_links']})
    calls.append({'fn': 'media_upload_library_form', 'args': [0, 'image', 'library', '', '__wprs_no_match__'], 'filters': {'media_upload_mime_type_links': ['<li><a href="?x=1">Custom</a>']}})
    # media_upload_gallery + 9 wp_iframe hooks
    calls.append({
        'fn': 'media_upload_gallery',
        'args': [0, 'image', 'gallery', ''],
        'record_hooks': [
            'admin_enqueue_scripts',
            'admin_print_styles-media-upload-popup',
            'admin_print_styles',
            'admin_print_scripts-media-upload-popup',
            'admin_print_scripts',
            'admin_head-media-upload-popup',
            'admin_head',
            'admin_head_media_upload_gallery_form',
            'admin_print_footer_scripts',
        ],
    })
    # media_upload_library + dynamic admin_head_media_upload_library_form
    calls.append({
        'fn': 'media_upload_library',
        'args': [0, 'image', 'library', '', '__wprs_no_match__'],
        'record_hooks': ['admin_head_media_upload_library_form'],
    })
    # media_upload_form_handler: attachment_fields_to_save + media_send_to_editor
    calls.append({
        'fn': 'media_upload_form_handler',
        'args': [{'attachments': {'2002': {'post_title': 'b'}}}],
        'filter_patch_array': {'attachment_fields_to_save': {'errors': {'post_title': 'err'}}},
    })
    calls.append({
        'fn': 'media_upload_form_handler',
        'args': [{
            'attachments': {'2003': {'post_title': 'Doc', 'url': 'http://example.test/doc.pdf'}},
            'send': {'2003': 'Insert into Post'},
        }],
        'record_hooks': ['media_send_to_editor'],
    })
    # wp_media_upload_handler insertonly: image_send_to_editor_url + {$type}_send_to_editor_url
    calls.append({
        'fn': 'wp_media_upload_handler_insertonly',
        'args': [{'media_type': 'image', 'src': 'example.test/a.png', 'alt': 'Alt Text', 'align': 'center'}],
        'record_hooks': ['image_send_to_editor_url'],
    })
    calls.append({
        'fn': 'wp_media_upload_handler_insertonly',
        'args': [{'media_type': 'file', 'src': 'https://example.test/doc.pdf', 'title': 'Doc'}],
        'record_hooks': ['file_send_to_editor_url'],
    })
    calls.append({
        'fn': 'wp_media_upload_handler_insertonly',
        'args': [{'media_type': 'audio', 'src': 'https://example.test/song.mp3', 'title': ''}],
        'record_hooks': ['audio_send_to_editor_url'],
    })
    # wp_media_attach_action hook
    calls.append({
        'fn': 'wp_media_attach_action',
        'args': [1001, 'attach', [2002]],
        'record_hooks': ['wp_media_attach_action'],
    })
    # wp_read_video_metadata hook
    calls.append({
        'fn': 'wp_read_video_metadata',
        'args': ['/nonexistent-wprs-video.mp4'],
    })
    calls.append({
        'fn': 'wp_read_video_metadata',
        'args': ['harness/fixtures/mailer-attachment'],
        'filters': {'wp_read_video_metadata': {'custom': 'ok'}},
    })
    # wp_prepare_attachment_for_js + image_size_names_choose + wp_prepare_attachment_for_js hook
    calls.append({
        'fn': 'wp_prepare_attachment_for_js',
        'args': [2001],
        'filter_patch_array': {
            'wp_prepare_attachment_for_js': {'customField': 'yes'},
        },
        'record_hooks': ['image_size_names_choose'],
    })
    # wp_edit_theme_plugin_file: https_local_ssl_verify hook
    calls.append({
        'fn': 'wp_edit_theme_plugin_file',
        'args': [{'theme': 'twentytwentyfive', 'file': 'functions.php', 'newcontent': '', 'nonce': ''}, True],
        'filters': {'https_local_ssl_verify': True},
    })
    calls.append({
        'fn': 'wp_edit_theme_plugin_file',
        'args': [{'theme': 'twentytwentyfive', 'file': 'functions.php', 'newcontent': '', 'nonce': ''}, True],
    })
    return calls


def image_walker_split_calls(fixture):
    def cat(term_id, name, parent, count, desc='', slug=None):
        return {'__class': 'stdClass', 'term_id': term_id, 'name': name, 'slug': slug or name.lower().replace(' ', '-'), 'parent': parent,
                'count': count, 'description': desc, 'term_taxonomy_id': term_id + 100, 'taxonomy': 'category', 'term_group': 0}
    cats = [cat(10, 'News', 0, 2, 'Top news'), cat(11, 'World', 10, 1, 'World news')]
    calls = []
    # Walker_Category hooks: category_description, category_list_link_attributes, category_css_class, list_cats
    calls.append({'fn': 'walk_category_tree', 'args': [cats, 0, {'style': 'list', 'use_desc_for_title': 1}], 'record_hooks': ['category_description', 'category_list_link_attributes', 'category_css_class', 'list_cats']})
    calls.append({'fn': 'walk_category_tree', 'args': [cats, 0, {'style': 'list', 'use_desc_for_title': 1}], 'filters': {'category_description': 'DESC', 'category_css_class': ['custom-cls']}, 'filter_patch_array': {'category_list_link_attributes': {'data-x': '1'}}})
    # Walker_CategoryDropdown hook: list_cats
    calls.append({'fn': 'walk_category_dropdown_tree', 'args': [cats, 0, {'value_field': 'term_id', 'selected': 0, 'show_count': 0}], 'record_hooks': ['list_cats']})
    calls.append({'fn': 'walk_category_dropdown_tree', 'args': [cats, 0, {'value_field': 'term_id', 'selected': 0, 'show_count': 0}], 'filters': {'list_cats': 'OPT'}})
    # Walker_Category_Checklist hook: the_category
    calls.append({'fn': 'walker_category_checklist_start_el', 'args': [cats[0], {'taxonomy': 'category', 'list_only': True}], 'record_hooks': ['the_category']})
    calls.append({'fn': 'walker_category_checklist_start_el', 'args': [cats[0], {'taxonomy': 'category', 'list_only': True}], 'filters': {'the_category': 'CHECKED'}})
    # wp-includes/taxonomy.php: _wp_batch_split_terms, _wp_check_split_terms_in_menus
    calls.append({'fn': '_wp_batch_split_terms', 'args': []})
    calls.append({'fn': '_wp_check_split_terms_in_menus', 'args': [30, 99, 130, 'category']})
    # wp-admin/includes/image.php: _load_image_to_edit_path + load_image_to_edit hooks
    calls.append({'fn': '_load_image_to_edit_path', 'args': [2001, 'full'], 'record_hooks': ['load_image_to_edit_attachmenturl', 'load_image_to_edit_path']})
    calls.append({'fn': '_load_image_to_edit_path', 'args': [2001, 'full'], 'filters': {'load_image_to_edit_path': '/custom/img.jpg'}})
    if fixture is not None:
        png_path = str(fixture / 'img.png')
        calls.append({'fn': '_load_image_to_edit_path', 'args': [2001, 'thumbnail'], 'filters': {'get_attached_file': png_path}, 'record_hooks': ['load_image_to_edit_filesystempath']})
        calls.append({'fn': 'load_image_to_edit', 'args': [2002, 'image/png', 'full'], 'filters': {'load_image_to_edit_path': png_path}})
        # wp_read_image_metadata + wp_read_image_metadata_types + wp_read_image_metadata
        calls.append({'fn': 'wp_read_image_metadata', 'args': [png_path], 'record_hooks': ['wp_read_image_metadata_types', 'wp_read_image_metadata']})
        calls.append({'fn': 'wp_read_image_metadata', 'args': [png_path], 'filters': {'wp_read_image_metadata': {'title': 'Custom'}}})
        # wp_generate_attachment_metadata on image: big_image_size_threshold + intermediate_image_sizes_advanced
        calls.append({'fn': 'wp_generate_attachment_metadata', 'args': [2002, png_path], 'record_hooks': ['big_image_size_threshold', 'intermediate_image_sizes_advanced', 'wp_generate_attachment_metadata']})
    # wp_get_missing_image_subsizes + hook
    calls.append({'fn': 'wp_get_missing_image_subsizes', 'args': [2001], 'record_hooks': ['wp_get_missing_image_subsizes']})
    calls.append({'fn': 'wp_get_missing_image_subsizes', 'args': [2002], 'filters': {'wp_get_missing_image_subsizes': {'extra': {'width': 50, 'height': 50, 'crop': False}}}})
    calls.append({'fn': 'wp_get_missing_image_subsizes', 'args': [2003]})
    # wp_generate_attachment_metadata: PDF (fallback_intermediate_image_sizes + wp_generate_attachment_metadata)
    calls.append({'fn': 'wp_generate_attachment_metadata', 'args': [2003, '/nonexistent-wprs.pdf'], 'record_hooks': ['fallback_intermediate_image_sizes', 'wp_generate_attachment_metadata']})
    # wp-admin/includes/image-edit.php: _rotate_image_resource, _flip_image_resource, _crop_image_resource
    for angle in (0, 90, 180, 270):
        calls.append({'fn': '_rotate_image_resource', 'args': [angle]})
    for h, v in ((False, False), (True, False), (False, True), (True, True)):
        calls.append({'fn': '_flip_image_resource', 'args': [h, v]})
    calls.append({'fn': '_crop_image_resource', 'args': [1, 0, 2, 2]})
    calls.append({'fn': '_crop_image_resource', 'args': [0, 1, 3, 1]})
    return calls


def terms_list_table_calls():
    cat10 = {'__class': 'WP_Term', 'term_id': 10, 'name': 'News', 'slug': 'news', 'term_group': 0,
             'term_taxonomy_id': 110, 'taxonomy': 'category', 'description': 'Top news', 'parent': 0, 'count': 2}
    cat15 = {'__class': 'WP_Term', 'term_id': 15, 'name': 'EmptyCat', 'slug': 'empty-cat', 'term_group': 0,
             'term_taxonomy_id': 115, 'taxonomy': 'category', 'description': '', 'parent': 0, 'count': 0}
    tag20 = {'__class': 'WP_Term', 'term_id': 20, 'name': 'Rust', 'slug': 'rust', 'term_group': 0,
             'term_taxonomy_id': 120, 'taxonomy': 'post_tag', 'description': 'Rust lang', 'parent': 0, 'count': 2}
    link40 = {'__class': 'WP_Term', 'term_id': 40, 'name': 'Blogroll', 'slug': 'blogroll', 'term_group': 0,
              'term_taxonomy_id': 140, 'taxonomy': 'link_category', 'description': 'Blogroll links', 'parent': 0, 'count': 1}
    calls = []
    # inline_edit quick_edit_custom_box hook (before get_column_headers caches edit-category)
    calls.append({
        'fn': 'tlt_inline_edit_custom_box',
        'args': ['category'],
        'filter_patch_array': {'manage_edit-category_columns': {'custom': 'Custom'}},
        'record_hooks': ['quick_edit_custom_box'],
    })
    # __construct
    calls.append({'fn': 'tlt_construct', 'args': ['category', 'post']})
    calls.append({'fn': 'tlt_construct', 'args': ['', '']})
    # ajax_user_can
    calls.append({'fn': 'tlt_ajax_user_can', 'args': ['category', True]})
    calls.append({'fn': 'tlt_ajax_user_can', 'args': ['category', False]})
    # prepare_items + hooks edit_categories_per_page, edit_tags_per_page, tagsperpage
    calls.append({'fn': 'tlt_prepare_items', 'args': ['category', '', '', '', 1], 'record_hooks': ['edit_categories_per_page']})
    calls.append({'fn': 'tlt_prepare_items', 'args': ['post_tag', '', 'name', 'ASC', 1], 'record_hooks': ['edit_tags_per_page', 'tagsperpage']})
    calls.append({'fn': 'tlt_prepare_items', 'args': ['category', 'News', '', '', 1], 'filters': {'edit_categories_per_page': 5}})
    # no_items
    for tax in ('category', 'post_tag', 'link_category'):
        calls.append({'fn': 'tlt_no_items', 'args': [tax]})
    # get_bulk_actions
    calls.append({'fn': 'tlt_get_bulk_actions', 'args': ['category', True]})
    calls.append({'fn': 'tlt_get_bulk_actions', 'args': ['category', False]})
    # current_action
    calls.append({'fn': 'tlt_current_action', 'args': ['delete', '', True]})
    calls.append({'fn': 'tlt_current_action', 'args': ['delete', '', False]})
    calls.append({'fn': 'tlt_current_action', 'args': ['-1', 'edit', False]})
    calls.append({'fn': 'tlt_current_action', 'args': ['', '', False]})
    # get_columns + get_sortable_columns
    for tax in ('category', 'post_tag', 'link_category'):
        calls.append({'fn': 'tlt_get_columns', 'args': [tax]})
    calls.append({'fn': 'tlt_get_sortable_columns', 'args': ['category', False]})
    calls.append({'fn': 'tlt_get_sortable_columns', 'args': ['category', True]})
    calls.append({'fn': 'tlt_get_sortable_columns', 'args': ['post_tag', False]})
    # display_rows_or_placeholder (empty)
    calls.append({'fn': 'tlt_display_rows_empty', 'args': ['post_tag']})
    calls.append({'fn': 'tlt_display_rows_empty', 'args': ['link_category']})
    # column_cb
    calls.append({'fn': 'tlt_column_cb', 'args': ['category', cat10, True]})
    calls.append({'fn': 'tlt_column_cb', 'args': ['category', cat10, False]})
    # column_name + term_name, quick_edit_enabled_for_taxonomy, editable_slug
    calls.append({'fn': 'tlt_column_name', 'args': ['category', 'post', cat10, 0, True, '/wp-admin/edit-tags.php'], 'record_hooks': ['term_name', 'quick_edit_enabled_for_taxonomy', 'editable_slug']})
    calls.append({'fn': 'tlt_column_name', 'args': ['category', 'post', cat10, 2, False, ''], 'filters': {'quick_edit_enabled_for_taxonomy': False}})
    # get_default_primary_column_name + get_primary_column_aria_label
    calls.append({'fn': 'tlt_get_default_primary_column_name', 'args': []})
    calls.append({'fn': 'tlt_get_primary_column_aria_label', 'args': ['category', cat10]})
    # handle_row_actions + tag_row_actions + {$taxonomy}_row_actions
    calls.append({'fn': 'tlt_handle_row_actions', 'args': ['category', 'post', cat10, 'slug', 'name', True, '']})
    calls.append({'fn': 'tlt_handle_row_actions', 'args': ['category', 'post', cat10, 'name', 'name', True, '/wp-admin/edit-tags.php'], 'record_hooks': ['tag_row_actions', 'category_row_actions']})
    calls.append({'fn': 'tlt_handle_row_actions', 'args': ['post_tag', 'post', tag20, 'name', 'name', False, ''], 'record_hooks': ['post_tag_row_actions']})
    # column_description + column_slug + column_posts + column_links + column_default
    calls.append({'fn': 'tlt_column_description', 'args': ['category', cat10]})
    calls.append({'fn': 'tlt_column_description', 'args': ['category', cat15]})
    calls.append({'fn': 'tlt_column_slug', 'args': ['category', cat10], 'record_hooks': ['editable_slug']})
    calls.append({'fn': 'tlt_column_posts', 'args': ['category', 'post', cat10]})
    calls.append({'fn': 'tlt_column_posts', 'args': ['post_tag', 'page', tag20]})
    calls.append({'fn': 'tlt_column_posts', 'args': ['category', 'attachment', cat10]})
    calls.append({'fn': 'tlt_column_links', 'args': ['link_category', link40]})
    calls.append({'fn': 'tlt_column_links', 'args': ['link_category', cat15]})
    calls.append({'fn': 'tlt_column_default', 'args': ['category', cat10, 'my_col'], 'record_hooks': ['manage_category_custom_column']})
    calls.append({'fn': 'tlt_column_default', 'args': ['post_tag', tag20, 'my_col'], 'filters': {'manage_post_tag_custom_column': 'CUSTOM'}})
    return calls


def media_list_table_calls():
    calls = []
    # __construct
    calls.append({'fn': 'mlt_construct', 'args': ['']})
    calls.append({'fn': 'mlt_construct', 'args': ['detached']})
    # ajax_user_can
    calls.append({'fn': 'mlt_ajax_user_can', 'args': [True]})
    calls.append({'fn': 'mlt_ajax_user_can', 'args': [False]})
    # prepare_items
    calls.append({'fn': 'mlt_prepare_items', 'args': ['', '']})
    calls.append({'fn': 'mlt_prepare_items', 'args': ['grid', 'detached']})
    calls.append({'fn': 'mlt_prepare_items', 'args': ['list', 'trash']})
    # get_views
    calls.append({'fn': 'mlt_get_views', 'args': ['', False, False]})
    calls.append({'fn': 'mlt_get_views', 'args': ['detached', True, False]})
    calls.append({'fn': 'mlt_get_views', 'args': ['trash', False, True]})
    # get_bulk_actions
    calls.append({'fn': 'mlt_get_bulk_actions', 'args': [False]})
    calls.append({'fn': 'mlt_get_bulk_actions', 'args': [True]})
    # extra_tablenav + restrict_manage_posts hook
    calls.append({'fn': 'mlt_extra_tablenav', 'args': ['top', False]})
    calls.append({'fn': 'mlt_extra_tablenav', 'args': ['bar', False], 'record_hooks': ['restrict_manage_posts']})
    calls.append({'fn': 'mlt_extra_tablenav', 'args': ['bar', True]})
    # current_action
    calls.append({'fn': 'mlt_current_action', 'args': [True, False, True, False, '']})
    calls.append({'fn': 'mlt_current_action', 'args': [False, True, True, False, '']})
    calls.append({'fn': 'mlt_current_action', 'args': [False, False, False, True, '']})
    calls.append({'fn': 'mlt_current_action', 'args': [False, False, False, False, 'delete']})
    calls.append({'fn': 'mlt_current_action', 'args': [False, False, False, False, '']})
    # has_items + no_items
    calls.append({'fn': 'mlt_has_items', 'args': [True]})
    calls.append({'fn': 'mlt_has_items', 'args': [False]})
    calls.append({'fn': 'mlt_no_items', 'args': [False]})
    calls.append({'fn': 'mlt_no_items', 'args': [True]})
    # views + views_{$this->screen->id} hook
    calls.append({'fn': 'mlt_views', 'args': ['upload'], 'record_hooks': ['views_upload']})
    calls.append({'fn': 'mlt_views', 'args': ['upload'], 'filters': {'views_upload': {'custom': '<a href="#">Custom</a>'}}})
    # get_columns + manage_taxonomies_for_attachment_columns + manage_media_columns
    calls.append({'fn': 'mlt_get_columns', 'args': [False], 'record_hooks': ['manage_taxonomies_for_attachment_columns', 'manage_media_columns']})
    calls.append({'fn': 'mlt_get_columns', 'args': [True], 'filters': {'manage_taxonomies_for_attachment_columns': ['category']}})
    # get_sortable_columns
    calls.append({'fn': 'mlt_get_sortable_columns', 'args': []})
    # column_cb, column_title, column_author, column_desc, column_date (+ media_date_column_time), column_parent, column_comments, column_default (+ manage_media_custom_column)
    calls.append({'fn': 'mlt_column_cb', 'args': [2001, True]})
    calls.append({'fn': 'mlt_column_cb', 'args': [2001, False]})
    calls.append({'fn': 'mlt_column_title', 'args': [2003, True, False]})
    calls.append({'fn': 'mlt_column_title', 'args': [2003, False, True]})
    calls.append({'fn': 'mlt_column_author', 'args': [2001]})
    calls.append({'fn': 'mlt_column_desc', 'args': [2001]})
    calls.append({'fn': 'mlt_column_date', 'args': [2001], 'filters': {'media_date_column_time': '2025/01/01-custom'}})
    calls.append({'fn': 'mlt_column_date', 'args': [2001]})
    calls.append({'fn': 'mlt_column_parent', 'args': [2001, True]})
    calls.append({'fn': 'mlt_column_parent', 'args': [2002, True]})
    calls.append({'fn': 'mlt_column_parent', 'args': [2002, False]})
    calls.append({'fn': 'mlt_column_comments', 'args': [2001]})
    calls.append({'fn': 'mlt_column_default', 'args': [2001, 'categories']})
    calls.append({'fn': 'mlt_column_default', 'args': [2001, 'my_col'], 'record_hooks': ['manage_media_custom_column']})
    # display_rows
    calls.append({'fn': 'mlt_display_rows', 'args': [False]})
    # get_default_primary_column_name + get_primary_column_aria_label
    calls.append({'fn': 'mlt_get_default_primary_column_name', 'args': []})
    calls.append({'fn': 'mlt_get_primary_column_aria_label', 'args': [2001]})
    # _get_row_actions + media_row_actions + handle_row_actions
    calls.append({'fn': 'mlt_get_row_actions', 'args': [2001, 'Att a', False, False, True], 'filters': {'media_row_actions': {'only': 'x'}}})
    calls.append({'fn': 'mlt_get_row_actions', 'args': [2002, 'Att b', True, False, True]})
    calls.append({'fn': 'mlt_handle_row_actions', 'args': [2001, 'author', 'title', False, False, True]})
    calls.append({'fn': 'mlt_handle_row_actions', 'args': [2001, 'title', 'title', False, False, True]})
    return calls


def image_editor_widgets_calls(fixture):
    calls = []
    # wp-admin/includes/image-edit.php hooks (8)
    calls.append({'fn': 'iew_thumbnails_separately', 'args': []})
    calls.append({'fn': 'iew_thumbnails_separately', 'args': [], 'filters': {'image_edit_thumbnails_separately': True}})
    if fixture is not None:
        png_path = str(fixture / 'img.png')
        jpg_out = str(fixture / 'out.jpg')
        calls.append({'fn': 'iew_save_image_file_hooks', 'args': [True, png_path, 'image/png', 2002], 'filters': {'wp_save_image_editor_file': True}})
        calls.append({'fn': 'iew_save_image_file_hooks', 'args': [False, jpg_out, 'image/jpeg', 2002], 'filters': {'wp_save_image_file': True}})
        calls.append({'fn': 'iew_save_image_file_hooks', 'args': [False, jpg_out, 'image/jpeg', 2002], 'record_hooks': ['jpeg_quality']})
        calls.append({'fn': 'iew_apply_changes_hooks', 'args': [True, []]})
        calls.append({'fn': 'iew_apply_changes_hooks', 'args': [False, []]})
        # wp-includes/class-wp-image-editor.php (4 hooks) + class-wp-image-editor-gd.php (2 hooks)
        calls.append({'fn': 'iew_editor_set_quality', 'args': ['image/jpeg', 82, 3, 2], 'record_hooks': ['wp_editor_set_quality', 'jpeg_quality']})
        calls.append({'fn': 'iew_editor_set_quality', 'args': ['image/jpeg', 82, 3, 2], 'filters': {'wp_editor_set_quality': 75}})
        calls.append({'fn': 'iew_editor_default_mime_type', 'args': ['image/jpeg'], 'record_hooks': ['image_editor_default_mime_type']})
        calls.append({'fn': 'iew_editor_default_mime_type', 'args': ['image/jpeg'], 'filters': {'image_editor_default_mime_type': 'image/png'}})
        calls.append({'fn': 'iew_editor_maybe_exif_rotate', 'args': [png_path], 'record_hooks': ['wp_image_maybe_exif_rotate']})
        calls.append({'fn': 'iew_gd_save_hooks', 'args': [png_path, 'image/png'], 'record_hooks': ['image_save_progressive', 'image_make_intermediate_size']})
    # wp-admin/media-upload.php (4 hooks)
    calls.append({'fn': 'iew_media_upload_dispatch', 'args': [None, None], 'filters': {'media_upload_default_type': 'custom'}, 'record_hooks': ['media_upload_default_type', 'media_upload_default_tab', 'media_upload_custom']})
    calls.append({'fn': 'iew_media_upload_dispatch', 'args': ['image', 'library'], 'record_hooks': ['media_upload_library']})
    # wp-includes/widgets/class-wp-widget-media.php (class + 8 methods + 3 hooks)
    calls.append({'fn': 'wm_get_instance_schema', 'args': ['media_test'], 'filter_patch_array': {'widget_media_test_instance_schema': {'extra': {'type': 'string', 'default': ''}}}})
    calls.append({'fn': 'wm_is_attachment_with_mime_type', 'args': [2001, 'image']})
    calls.append({'fn': 'wm_is_attachment_with_mime_type', 'args': [2003, 'image']})
    calls.append({'fn': 'wm_is_attachment_with_mime_type', 'args': [1001, 'image']})
    calls.append({'fn': 'wm_is_attachment_with_mime_type', 'args': [0, 'image']})
    calls.append({'fn': 'wm_has_content', 'args': [{'attachment_id': 2001, 'url': ''}]})
    calls.append({'fn': 'wm_has_content', 'args': [{'attachment_id': 0, 'url': 'https://example.test/a.jpg'}]})
    calls.append({'fn': 'wm_has_content', 'args': [{'attachment_id': 0, 'url': ''}]})
    w_args = {'before_widget': '<section>', 'after_widget': '</section>', 'before_title': '<h2>', 'after_title': '</h2>'}
    calls.append({'fn': 'wm_widget', 'args': ['media_test', w_args, {'attachment_id': 0, 'url': 'https://example.test/a.jpg', 'title': 'My Media'}], 'record_hooks': ['widget_title']})
    calls.append({'fn': 'wm_widget', 'args': ['media_test', w_args, {'attachment_id': 0, 'url': 'https://example.test/a.jpg', 'title': 'T'}], 'filter_patch_array': {'widget_media_test_instance': {'url': 'https://example.test/b.jpg'}}})
    calls.append({'fn': 'wm_widget', 'args': ['media_test', w_args, {'attachment_id': 0, 'url': '', 'title': 'Empty'}]})
    calls.append({'fn': 'wm_display_media_state', 'args': [[], 2001, []]})
    calls.append({'fn': 'wm_display_media_state', 'args': [[], 2001, [2001]]})
    calls.append({'fn': 'wm_display_media_state', 'args': [['Logo'], 2001, [2001, 2001]]})
    calls.append({'fn': 'wm_lifecycle', 'args': []})
    return calls


def media_widgets_sub_calls():
    calls = []
    # WP_Widget_Categories 4 hooks
    calls.append({'fn': 'wc_hooks', 'args': [False, {'title': 'Topics'}], 'record_hooks': ['widget_title', 'navigation_widgets_format', 'widget_categories_args']})
    calls.append({'fn': 'wc_hooks', 'args': [True, {'title': 'Pick'}], 'record_hooks': ['widget_categories_dropdown_args']})
    # WP_Widget_Media_Audio / Video preview scripts + hooks
    calls.append({'fn': 'wms_audio_preview_scripts', 'args': []})
    calls.append({'fn': 'wms_audio_preview_scripts', 'args': [], 'filters': {'wp_audio_shortcode_library': 'custom'}})
    calls.append({'fn': 'wms_video_preview_scripts', 'args': [], 'record_hooks': ['wp_video_shortcode_library']})
    calls.append({'fn': 'wms_video_preview_scripts', 'args': [], 'filters': {'wp_video_shortcode_library': 'custom'}})
    # enqueue_admin_scripts for all 4 subclasses (+ widget_media_gallery_instance_schema)
    for kind in ('audio', 'gallery', 'image', 'video'):
        c = {'fn': 'wms_enqueue_admin', 'args': [kind]}
        if kind == 'gallery':
            c['filter_patch_array'] = {'widget_media_gallery_instance_schema': {'x': {'type': 'string', 'default': ''}}}
        calls.append(c)
    # render_control_template_scripts for audio + video
    calls.append({'fn': 'wms_templates', 'args': ['audio']})
    calls.append({'fn': 'wms_templates', 'args': ['video']})
    # render_media for audio, gallery, image, video
    calls.append({'fn': 'wms_render', 'args': ['audio', {'url': ''}]})
    calls.append({'fn': 'wms_render', 'args': ['audio', {'url': 'https://example.test/song.xyz'}]})
    calls.append({'fn': 'wms_render', 'args': ['gallery', {'ids': [999999]}]})
    calls.append({'fn': 'wms_render', 'args': ['image', {'url': 'https://example.test/pic.png', 'alt': 'Pic', 'width': 100, 'height': 50, 'link_type': 'custom', 'link_url': 'https://example.test', 'link_target_blank': True}]})
    calls.append({'fn': 'wms_render', 'args': ['image', {'url': ''}]})
    calls.append({'fn': 'wms_render', 'args': ['video', {'url': ''}]})
    return calls


def custom_image_header_calls(fixture):
    calls = []
    calls.append({'fn': 'cih_construct', 'args': ['my_hdr_cb', 'my_div_cb']})
    calls.append({'fn': 'cih_step', 'args': [None, '']})
    calls.append({'fn': 'cih_step', 'args': [0, '']})
    calls.append({'fn': 'cih_step', 'args': [4, '']})
    calls.append({'fn': 'cih_step', 'args': [2, 'bad-nonce']})
    calls.append({'fn': 'cih_step', 'args': [3, 'bad-nonce']})
    calls.append({'fn': 'cih_includes', 'args': [1, True]})
    calls.append({'fn': 'cih_includes', 'args': [1, False]})
    calls.append({'fn': 'cih_includes', 'args': [2, True]})
    calls.append({'fn': 'cih_help', 'args': []})
    calls.append({'fn': 'cih_init', 'args': [True]})
    calls.append({'fn': 'cih_init', 'args': [False]})
    calls.append({'fn': 'cih_take_action', 'args': []})
    calls.append({'fn': 'cih_js', 'args': [1, True]})
    calls.append({'fn': 'cih_js', 'args': [1, False]})
    calls.append({'fn': 'cih_js', 'args': [2, True]})
    sample_headers = {
        'hdr1': {'url': 'http://example.com/h1.jpg', 'thumbnail_url': 'http://example.com/h1-thumb.jpg', 'alt_text': 'Header 1'},
        'hdr2': {'url': 'http://example.com/h2.jpg', 'thumbnail_url': 'http://example.com/h2-thumb.jpg', 'alt_text': 'Header 2', 'attachment_id': 42},
    }
    calls.append({'fn': 'cih_show_header_selector', 'args': ['default', sample_headers, 'http://example.com/h1.jpg', False]})
    calls.append({'fn': 'cih_step_1', 'args': [False], 'action_count': ['custom_header_options']})
    calls.append({'fn': 'cih_finished', 'args': [], 'action_count': ['custom_header_options']})
    calls.append({'fn': 'cih_step_2', 'args': [False, '', 0]})
    calls.append({'fn': 'cih_step_2', 'args': [True, '/tmp/crop.jpg', 2001], 'filter_suffix': {'wp_create_file_in_uploads': '.rep'}})
    calls.append({'fn': 'cih_step_3', 'args': [False, False, False, '', 0]})
    calls.append({'fn': 'cih_step_3', 'args': [True, True, False, '', 0]})
    calls.append({'fn': 'cih_step_3', 'args': [True, False, False, '/tmp/crop3.jpg', 2001], 'filter_suffix': {'wp_create_file_in_uploads': '.rep3'}})
    calls.append({'fn': 'cih_admin_page', 'args': [False, 1]})
    calls.append({'fn': 'cih_admin_page', 'args': [True, 1]})
    calls.append({'fn': 'cih_admin_page', 'args': [True, 2]})
    calls.append({'fn': 'cih_ajax_header_add', 'args': [False, 2001]})
    calls.append({'fn': 'cih_ajax_header_add', 'args': [True, 0]})
    calls.append({'fn': 'cih_ajax_header_add', 'args': [True, 2001]})
    calls.append({'fn': 'cih_ajax_header_remove', 'args': [False, 2001]})
    calls.append({'fn': 'cih_ajax_header_remove', 'args': [True, 2001]})
    calls.append({'fn': 'cih_ajax_header_crop', 'args': [False, True]})
    calls.append({'fn': 'cih_ajax_header_crop', 'args': [True, False]})
    calls.append({'fn': 'cih_customize_set_last_used', 'args': [None]})
    calls.append({'fn': 'cih_customize_set_last_used', 'args': [2001]})
    calls.append({'fn': 'cih_attachment_fields_to_edit', 'args': [{'a': '1'}]})
    calls.append({'fn': 'cih_filter_upload_tabs', 'args': [{'type': 'From Computer'}]})
    calls.append({'fn': 'cih_get_default_header_images', 'args': []})
    calls.append({'fn': 'cih_get_uploaded_header_images', 'args': []})
    calls.append({'fn': 'cih_get_previous_crop', 'args': []})
    calls.append({'fn': 'cih_header_mod_op', 'args': ['set', 'random-default-image']})
    calls.append({'fn': 'cih_header_mod_op', 'args': ['remove', '']})
    calls.append({'fn': 'cih_header_mod_op', 'args': ['reset', '']})
    calls.append({'fn': 'cih_get_header_dimensions', 'args': [1000, 500, 800, 200, False, False, 0]})
    calls.append({'fn': 'cih_get_header_dimensions', 'args': [1000, 500, 800, 200, True, True, 0]})
    calls.append({'fn': 'cih_get_header_dimensions', 'args': [2000, 1000, 800, 200, True, True, 1600]})
    calls.append({'fn': 'cih_get_header_dimensions', 'args': [1000, 500, 800, 200, False, True, 0]})
    if fixture is not None:
        png_path = str(fixture / 'img.png')
        txt_path = str(fixture / 'hello.txt')
        calls.append({'fn': 'cih_step_2_manage_upload', 'args': ['hello.txt', txt_path]})
        calls.append({'fn': 'cih_create_attachment_object', 'args': [png_path, 2001]})
        calls.append({'fn': 'cih_insert_attachment', 'args': [2001, png_path], 'filter_patch_array': {'wp_header_image_attachment_metadata': {'custom': 'ok'}}})
    return calls


def media_filter_calls():
    calls = []
    for fn, hook in (('wp_get_audio_extensions', 'wp_audio_extensions'), ('wp_get_video_extensions', 'wp_video_extensions')):
        calls.append({'fn': fn, 'args': []})
        calls.append({'fn': fn, 'args': [], 'record_hooks': [hook]})
        calls.append({'fn': fn, 'args': [], 'filters': {hook: ['x', 'y']}})
    calls.append({'fn': 'wp_max_upload_size', 'args': []})
    calls.append({'fn': 'wp_max_upload_size', 'args': [], 'record_hooks': ['upload_size_limit']})
    calls.append({'fn': 'wp_max_upload_size', 'args': [], 'filters': {'upload_size_limit': 12345}})
    att = {'__class': 'stdClass', 'ID': 5, 'post_mime_type': 'audio/mpeg'}
    for ctx_name in ('display', 'js', 'other'):
        calls.append({'fn': 'wp_get_attachment_id3_keys', 'args': [att, ctx_name]})
        calls.append({'fn': 'wp_get_attachment_id3_keys', 'args': [att, ctx_name], 'record_hooks': ['wp_get_attachment_id3_keys']})
    calls.append({'fn': 'wp_get_attachment_id3_keys', 'args': [att], 'filters': {'wp_get_attachment_id3_keys': {'artist': 'A'}}})
    content = ('<p>x</p><audio src="a.mp3"></audio><video controls><source src="v.mp4"/></video>'
               '<iframe src="https://example.com/x"></iframe><embed src="e.swf" /><object data="o.swf"></object><div></div>'
               '<audio src="b.mp3" /> <iframe src="y" >text</iframe> <video>unclosed')
    for types in (None, 'audio', ['video', 'iframe'], [], 'bogus', ['audio', 'bogus']):
        calls.append({'fn': 'get_media_embedded_in_content', 'args': [content, types]})
    calls.append({'fn': 'get_media_embedded_in_content', 'args': [content], 'record_hooks': ['media_embedded_in_content_allowed_types']})
    calls.append({'fn': 'get_media_embedded_in_content', 'args': [content], 'filters': {'media_embedded_in_content_allowed_types': ['audio']}})
    calls.append({'fn': 'get_media_embedded_in_content', 'args': [content], 'filters': {'media_embedded_in_content_allowed_types': []}})
    calls.append({'fn': 'get_media_embedded_in_content', 'args': [content, 'audio'], 'filters': {'media_embedded_in_content_allowed_types': ['video', 'audio']}})
    calls.append({'fn': 'get_media_embedded_in_content', 'args': ['', None]})
    meta = {'width': 1000, 'height': 800, 'file': '2025/01/a.jpg',
            'sizes': {'medium': {'file': 'a-300x240.jpg', 'width': 300, 'height': 240}, 'broken': {}}}
    for size, src, m in [([300, 200], None, None), ([-300, 200], 'a.jpg', None), ([0, 0], None, None), ('medium', 'a.jpg', meta),
                         ('full', 'a.jpg', meta), ('large', 'a.jpg', meta), ('broken', 'a.jpg', meta), ('medium', None, None),
                         ('full', None, {'width': 0, 'height': 0}), ([640, 480], 'a.jpg', meta), (['x'], None, None)]:
        calls.append({'fn': 'wp_calculate_image_sizes', 'args': [size, src, m]})
    calls.append({'fn': 'wp_calculate_image_sizes', 'args': [[300, 200], 'a.jpg', meta, 7], 'record_hooks': ['wp_calculate_image_sizes']})
    calls.append({'fn': 'wp_calculate_image_sizes', 'args': [[300, 200]], 'filters': {'wp_calculate_image_sizes': '100vw'}})
    calls.append({'fn': 'wp_calculate_image_sizes', 'args': [[0, 0]], 'filters': {'wp_calculate_image_sizes': '100vw'}})
    for fn in ('media_upload_text_after', 'media_upload_html_bypass', 'media_upload_flash_bypass'):
        calls.append({'fn': fn, 'args': []})
    for post in ({'ID': 5, 'post_excerpt': 'Cap <b>x</b> & "q"'}, {'ID': 0, 'post_excerpt': ''}, {'ID': 123456, 'post_excerpt': "it's"}):
        calls.append({'fn': 'wp_caption_input_textarea', 'args': [post]})
        for checked in ('none', 'left', 'center', 'right', 'bogus', 'LEFT', 0, '0', 5):
            calls.append({'fn': 'image_align_input_fields', 'args': [post, checked]})
    for kind, post_id, tab in ((None, None, None), ('image', None, None), ('media', 5, None), ('audio', '7', 'library'),
                               ('x y', 0, 'type_url'), ('', 'abc', ''), ('image', 12, 'tab&x=1'), ('media', 0, None)):
        calls.append({'fn': 'get_upload_iframe_src', 'args': [kind, post_id, tab]})
    for kind in ('image', 'media', 'audio'):
        calls.append({'fn': 'get_upload_iframe_src', 'args': [kind, 5, None], 'record_hooks': [kind + '_upload_iframe_src']})
        calls.append({'fn': 'get_upload_iframe_src', 'args': [kind, 5, None], 'filters': {kind + '_upload_iframe_src': 'http://x/y?a=1#frag'}})
    calls.append({'fn': 'get_upload_iframe_src', 'args': [None, 5, None], 'filters': {'_upload_iframe_src': 'http://x/y'}})
    for aid in (2001, 2002, 2004):
        for check in ('', 'thumbnail', 'medium', 'large', 'full', 'bogus', 0, 5):
            calls.append({'fn': 'image_size_input_fields', 'args': [aid, check]})
        calls.append({'fn': 'image_size_input_fields', 'args': [aid], 'record_hooks': ['image_size_names_choose']})
        calls.append({'fn': 'image_size_input_fields', 'args': [aid], 'filters': {'image_size_names_choose': {'thumbnail': 'T', 'custom': 'C <b>', 'full': 'F'}}})
        calls.append({'fn': 'image_size_input_fields', 'args': [aid, 'custom'], 'filters': {'image_size_names_choose': {'custom': 'C', 'medium': 'M'}}})
    for aid in (2001, 2002, 2003, 2004):
        for url_type in ('', 'file', 'post', 'none', 'bogus', 0):
            calls.append({'fn': 'image_link_input_fields', 'args': [aid, url_type]})
    fields = {'url': {'label': 'u'}, 'align': {'label': 'a'}, 'image-size': {'label': 's'}, 'image_url': {'label': 'i'}, 'other': {'label': 'o'}}
    for fn in ('image_attachment_fields_to_edit', 'media_single_attachment_fields_to_edit', 'media_post_single_attachment_fields_to_edit'):
        for form in (fields, {}, {'other': 1}):
            calls.append({'fn': fn, 'args': [form, {'ID': 5}]})
    for can in (False, True):
        calls.append({'fn': 'media_upload_max_image_resize', 'args': [can]})
    for file, allowed in (('style.css', None), ('', None), ('../x.php', None), ('a/../b.php', ['a/../b.php']), ('a/b.php', ['a/b.php']),
                          ('a/b.php', ['c.php']), ('c:/x.php', None), ('../', None), ('x\\y.php', ['x/y.php']), ('plain.php', [])):
        calls.append({'fn': 'validate_file_to_edit', 'args': [file, allowed] if allowed is not None else [file]})
    calls.append({'fn': 'wp_print_file_editor_templates', 'args': []})
    for home, siteurl, script in (('http://x.test', 'http://x.test', '/var/www/index.php'),
                                  ('http://x.test', 'http://x.test/wp', '/var/www/site/wp/wp-admin/index.php'),
                                  ('https://x.test', 'http://X.test/WP/', '/var/www/site/wp/wp-admin/index.php'),
                                  ('http://x.test', 'http://x.test/a/b', 'C:\\www\\a\\b\\wp-admin\\x.php'),
                                  ('http://x.test', 'http://x.test/zz', '/var/www/nothing.php')):
        calls.append({'fn': 'get_home_path', 'args': [home, siteurl, script]})
    for aid in (2001, 2002, 2003, 2004, 2005, 0):
        for size in ('thumbnail', 'medium', 'medium_large', 'large', 'full', 'bogus'):
            calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size]})
    for hook in ('wp_get_attachment_image_src', 'editor_max_image_size', 'wp_constrain_dimensions', 'image_downsize'):
        for aid, size in ((2001, 'medium'), (2001, 'full'), (2002, 'large'), (2003, 'full'), (99999, 'full')):
            calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size], 'record_hooks': [hook]})
    for aid, size in ((2001, 'medium'), (2001, 'full'), (2003, 'full'), (99999, 'full')):
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size],
                      'filters': {'wp_get_attachment_image_src': ['http://x/y.jpg', '55', '66', False]}})
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size], 'filters': {'wp_get_attachment_image_src': False}})
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size], 'filters': {'wp_get_attachment_image_src': 'nope'}})
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size], 'filters': {'image_downsize': ['http://d/z.jpg', 11, 12, True]}})
    for aid, size in ((2001, 'medium'), (2001, 'full'), (2001, 'large'), (2002, 'full')):
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size], 'filters': {'editor_max_image_size': [100, 100]}})
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size], 'filters': {'editor_max_image_size': [0, 0]}})
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [aid, size], 'filters': {'wp_constrain_dimensions': [7, 8]}})
    for aid in (2001, 2002, 2003, 2004, 99999, 1001, 0):
        calls.append({'fn': 'wp_get_attachment_url', 'args': [aid]})
        calls.append({'fn': 'wp_get_attachment_metadata', 'args': [aid]})
        calls.append({'fn': 'wp_get_attachment_url', 'args': [aid], 'record_hooks': ['wp_get_attachment_url']})
        calls.append({'fn': 'wp_get_attachment_metadata', 'args': [aid], 'record_hooks': ['wp_get_attachment_metadata']})
        calls.append({'fn': 'wp_get_attachment_url', 'args': [aid], 'filters': {'wp_get_attachment_url': 'http://f/x.jpg'}})
        calls.append({'fn': 'wp_get_attachment_url', 'args': [aid], 'filters': {'wp_get_attachment_url': ''}})
        calls.append({'fn': 'wp_get_attachment_metadata', 'args': [aid], 'filters': {'wp_get_attachment_metadata': {'width': 5, 'height': 6}}})
        calls.append({'fn': 'wp_get_attachment_metadata', 'args': [aid], 'filters': {'wp_get_attachment_metadata': 'junk'}})
    for size in ('full', 'thumbnail'):
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [2001, size], 'filters': {'wp_get_attachment_url': 'http://f/a.jpg'}})
        calls.append({'fn': 'wp_get_attachment_image_src', 'args': [2001, size], 'filters': {'wp_get_attachment_metadata': {'width': 9, 'height': 8, 'file': 'q.jpg', 'sizes': {'thumbnail': {'file': 't.jpg', 'width': 3, 'height': 2}}}}})
    base = 'http://127.0.0.1:8081/wp-content/uploads/2025/01/'
    smeta = {'width': 1000, 'height': 800, 'file': '2025/01/a.jpg', 'sizes': {
        'thumbnail': {'file': 'a-150x150.jpg', 'width': 150, 'height': 150, 'mime-type': 'image/jpeg'},
        'medium': {'file': 'a-300x240.jpg', 'width': 300, 'height': 240, 'mime-type': 'image/jpeg'},
        'medium_large': {'file': 'a-768x614.jpg', 'width': 768, 'height': 614, 'mime-type': 'image/jpeg'},
        'large': {'file': 'a-1024x819.jpg', 'width': 1024, 'height': 819, 'mime-type': 'image/jpeg'},
        'huge': {'file': 'a-3000x2400.jpg', 'width': 3000, 'height': 2400, 'mime-type': 'image/jpeg'}}}
    for size, src in [([1000, 800], base + 'a.jpg'), ([300, 240], base + 'a-300x240.jpg'), ([768, 614], base + 'a-768x614.jpg'),
                      ([150, 150], base + 'a-150x150.jpg'), ([300, 240], base + 'other.jpg'), ([0, 0], base + 'a.jpg'),
                      ([1000, 800], base + 'a-e1700000000000.jpg'), ([300, 240], base + 'a with space.jpg')]:
        calls.append({'fn': 'wp_calculate_image_srcset', 'args': [size, src, smeta, 7]})
    calls.append({'fn': 'wp_calculate_image_srcset', 'args': [[300, 240], base + 'a-300x240.jpg', {'width': 1, 'height': 1, 'file': 'ab'}, 0]})
    gif_meta = dict(smeta, sizes=dict(smeta['sizes'], thumbnail={'file': 'a-150x150.gif', 'width': 150, 'height': 150, 'mime-type': 'image/gif'}))
    calls.append({'fn': 'wp_calculate_image_srcset', 'args': [[300, 240], base + 'a-300x240.jpg', gif_meta, 0]})
    calls.append({'fn': 'wp_calculate_image_srcset', 'args': [[300, 240], base + 'a.jpg', gif_meta, 0]})
    for hook in ('wp_calculate_image_srcset_meta', 'max_srcset_image_width', 'wp_calculate_image_srcset'):
        calls.append({'fn': 'wp_calculate_image_srcset', 'args': [[300, 240], base + 'a-300x240.jpg', smeta, 7], 'record_hooks': [hook]})
    for flt in ({'max_srcset_image_width': 500}, {'max_srcset_image_width': 0}, {'max_srcset_image_width': 100},
                {'wp_calculate_image_srcset': False}, {'wp_calculate_image_srcset': []},
                {'wp_calculate_image_srcset': {'1': {'url': 'http://u/a b.jpg', 'descriptor': 'w', 'value': 1}, '2': {'url': 'http://u/c.jpg', 'descriptor': 'x', 'value': 2}}},
                {'wp_calculate_image_srcset_meta': {'width': 1, 'height': 1, 'file': 'x/y.jpg', 'sizes': {}}},
                {'wp_calculate_image_srcset_meta': smeta}, {'wp_calculate_image_srcset_meta': 'junk'}):
        calls.append({'fn': 'wp_calculate_image_srcset', 'args': [[300, 240], base + 'a-300x240.jpg', smeta, 7], 'filters': flt})
    for aid in (2001, 2002, 2003, 2004, 99999):
        for size in ('medium', 'full', 'thumbnail', 'bogus', [320, 200]):
            calls.append({'fn': 'wp_calculate_image_sizes_db', 'args': [size, 'a.jpg', None, aid]})
    for size in ('medium', 'full'):
        calls.append({'fn': 'wp_calculate_image_sizes_db', 'args': [size, 'a.jpg', None, 2001], 'record_hooks': ['wp_calculate_image_sizes']})
        calls.append({'fn': 'wp_calculate_image_sizes_db', 'args': [size, 'a.jpg', None, 2001], 'filters': {'wp_calculate_image_sizes': '100vw'}})
        calls.append({'fn': 'wp_calculate_image_sizes_db', 'args': [size, None, {'width': 50, 'height': 40, 'sizes': {'medium': {'width': 20, 'height': 10}}}, 2001],
                      'record_hooks': ['wp_calculate_image_sizes']})
    # get_image_tag + get_image_tag_class / get_image_tag filters
    for aid in (2001, 2002, 2003, 99999):
        calls.append({'fn': 'get_image_tag', 'args': [aid, 'Alt text', 'Title text', 'left', 'medium']})
    calls.append({'fn': 'get_image_tag', 'args': [2001, 'Alt', '', 'none', [300, 240]]})
    calls.append({'fn': 'get_image_tag', 'args': [2001, 'Alt', 'Tit', 'right', 'medium'], 'record_hooks': ['get_image_tag_class', 'get_image_tag']})
    calls.append({'fn': 'get_image_tag', 'args': [2001, 'Alt', 'Tit', 'right', 'medium'], 'filters': {'get_image_tag_class': 'custom-cls'}})
    calls.append({'fn': 'get_image_tag', 'args': [2001, 'Alt', 'Tit', 'right', 'medium'], 'filters': {'get_image_tag': '<figure/>'}})
    # wp_get_attachment_image + wp_get_attachment_image filter
    for aid, size in ((2001, 'medium'), (2001, 'full'), (2002, 'thumbnail'), (2003, 'full'), (99999, 'medium')):
        calls.append({'fn': 'wp_get_attachment_image', 'args': [aid, size]})
        calls.append({'fn': 'wp_get_attachment_image', 'args': [aid, size], 'record_hooks': ['wp_get_attachment_image']})
    calls.append({'fn': 'wp_get_attachment_image', 'args': [2001, 'medium', False, {'class': 'my-img', 'alt': 'A & B'}],
                  'record_hooks': ['wp_get_attachment_image']})
    calls.append({'fn': 'wp_get_attachment_image', 'args': [2001, 'medium'], 'filters': {'wp_get_attachment_image': '<picture/>'}})
    calls.append({'fn': 'wp_get_attachment_image', 'args': [99999, 'medium'], 'filters': {'wp_get_attachment_image': '<fallback/>'}})
    # image_get_intermediate_size + filter
    for aid in (2001, 2002, 2003, 99999):
        for size in ('thumbnail', 'medium', 'large', 'bogus', [300, 240], [100, 100]):
            calls.append({'fn': 'image_get_intermediate_size', 'args': [aid, size]})
    calls.append({'fn': 'image_get_intermediate_size', 'args': [2001, 'medium'], 'record_hooks': ['image_get_intermediate_size']})
    calls.append({'fn': 'image_get_intermediate_size', 'args': [2001, [300, 240]], 'record_hooks': ['image_get_intermediate_size']})
    calls.append({'fn': 'image_get_intermediate_size', 'args': [2001, 'medium'],
                  'filters': {'image_get_intermediate_size': {'file': 'x.jpg', 'width': 12, 'height': 34}}})
    calls.append({'fn': 'wp_get_attachment_image_src', 'args': [2001, 'medium'],
                  'filters': {'image_get_intermediate_size': {'file': 'x.jpg', 'width': 12, 'height': 34}}})
    # get_attached_media + get_attached_media_args / get_attached_media filters
    for mtype, pid in (('image', 1001), ('', 1001), ('application/pdf', 1001), ('audio', 1001), ('image', 99999), ('image', 0)):
        calls.append({'fn': 'get_attached_media', 'args': [mtype, pid]})
    calls.append({'fn': 'get_attached_media', 'args': ['image', 1001], 'record_hooks': ['get_attached_media_args', 'get_attached_media']})
    calls.append({'fn': 'get_attached_media', 'args': ['image', 1001], 'filters': {'get_attached_media': []}})
    calls.append({'fn': 'get_attached_media', 'args': ['image', 1001],
                  'filters': {'get_attached_media_args': {'post_parent': 1001, 'post_type': 'attachment', 'post_mime_type': 'application/pdf', 'posts_per_page': -1, 'orderby': 'menu_order', 'order': 'ASC'}}})
    # get_intermediate_image_sizes + intermediate_image_sizes filter
    calls.append({'fn': 'get_intermediate_image_sizes', 'args': []})
    calls.append({'fn': 'get_intermediate_image_sizes', 'args': [], 'record_hooks': ['intermediate_image_sizes']})
    calls.append({'fn': 'get_intermediate_image_sizes', 'args': [], 'filters': {'intermediate_image_sizes': ['thumb', 'custom']}})
    # attachment_url_to_postid + pre_attachment_url_to_postid / attachment_url_to_postid filters
    for url in ('http://127.0.0.1:8081/wp-content/uploads/2025/01/a.jpg',
                'https://127.0.0.1:8081/wp-content/uploads/2025/01/b.png',
                'http://127.0.0.1:8081/wp-content/uploads/2025/01/missing.jpg',
                '2025/01/c.pdf', ''):
        calls.append({'fn': 'attachment_url_to_postid', 'args': [url]})
    calls.append({'fn': 'attachment_url_to_postid', 'args': ['http://127.0.0.1:8081/wp-content/uploads/2025/01/a.jpg'],
                  'record_hooks': ['pre_attachment_url_to_postid', 'attachment_url_to_postid']})
    calls.append({'fn': 'attachment_url_to_postid', 'args': ['http://127.0.0.1:8081/wp-content/uploads/2025/01/missing.jpg'],
                  'record_hooks': ['pre_attachment_url_to_postid', 'attachment_url_to_postid']})
    calls.append({'fn': 'attachment_url_to_postid', 'args': ['http://127.0.0.1:8081/wp-content/uploads/2025/01/a.jpg'],
                  'filters': {'pre_attachment_url_to_postid': 777}})
    calls.append({'fn': 'attachment_url_to_postid', 'args': ['http://127.0.0.1:8081/wp-content/uploads/2025/01/a.jpg'],
                  'filters': {'pre_attachment_url_to_postid': 0}})
    calls.append({'fn': 'attachment_url_to_postid', 'args': ['http://127.0.0.1:8081/wp-content/uploads/2025/01/missing.jpg'],
                  'filters': {'attachment_url_to_postid': 888}})
    # wp_audio_shortcode + 4 hooks
    calls.append({'fn': 'wp_audio_shortcode', 'args': [{'src': 'http://example.com/a.mp3'}]})
    calls.append({'fn': 'wp_audio_shortcode', 'args': [{'src': 'http://example.com/a.mp3'}],
                  'record_hooks': ['wp_audio_shortcode_override', 'wp_audio_shortcode_library', 'wp_audio_shortcode_class', 'wp_audio_shortcode']})
    calls.append({'fn': 'wp_audio_shortcode', 'args': [{'src': 'http://example.com/a.mp3'}],
                  'filters': {'wp_audio_shortcode_override': '<custom-audio/>'}})
    calls.append({'fn': 'wp_audio_shortcode', 'args': [{'src': 'http://example.com/a.mp3'}],
                  'filters': {'wp_audio_shortcode_library': 'custom', 'wp_audio_shortcode_class': 'my-audio'}})
    calls.append({'fn': 'wp_audio_shortcode', 'args': [{'src': 'http://example.com/a.mp3'}],
                  'filters': {'wp_audio_shortcode': '<wrapped-audio/>'}})
    # wp_video_shortcode + 4 hooks
    calls.append({'fn': 'wp_video_shortcode', 'args': [{'src': 'http://example.com/v.mp4'}]})
    calls.append({'fn': 'wp_video_shortcode', 'args': [{'src': 'http://example.com/v.mp4'}],
                  'record_hooks': ['wp_video_shortcode_override', 'wp_video_shortcode_library', 'wp_video_shortcode_class', 'wp_video_shortcode']})
    calls.append({'fn': 'wp_video_shortcode', 'args': [{'src': 'http://example.com/v.mp4'}],
                  'filters': {'wp_video_shortcode_override': '<custom-video/>'}})
    calls.append({'fn': 'wp_video_shortcode', 'args': [{'src': 'http://example.com/v.mp4'}],
                  'filters': {'wp_video_shortcode_library': 'custom', 'wp_video_shortcode_class': 'my-video'}})
    calls.append({'fn': 'wp_video_shortcode', 'args': [{'src': 'http://example.com/v.mp4'}],
                  'filters': {'wp_video_shortcode': '<wrapped-video/>'}})
    # gallery_shortcode + post_gallery / use_default_gallery_style / gallery_style
    calls.append({'fn': 'gallery_shortcode', 'args': [{'ids': '2001'}],
                  'record_hooks': ['post_gallery', 'use_default_gallery_style', 'gallery_style']})
    calls.append({'fn': 'gallery_shortcode', 'args': [{'ids': '2001'}],
                  'filters': {'post_gallery': '<custom-gallery/>'}})
    calls.append({'fn': 'gallery_shortcode', 'args': [{'ids': '2001'}],
                  'filters': {'use_default_gallery_style': True}})
    calls.append({'fn': 'gallery_shortcode', 'args': [{'ids': '2001'}],
                  'filters': {'use_default_gallery_style': False, 'gallery_style': '<div class="g">'}})
    # get_post_galleries + get_post_gallery (post 2009 has [gallery ids="2001"])
    calls.append({'fn': 'get_post_galleries', 'args': [1001, False]})
    calls.append({'fn': 'get_post_galleries', 'args': [2009, False], 'record_hooks': ['get_post_galleries']})
    calls.append({'fn': 'get_post_galleries', 'args': [2009, False], 'filters': {'get_post_galleries': ['custom']}})
    calls.append({'fn': 'get_post_gallery', 'args': [2009, False], 'record_hooks': ['get_post_gallery']})
    calls.append({'fn': 'get_post_gallery', 'args': [2009, False], 'filters': {'get_post_gallery': '<g/>'}})
    # wp_playlist_shortcode + post_playlist / wp_playlist_scripts
    calls.append({'fn': 'wp_playlist_shortcode', 'args': [{'ids': '2001'}],
                  'record_hooks': ['post_playlist', 'wp_playlist_scripts']})
    calls.append({'fn': 'wp_playlist_shortcode', 'args': [{'ids': '2001'}],
                  'filters': {'post_playlist': '<custom-playlist/>'}})
    for url in ('https://example.com/a.mp3', 'a b.mp3?x=1&y=2', '', "http://x/'q\"'"):
        calls.append({'fn': 'wp_mediaelement_fallback', 'args': [url]})
    calls.append({'fn': 'wp_mediaelement_fallback', 'args': ['https://example.com/a.mp3'], 'record_hooks': ['wp_mediaelement_fallback']})
    calls.append({'fn': 'wp_mediaelement_fallback', 'args': ['u'], 'filters': {'wp_mediaelement_fallback': '<b>x</b>'}})
    img = '<img src="a.jpg" width="10" height="10" />'
    for attr, content in [({'width': 100, 'caption': 'Cap'}, img), ({'width': 100, 'id': 'attachment_5', 'caption': 'Cap'}, img),
                          ({'width': 100, 'id': 'attachment_5', 'caption': 'Cap 2', 'align': 'alignright', 'class': 'extra'}, img),
                          ({'width': 100, 'id': 'a b', 'caption_id': 'cid', 'caption': 'x'}, img),
                          ({'width': 0, 'caption': 'x'}, img), ({'width': 100}, img + ' tail text'), ({}, img), ({'width': 20, 'caption': 'Q &amp; A'}, img)]:
        calls.append({'fn': 'img_caption_shortcode', 'args': [attr, content]})
    calls.append({'fn': 'img_caption_shortcode', 'args': [{'width': 100, 'caption': 'C'}, img], 'record_hooks': ['img_caption_shortcode', 'img_caption_shortcode_width']})
    calls.append({'fn': 'img_caption_shortcode', 'args': [{'width': 100, 'caption': 'C'}, img], 'filters': {'img_caption_shortcode': '<custom/>'}})
    calls.append({'fn': 'img_caption_shortcode', 'args': [{'width': 100, 'caption': 'C'}, img], 'filters': {'img_caption_shortcode_width': 55}})
    dims = [(800, 600, 400, 300), (800, 600, 0, 300), (800, 600, 400, 0), (800, 600, 0, 0), (100, 100, 400, 300), (465, 700, 177, 177),
            (1, 1000, 10, 10), (1000, 1, 10, 10), (0, 0, 10, 10), (300, 200, 299, 0), (300, 200, 0, 199), (5000, 3000, 1024, 1024)]
    for w, h, mw, mh in dims:
        calls.append({'fn': 'wp_constrain_dimensions', 'args': [w, h, mw, mh]})
    calls.append({'fn': 'wp_constrain_dimensions', 'args': [800, 600, 400, 300], 'record_hooks': ['wp_constrain_dimensions']})
    calls.append({'fn': 'wp_constrain_dimensions', 'args': [800, 600, 0, 0], 'record_hooks': ['wp_constrain_dimensions']})
    calls.append({'fn': 'wp_constrain_dimensions', 'args': [800, 600, 400, 300], 'filters': {'wp_constrain_dimensions': [1, 2]}})
    for ow, oh, dw, dh, crop in [
        (800, 600, 400, 300, False), (800, 600, 400, 300, True), (800, 600, 150, 150, True), (800, 600, 150, 150, False),
        (800, 600, 0, 300, False), (800, 600, 400, 0, True), (100, 100, 200, 200, False), (100, 100, 200, 200, True),
        (100, 100, 100, 100, False), (100, 100, 99, 99, False), (100, 100, 100, 99, True), (0, 100, 10, 10, False),
        (100, 100, 0, 0, False), (800, 600, 150, 150, ['left', 'top']), (800, 600, 150, 150, ['right', 'bottom']),
        (800, 600, 150, 150, ['left']), (800, 600, 150, 150, ['center', 'bottom']), (1000, 1, 10, 10, True), (3, 1000, 10, 10, True),
        (800, 600, 800, 600, False), (801, 600, 800, 600, False),
    ]:
        calls.append({'fn': 'image_resize_dimensions', 'args': [ow, oh, dw, dh, crop]})
    calls.append({'fn': 'image_resize_dimensions', 'args': [800, 600, 400, 300, False], 'record_hooks': ['image_resize_dimensions']})
    calls.append({'fn': 'image_resize_dimensions', 'args': [800, 600, 400, 300, False], 'filters': {'image_resize_dimensions': [0, 0, 1, 2, 3, 4, 5, 6]}})
    calls.append({'fn': 'image_resize_dimensions', 'args': [100, 100, 100, 100, False], 'record_hooks': ['wp_image_resize_identical_dimensions']})
    calls.append({'fn': 'image_resize_dimensions', 'args': [100, 100, 100, 100, False], 'filters': {'wp_image_resize_identical_dimensions': True}})
    return calls


def ancestor_calls():
    calls = []
    for oid, otype, rtype in [(12, 'category', ''), (11, 'category', ''), (10, 'category', ''), (16, 'category', ''), (14, 'category', 'taxonomy'),
                              (20, 'post_tag', ''), (20, 'post_tag', 'taxonomy'), (99999, 'category', ''), (0, 'category', ''), ('12', 'category', ''),
                              (1008, 'page', ''), (1007, 'page', ''), (1006, 'page', ''), (1009, 'page', ''), (1010, 'page', ''), (1011, 'page', ''),
                              (1001, 'post', ''), (99999, 'page', ''), (1008, 'page', 'post_type'), (1008, 'bogus', ''), (1008, 'page', 'other'),
                              (12, 'category', 'post_type')]:
        calls.append({'fn': 'get_ancestors', 'args': [oid, otype, rtype]})
    calls.append({'fn': 'get_ancestors', 'args': [12, 'category'], 'record_hooks': ['get_ancestors']})
    calls.append({'fn': 'get_ancestors', 'args': [0, 'category'], 'record_hooks': ['get_ancestors']})
    calls.append({'fn': 'get_ancestors', 'args': [12, 'category'], 'filters': {'get_ancestors': [1, 2]}})
    for args in [{'taxonomy': 'category'}, {'taxonomy': 'category', 'hide_empty': True}, {'taxonomy': 'post_tag', 'ignore_empty': True},
                 {'taxonomy': ['category', 'post_tag']}, {'taxonomy': 'category', 'parent': 10}, {'taxonomy': 'category', 'search': 'ne'}, {}, 'category',
                 'post_tag', 'bogus_tax', ['category'], {'taxonomy': 'bogus_tax'}, 'taxonomy=post_tag&hide_empty=1']:
        calls.append({'fn': 'wp_count_terms', 'args': [args]})
    calls.append({'fn': 'wp_count_terms', 'args': ['category', {'hide_empty': True}]})
    calls.append({'fn': 'wp_count_terms', 'args': ['category', {'ignore_empty': True, 'parent': 0}]})
    calls.append({'fn': 'wp_count_terms', 'args': [['category', 'post_tag'], {'hide_empty': True}]})
    return calls


def rewrite_function_calls():
    calls = []
    for base in ('', '/index.php/', '/index.php/topic/', '/topic/', 'a/b', '//x//', '0', '/index.php/'):
        calls.append({'fn': '_wp_filter_taxonomy_base', 'args': [base]})
    for perm in ('/%postname%/', '', '/index.php/%year%/%postname%/'):
        for ops in [
            [['add_rewrite_tag', '%custom%', '([^/]+)', 'custom=']],
            [['add_rewrite_tag', '%custom%', '([^/]+)']],
            [['add_rewrite_tag', '%custom%', '([^/]+)'], ['add_rewrite_tag', '%custom%', '(\\d+)', 'x=']],
            [['add_rewrite_tag', 'custom', 'x'], ['add_rewrite_tag', '%a', 'x'], ['add_rewrite_tag', '%%', 'x'], ['add_rewrite_tag', '%ab%', 'x']],
            [['add_rewrite_tag', '%year%', '([0-9]{4})', 'year=']],
            [['remove_rewrite_tag', '%year%'], ['remove_rewrite_tag', '%nothing%']],
            [['add_rewrite_tag', '%a_b%', '(x)'], ['remove_rewrite_tag', '%a_b%']],
            [['add_permastruct', 'thing', '/thing/%thing%', {}]],
            [['add_permastruct', 'thing', '/thing/%thing%', {'with_front': False}]],
            [['add_permastruct', 'thing', '/thing/%thing%', {'ep_mask': 512, 'with_front': True}]],
            [['add_permastruct', 'thing', '/thing/%thing%', False]],
            [['add_permastruct', 'thing', '/a'], ['add_permastruct', 'thing', '/b', {'ep_mask': 3}]],
            [['add_permastruct', 'thing', '/a'], ['remove_permastruct', 'thing'], ['remove_permastruct', 'nothing']],
            [['add_rewrite_rule', '^foo/?$', 'index.php?pagename=foo']],
            [['add_rewrite_rule', '^foo/?$', 'index.php?pagename=foo', 'top'], ['add_rewrite_rule', '^bar/?$', 'index.php?x=1']],
            [['add_rewrite_rule', '^ext/?$', 'other.php?x=1']],
            [['add_rewrite_rule', '^foo/?$', 'index.php'], ['add_rewrite_rule', '^foo/?$', 'index.php?p=2', 'weird']],
            [['add_rewrite_rule', '^ext/?$', 'static.html'], ['add_rewrite_rule', '^ext/?$', 'static2.html', 'top']],
            [['add_rewrite_rule', '^a$', 'index.php?a=1'], ['add_rewrite_rule', '^b$', 'index.php?b=1', 'top'], ['add_rewrite_rule', '^a$', 'index.php?a=2']],
            [['add_rewrite_endpoint', 'myep', 1]],
            [['add_rewrite_endpoint', 'myep', 4, 'custom_qv']],
            [['add_rewrite_endpoint', 'myep', 4, False]],
            [['add_rewrite_endpoint', 'myep', 4, None], ['add_rewrite_endpoint', 'other', 8, True]],
            [['add_rewrite_endpoint', 'myep', 4, 'page'], ['add_rewrite_endpoint', 'myep', 8, 'page']],
            [['add_permastruct', 'one', '/1'], ['add_permastruct', 'two', '/2', {'with_front': False}], ['remove_permastruct', 'one']],
        ]:
            calls.append({'fn': 'rewrite_ops', 'args': [perm, ops]})
    return calls


def numeric_slug_calls():
    calls = []
    for perm, vars_ in [
        ('/%postname%/', {'year': '2025'}), ('/%postname%/', {'year': '2025', 'monthnum': '2'}), ('/%postname%/', {'year': '2025', 'monthnum': '3'}),
        ('/%postname%/', {'year': '2025', 'monthnum': '3/'}), ('/%postname%/', {'monthnum': '2025'}), ('/%postname%/', {'day': '2025'}),
        ('/%postname%/', {'year': 'post-1'}), ('/%postname%/', {'year': 'nonexistent'}), ('/%postname%/', {}), ('/%postname%/', {'name': 'x'}),
        ('/%postname%/', {'year': '2025', 'monthnum': 'x', 'day': '1'}),
        ('/%year%/%postname%/', {'year': '2025', 'monthnum': '07'}), ('/%year%/%postname%/', {'year': '2024', 'monthnum': '07'}),
        ('/%year%/%postname%/', {'year': '2024', 'monthnum': '07', 'day': '3'}), ('/%year%/%postname%/', {'year': '2025', 'day': '07'}),
        ('/%year%/%postname%/', {'year': '2024', 'day': '07'}), ('/%year%/%postname%/', {'year': '2024'}), ('/%year%/%postname%/', {'monthnum': '07'}),
        ('/%year%/%monthnum%/%postname%/', {'year': '2024', 'monthnum': '07', 'day': '07'}), ('/%year%/%monthnum%/%postname%/', {'year': '2024', 'monthnum': '06', 'day': '07'}),
        ('/%year%/%monthnum%/%postname%/', {'year': '2025', 'monthnum': '03', 'day': '2025'}), ('/%year%/%monthnum%/%postname%/', {'year': '2025', 'monthnum': '03', 'day': '2'}),
        ('/%year%/%monthnum%/%postname%/', {'year': '2025', 'monthnum': '03'}),
        ('/%category%/%postname%/', {'year': '2025'}), ('/archives/%post_id%', {'year': '2025'}), ('', {'year': '2025'}), ('/blog/%postname%', {'year': '2025'}),
        ('/%postname%/', {'year': '2025', 'monthnum': '2', 'day': '3', 'name': 'keep', 'page': 5}),
    ]:
        calls.append({'fn': 'wp_resolve_numeric_slug_conflicts', 'args': [perm, vars_]})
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


def make_file_fixture(local):
    import shutil
    base = local / f'file-api-{os.getpid()}'
    shutil.rmtree(base, ignore_errors=True)
    (base / 'tree' / 'a' / 'b').mkdir(parents=True)
    (base / 'tree' / 'empty-dir').mkdir()
    (base / 'tree' / 'skip').mkdir()
    (base / 'tree' / '.hidden').mkdir()
    (base / 'hello.txt').write_text('hello\n')
    (base / 'empty.txt').write_text('')
    import struct, zlib
    def png(w, h):
        def chunk(kind, data):
            body = kind + data
            return struct.pack('>I', len(data)) + body + struct.pack('>I', zlib.crc32(body) & 0xffffffff)
        raw = b''.join(b'\x00' + b'\x00\x00\x00' * w for _ in range(h))
        return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
                + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b''))
    (base / 'img.png').write_bytes(png(3, 2))
    (base / 'img.gif').write_bytes(b'GIF89a\x02\x00\x03\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff;')
    (base / 'img.bmp').write_bytes(b'BM' + struct.pack('<IHHI', 66, 0, 0, 54) + struct.pack('<IiiHHIIiiII', 40, 2, 2, 1, 24, 0, 12, 0, 0, 0, 0) + b'\x00' * 12)
    (base / 'trunc.png').write_bytes(b'\x89PNG\r\n\x1a\n')
    (base / 'text.png').write_text('not an image')
    (base / 'icon.svg').write_text('<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"></svg>')
    (base / 'tpl.php').write_text('<?php\n/*\nTemplate Name: My Tpl */ \n*/\n')
    (base / 'tpl2.php').write_text('<?php\n/* tEmPlAtE nAmE:   Spaced Name   \nOther */\n')
    (base / 'plain.php').write_text('<?php echo 1;')
    (base / 'crlf.php').write_bytes(b'<?php\r\n/* Template Name: Crlf Tpl\r\n*/')
    for rel in ('tree/top.txt', 'tree/a/one.php', 'tree/a/b/two.js', 'tree/skip/ignored.txt', 'tree/.hidden/h.txt', 'tree/.dotfile'):
        (base / rel).write_text('x')
    return base


def cases(native, root, local, binary, config, selected, fetch=None):
    if selected is None or selected in ('taxonomy-api:file-helpers', 'taxonomy-api:image-walker-split', 'taxonomy-api:image-editor-widgets', 'taxonomy-api:custom-image-header', 'taxonomy-api:rest-attachments-controller', 'taxonomy-api:icons-and-pattern-cats'):
        fixture = make_file_fixture(local)
        file_calls = file_helper_calls(fixture) if selected in (None, 'taxonomy-api:file-helpers') else []
    else:
        fixture, file_calls = None, []
    try:
        return _cases(native, root, local, binary, config, selected, file_calls, fixture)
    finally:
        if fixture is not None:
            import shutil
            shutil.rmtree(fixture, ignore_errors=True)


def rest_taxonomies_terms_calls():
    calls = []

    def add(fn, args=(), **extra):
        calls.append({'fn': fn, 'args': list(args), **extra})

    # 1. WP_REST_Term_Meta_Fields
    for tax in ('category', 'post_tag', 'nav_menu'):
        add('rest_term_meta_fields', [tax])

    # 2. WP_REST_Taxonomies_Controller
    add('rest_tax_construct')
    add('rest_tax_register_routes')
    add('rest_tax_collection_params')
    add('rest_tax_item_schema')
    add('rest_tax_get_items_perm', [0, {'context': 'view'}])
    add('rest_tax_get_items_perm', [0, {'context': 'edit'}])
    add('rest_tax_get_items_perm', [1, {'context': 'edit'}])
    add('rest_tax_get_items_perm', [1, {'context': 'edit', 'type': 'post'}])
    add('rest_tax_get_items_perm', [1, {'context': 'edit', 'type': 'nonexistent'}])
    add('rest_tax_get_items', [0, {'context': 'view'}, 'GET'])
    add('rest_tax_get_items', [0, {'context': 'view', 'type': 'post'}, 'GET'])
    add('rest_tax_get_items', [1, {'context': 'edit'}, 'GET'])
    add('rest_tax_get_items', [0, {'context': 'view'}, 'HEAD'])
    add('rest_tax_get_item_perm', [0, {'taxonomy': 'category', 'context': 'view'}])
    add('rest_tax_get_item_perm', [0, {'taxonomy': 'link_category', 'context': 'view'}])
    add('rest_tax_get_item_perm', [0, {'taxonomy': 'category', 'context': 'edit'}])
    add('rest_tax_get_item_perm', [1, {'taxonomy': 'category', 'context': 'edit'}])
    add('rest_tax_get_item_perm', [0, {'taxonomy': 'nonexistent', 'context': 'view'}])
    add('rest_tax_get_item', [0, {'taxonomy': 'category', 'context': 'view'}, 'GET'])
    add('rest_tax_get_item', [0, {'taxonomy': 'category', 'context': 'view'}, 'GET'], filters={'rest_prepare_taxonomy': {'__class': 'WP_Error', 'errors': {'filtered_tax': ['ok']}, 'error_data': []}})
    add('rest_tax_get_item', [0, {'taxonomy': 'post_tag', 'context': 'embed'}, 'GET'])
    add('rest_tax_get_item', [1, {'taxonomy': 'category', 'context': 'edit'}, 'GET'])
    add('rest_tax_get_item', [0, {'taxonomy': 'nonexistent', 'context': 'view'}, 'GET'])
    add('rest_tax_get_item', [0, {'taxonomy': 'category', 'context': 'view'}, 'HEAD'], filters={'rest_prepare_taxonomy': {'__class': 'WP_Error', 'errors': {'filtered_head': ['ok']}, 'error_data': []}})
    add('rest_tax_prepare_links', ['category'])
    add('rest_tax_prepare_links', ['post_tag'])

    # 3. WP_REST_Terms_Controller
    for tax in ('category', 'post_tag'):
        add('rest_terms_construct', [tax])
        add('rest_terms_register_routes', [tax])
        add('rest_terms_item_schema', [tax])
    for tax in ('category', 'post_tag', 'link_category', 'bogus'):
        add('rest_terms_allowed', [tax])
    add('rest_terms_collection_params', ['category'], filter_patch_array={'rest_category_collection_params': {'custom_param': {'type': 'string'}}})
    add('rest_terms_collection_params', ['post_tag'], filter_patch_array={'rest_post_tag_collection_params': {'custom_tag_param': {'type': 'boolean'}}})
    add('rest_terms_get_term', ['category', 10])
    add('rest_terms_get_term', ['category', 20])
    add('rest_terms_get_term', ['category', 0])
    add('rest_terms_get_term', ['category', 99999])
    add('rest_terms_get_item_perm', ['category', 0, {'id': 10, 'context': 'view'}])
    add('rest_terms_get_item_perm', ['category', 0, {'id': 10, 'context': 'edit'}])
    add('rest_terms_get_item_perm', ['category', 1, {'id': 10, 'context': 'edit'}])
    add('rest_terms_get_item_perm', ['category', 0, {'id': 99999, 'context': 'view'}])
    add('rest_terms_get_item', ['category', 0, {'id': 10, 'context': 'view'}, 'GET'], record_hooks=['rest_prepare_category'])
    add('rest_terms_get_item', ['category', 0, {'id': 11, 'context': 'view'}, 'GET'])
    add('rest_terms_get_item', ['category', 0, {'id': 10, 'context': 'embed'}, 'GET'])
    add('rest_terms_get_item', ['category', 0, {'id': 10, 'context': 'view'}, 'HEAD'], record_hooks=['rest_prepare_category'])
    add('rest_terms_get_items', ['category', 0, {'per_page': 5, 'page': 1}, 'GET'], record_hooks=['rest_category_query'])
    add('rest_terms_get_items', ['category', 0, {'per_page': 5, 'page': 1}, 'HEAD'])
    add('rest_terms_prepare_db', ['category', {'name': 'Prep', 'slug': 'prep', 'description': 'd', 'parent': 10}], record_hooks=['rest_pre_insert_category'])
    add('rest_terms_create_perm', ['category', 0])
    add('rest_terms_create_perm', ['category', 1])
    add('rest_terms_create_perm', ['post_tag', 1])
    add('rest_terms_create_perm', ['link_category', 1])
    add('rest_terms_create', ['post_tag', 1, {'name': 'Bad Parent', 'parent': 10}])
    add('rest_terms_create', ['category', 1, {'name': 'Missing Parent', 'parent': 99999}])
    add('rest_terms_create', ['category', 1, {'name': 'News'}])
    add('rest_terms_create', ['category', 1, {'name': 'REST Created Cat', 'description': 'via rest'}], snapshot=True, record_hooks=['rest_pre_insert_category', 'rest_insert_category', 'rest_after_insert_category'])
    add('rest_terms_update_perm', ['category', 0, {'id': 10}])
    add('rest_terms_update_perm', ['category', 1, {'id': 10}])
    add('rest_terms_update_perm', ['category', 1, {'id': 99999}])
    add('rest_terms_update', ['post_tag', 1, {'id': 20, 'parent': 10}])
    add('rest_terms_update', ['category', 1, {'id': 10, 'parent': 99999}])
    add('rest_terms_update', ['category', 1, {'id': 15, 'name': 'REST Updated Cat', 'description': 'updated'}], snapshot=True, record_hooks=['rest_pre_insert_category', 'rest_insert_category', 'rest_after_insert_category'])
    add('rest_terms_delete_perm', ['category', 0, {'id': 15}])
    add('rest_terms_delete_perm', ['category', 1, {'id': 15}])
    add('rest_terms_delete_perm', ['category', 1, {'id': 99999}])
    add('rest_terms_delete', ['category', 1, {'id': 15, 'force': False}])
    add('rest_terms_delete', ['category', 1, {'id': 15, 'force': True}], snapshot=True, record_hooks=['rest_delete_category'])

    # 4. WP_REST_Term_Search_Handler
    add('rest_term_search_construct')
    add('rest_term_search_items', [{'subtype': ['any'], 'search': 'News', 'page': 1, 'per_page': 10}], record_hooks=['rest_term_search_query'])
    add('rest_term_search_items', [{'subtype': ['post_tag'], 'page': 1, 'per_page': 10}])
    add('rest_term_search_prepare_item', [10, ['id', 'title', 'url', 'type']])
    add('rest_term_search_prepare_item', [20, ['id', 'title']])
    add('rest_term_search_prepare_links', [10])
    add('rest_term_search_prepare_links', [20])

    # 5. WP_Sitemaps_Taxonomies
    add('sitemaps_tax_construct')
    add('sitemaps_tax_subtypes', [])
    add('sitemaps_tax_subtypes', [], filters={'wp_sitemaps_taxonomies': {'category': True}})
    add('sitemaps_tax_query_args', ['category'], record_hooks=['wp_sitemaps_taxonomies_query_args'])
    add('sitemaps_tax_url_list', [1, 'category'], record_hooks=['wp_sitemaps_taxonomies_pre_url_list', 'wp_sitemaps_taxonomies_entry', 'wp_sitemaps_taxonomies_query_args'])
    add('sitemaps_tax_url_list', [1, 'link_category'])
    add('sitemaps_tax_url_list', [1, 'category'], filters={'wp_sitemaps_taxonomies_pre_url_list': [{'loc': 'http://example.org/custom'}]})
    add('sitemaps_tax_max_pages', [''])
    add('sitemaps_tax_max_pages', ['category'], record_hooks=['wp_sitemaps_taxonomies_pre_max_num_pages', 'wp_sitemaps_taxonomies_query_args'])
    add('sitemaps_tax_max_pages', ['category'], filters={'wp_sitemaps_taxonomies_pre_max_num_pages': 7})
    return calls


def rest_attachments_controller_calls(fixture):
    calls = []
    fdir = str(fixture) if fixture is not None else ''
    img_png = f'{fdir}/img.png'
    txt_file = f'{fdir}/hello.txt'
    bad_png = f'{fdir}/text.png'

    def add(fn, args=(), **extra):
        calls.append({'fn': fn, 'args': list(args), **extra})

    # 1. register_routes (client-side media processing off vs on)
    add('rest_att_register_routes', [False])
    add('rest_att_register_routes', [True])

    # 2. get_endpoint_args_for_item_schema & url validate_callback
    add('rest_att_endpoint_args', ['POST'])
    add('rest_att_endpoint_args', ['PUT'])
    add('rest_att_validate_url_arg', ['http://127.0.0.1/image.png'])
    add('rest_att_validate_url_arg', ['ftp://example.com/image.png'])

    # 3. get_media_types, get_collection_params, get_item_schema
    add('rest_att_media_types')
    add('rest_att_collection_params')
    add('rest_att_item_schema')

    # 4. get_filename_from_disposition
    add('rest_att_filename_from_disp', [['attachment; filename="photo.png"']])
    add('rest_att_filename_from_disp', [['attachment; filename=plain.jpg']])
    add('rest_att_filename_from_disp', [['inline']])
    add('rest_att_filename_from_disp', [['attachment; filename=""']])
    add('rest_att_filename_from_disp', [['attachment; filename="first.png"', 'attachment; filename="second.jpg"']])

    # 5. get_special_image_sizes & dimension_exceeds_max
    add('rest_att_special_sizes')
    add('rest_att_dim_exceeds', [150, 150, 1])
    add('rest_att_dim_exceeds', [151, 150, 1])
    add('rest_att_dim_exceeds', [152, 150, 1])
    add('rest_att_dim_exceeds', [500, 0, 1])

    # 6. validate_image_size_names
    add('rest_att_validate_size_names', ['thumbnail', 'image_size'])
    add('rest_att_validate_size_names', ['scaled', 'image_size'])
    add('rest_att_validate_size_names', ['source_original', 'image_size'])
    add('rest_att_validate_size_names', ['bogus_size', 'image_size'])
    add('rest_att_validate_size_names', [['thumbnail', 'medium'], 'image_size'])
    add('rest_att_validate_size_names', [['thumbnail', 'scaled'], 'image_size'])
    add('rest_att_validate_size_names', [123, 'image_size'])

    # 7. validate_image_dimensions
    add('rest_att_validate_dims', [0, 100, 'thumbnail', 2001])
    add('rest_att_validate_dims', [1000, 800, 'original', 2001])
    add('rest_att_validate_dims', [800, 1000, 'original', 2001])
    add('rest_att_validate_dims', [500, 500, 'original', 2001])
    add('rest_att_validate_dims', [500, 500, 'scaled', 2001])
    add('rest_att_validate_dims', [500, 500, 'full', 2001])
    add('rest_att_validate_dims', [500, 500, 'animated_video_poster', 2001])
    add('rest_att_validate_dims', [150, 150, 'thumbnail', 2001])
    add('rest_att_validate_dims', [200, 150, 'thumbnail', 2001])
    add('rest_att_validate_dims', [150, 200, 'thumbnail', 2001])
    add('rest_att_validate_dims', [100, 100, 'no_such_size', 2001])

    # 8. filter_wp_unique_filename
    add('rest_att_filter_unique_fn', ['photo-150x150-1.jpg', fdir, 1, 'photo.jpg'])
    add('rest_att_filter_unique_fn', ['photo-scaled-2.jpg', fdir, 2, 'photo.jpg'])
    add('rest_att_filter_unique_fn', ['other-150x150-1.jpg', fdir, 1, 'photo.jpg'])
    add('rest_att_filter_unique_fn', ['photo-150x150-1.jpg', fdir, '', 'photo.jpg'])
    add('rest_att_filter_unique_fn', ['photo-150x150-1.jpg', fdir, 1, None])

    # 9. get_attachment_upload_subdir
    add('rest_att_upload_subdir', ['/var/www/uploads', '/var/www/uploads/2025/01/a.jpg'])
    add('rest_att_upload_subdir', ['/var/www/uploads', '/var/www/uploads/a.jpg'])
    add('rest_att_upload_subdir', ['/var/www/uploads', '/var/www/uploads-other/a.jpg'])
    add('rest_att_upload_subdir', ['/var/www/uploads', '/var/www/uploads/2025/../secret/a.jpg'])
    add('rest_att_upload_subdir', ['', '/var/www/uploads/a.jpg'])

    # 10. get_sideloaded_file_names & validate_sub_size_provenance
    add('rest_att_sideloaded_names', [2001, True])
    add('rest_att_sideloaded_names', [2001, False])
    add('rest_att_validate_provenance', [2001, [{'image_size': 'thumbnail', 'file': 'a-150x150.jpg'}]])
    add('rest_att_validate_provenance', [2001, [{'image_size': 'thumbnail', 'file': 'evil.jpg'}]])

    # 11. check_upload_size & remove_client_side_media_processing_filters
    add('rest_att_check_upload_size', [{'tmp_name': img_png}])
    add('rest_att_remove_csmp_filters')

    # 12. create_item_permissions_check (incl. wp_prevent_unsupported_mime_type_uploads hook)
    add('rest_att_create_perm', [0, {}, {}, False])
    add('rest_att_create_perm', [1, {'id': 2001}, {}, False])
    add('rest_att_create_perm', [1, {}, {}, False])
    add('rest_att_create_perm', [1, {}, {'file': {'type': 'image/x-unsupported-test'}}, False])
    add('rest_att_create_perm', [1, {}, {'file': {'type': 'image/x-unsupported-test'}}, False], filters={'wp_prevent_unsupported_mime_type_uploads': False})
    add('rest_att_create_perm', [1, {'generate_sub_sizes': False}, {'file': {'type': 'image/x-unsupported-test'}}, True])
    add('rest_att_create_perm', [1, {}, {'file': {'type': 'image/heic'}}, False])
    add('rest_att_create_perm', [1, {}, {'file': {'type': 'image/svg+xml'}}, False])

    # 13. sideload_item_permissions_check
    add('rest_att_sideload_perm', [0, {'id': 2001}])
    add('rest_att_sideload_perm', [1, {'id': 2001}])
    add('rest_att_sideload_perm', [1, {'id': 99999}])

    # 14. prepare_item_for_database
    add('rest_att_prepare_db', [{'title': 'My Title', 'caption': 'Cap', 'description': 'Desc', 'post': 1001}])
    add('rest_att_prepare_db', [{'caption': {'raw': 'Raw Cap'}, 'description': {'raw': 'Raw Desc'}}])

    # 15. handle_featured_media
    add('rest_att_handle_featured_media', [2002, 2001, False])
    add('rest_att_handle_featured_media', [2002, 2001, True])
    add('rest_att_handle_featured_media', [0, 2001, True])

    # 16. upload_from_data & upload_from_file
    add('rest_att_upload_from_data', ['', {}, fdir])
    add('rest_att_upload_from_data', [img_png, {}, fdir])
    add('rest_att_upload_from_data', [img_png, {'content_type': ['image/png']}, fdir])
    add('rest_att_upload_from_data', [img_png, {'content_type': ['image/png'], 'content_disposition': ['inline']}, fdir])
    add('rest_att_upload_from_data', [img_png, {'content_type': ['image/png'], 'content_disposition': ['attachment; filename="updata.png"'], 'content_md5': ['deadbeef']}, fdir])
    add('rest_att_upload_from_data', [img_png, {'content_type': ['image/png'], 'content_disposition': ['attachment; filename="updata.png"']}, fdir])
    add('rest_att_upload_from_file', ['', '', {}, fdir])
    add('rest_att_upload_from_file', [img_png, 'upfile.png', {'content_md5': ['deadbeef']}, fdir])
    add('rest_att_upload_from_file', [img_png, 'upfile.png', {}, fdir])

    # 17. insert_attachment (fires rest_insert_attachment)
    add('rest_att_insert_attachment', [{'title': 'Inserted Img', 'post': 1001}, img_png, {'content_type': 'image/png', 'content_disposition': 'attachment; filename="ins.png"'}, fdir])

    # 18. create_item_from_url
    add('rest_att_create_from_url', [0, 'http://example.com/a.png'])
    add('rest_att_create_from_url', [1, 'http://example.com/'])
    add('rest_att_create_from_url', [1, 'http://example.com/evil.php'])
    add('rest_att_create_from_url', [1, 'http://example.com/a.png'], filters={'pre_http_request': {'__class': 'WP_Error', 'errors': {'http_blocked': ['blocked']}, 'error_data': []}})

    # 19. create_item (fires rest_after_insert_attachment, wp_generate_attachment_metadata)
    add('rest_att_create_item', [{'post': 2001}, img_png, {}, fdir])
    add('rest_att_create_item', [{'title': 'Created Img', 'alt_text': 'Alt Text', 'generate_sub_sizes': False}, img_png, {'content_type': 'image/png', 'content_disposition': 'attachment; filename="created.png"'}, fdir])

    # 20. update_item (fires rest_after_insert_attachment)
    add('rest_att_update_item', [{'id': 2002, 'post': 2001}])
    add('rest_att_update_item', [{'id': 2002, 'title': 'Updated B', 'caption': 'New Cap', 'description': 'New Desc', 'alt_text': 'New Alt', 'post': 1001}])

    # 21. prepare_item_for_response hooks:
    #     the_content, get_the_excerpt, the_excerpt, fallback_intermediate_image_sizes,
    #     image_editor_output_format, image_save_progressive, rest_prepare_attachment
    add('rest_att_prepare_response', [2001, {'context': 'edit'}], filters={'the_content': 'FILT_DESC', 'get_the_excerpt': 'FILT_CAP', 'the_excerpt': 'FILT_EXCERPT', 'image_editor_output_format': {'image/jpeg': 'image/webp'}, 'image_save_progressive': True})
    add('rest_att_prepare_response', [2003, {'context': 'edit'}], filters={'the_content': 'PDF_DESC', 'the_excerpt': 'PDF_CAP', 'fallback_intermediate_image_sizes': ['thumbnail']})
    add('rest_att_prepare_response', [2001, {'context': 'view'}, True], filters={'the_content': 'IMG_DESC', 'the_excerpt': 'IMG_CAP'})

    # 22. wp_edited_image_metadata hook
    add('rest_att_edited_meta_hook', [{'width': 100, 'height': 80}, 2002, 2001], filter_patch_array={'wp_edited_image_metadata': {'edited_by_hook': True}})

    # 23. sideload_item (valid, non-image error, bad image error)
    add('rest_att_sideload_item', [{'id': 99999, 'image_size': 'thumbnail'}, img_png, {}, fdir])
    add('rest_att_sideload_item', [{'id': 2002, 'image_size': 'thumbnail'}, bad_png, {'content_type': 'image/png', 'content_disposition': 'attachment; filename="b-3x2.png"'}, fdir])
    add('rest_att_sideload_item', [{'id': 2002, 'image_size': 'thumbnail'}, img_png, {'content_type': 'image/png', 'content_disposition': 'attachment; filename="b-3x2.png"'}, fdir])

    # 24. finalize_item (invalid provenance, grouped special size error, valid finalize + wp_generate_attachment_metadata)
    add('rest_att_finalize_item', [{'id': 2002, 'sub_sizes': [{'image_size': 'thumbnail', 'file': 'not-sideloaded.png'}]}])
    add('rest_att_finalize_item', [{'id': 2002, 'sub_sizes': [{'image_size': ['thumbnail', 'scaled'], 'file': 'b-3x2.png'}]}])
    add('rest_att_finalize_item', [{'id': 2002, 'sub_sizes': [{'image_size': 'thumbnail', 'file': 'b-3x2.png', 'width': 3, 'height': 2, 'mime_type': 'image/png', 'filesize': 70}]}], filter_patch_array={'wp_generate_attachment_metadata': {'finalized_hook': True}})

    return calls


def ability_categories_upgrader_calls(fixture):
    calls = []
    fdir = str(fixture) if fixture is not None else ''

    def add(fn, args=(), **extra):
        calls.append({'fn': fn, 'args': list(args), **extra})

    # 1. WP_Ability_Category (__construct, prepare_properties, getters, __sleep, __wakeup)
    add('ability_category_new', ['data-export', {'label': 'Data Export', 'description': 'Export data', 'meta': {'tier': 'core'}}])
    add('ability_category_new', ['simple', {'label': 'Simple', 'description': 'Simple desc'}])
    add('ability_category_new', ['extra-prop', {'label': 'Extra', 'description': 'Desc', 'bogus': 123}])
    add('ability_category_new', ['', {'label': 'Empty', 'description': 'Desc'}])
    add('ability_category_new', ['no-label', {'description': 'Desc'}])
    add('ability_category_new', ['bad-label', {'label': 42, 'description': 'Desc'}])
    add('ability_category_new', ['no-desc', {'label': 'Label'}])
    add('ability_category_new', ['bad-meta', {'label': 'Label', 'description': 'Desc', 'meta': 'not-array'}])
    add('ability_category_serialize')

    # 2. WP_Ability_Categories_Registry (register, unregister, get_all_registered, is_registered, get_registered, __sleep, __wakeup, wp_register_ability_category_args)
    add('ability_categories_registry_lifecycle')

    # 3. WP_Ability_Categories_Registry::get_instance, wp_abilities_api_categories_init, wp_register_core_ability_categories, wp_*_ability_category*
    add('ability_categories_api_functions')

    # 4. WP_REST_Abilities_V1_Categories_Controller (register_routes, get_collection_params, get_item_schema, permissions, prepare_item_for_response, get_item, get_items)
    add('rest_ability_cat_register_routes')
    add('rest_ability_cat_collection_params')
    add('rest_ability_cat_item_schema')
    add('rest_ability_cat_permissions', [0])
    add('rest_ability_cat_permissions', [1])
    add('rest_ability_cat_prepare_item', ['site', {}])
    add('rest_ability_cat_prepare_item', ['site', {'context': 'embed'}])
    add('rest_ability_cat_prepare_item', ['user', {'context': 'edit', '_fields': 'slug,label'}])
    add('rest_ability_cat_get_item', [{'slug': 'site'}])
    add('rest_ability_cat_get_item', [{'slug': 'user', 'context': 'embed'}])
    add('rest_ability_cat_get_item', [{'slug': 'nonexistent'}])
    add('rest_ability_cat_get_items', ['GET', {}])
    add('rest_ability_cat_get_items', ['GET', {'per_page': 1, 'page': 1}])
    add('rest_ability_cat_get_items', ['GET', {'per_page': 1, 'page': 2}])
    add('rest_ability_cat_get_items', ['HEAD', {'per_page': 1, 'page': 1}])

    # 5. File_Upload_Upgrader (__construct, cleanup)
    add('file_upload_upgrader', ['empty', fdir])
    add('file_upload_upgrader', ['upload_error', fdir])
    add('file_upload_upgrader', ['numeric_missing', fdir])
    add('file_upload_upgrader', ['numeric_existing', fdir])
    add('file_upload_upgrader', ['compat_file_cleanup', fdir])
    add('file_upload_upgrader', ['compat_missing', fdir])

    return calls


def imagick_customize_image_calls(fixture=None):
    calls = []

    def add(fn, args, **kw):
        c = {'fn': fn, 'args': args}
        c.update(kw)
        calls.append(c)

    fdir = str(fixture) if fixture is not None else '/tmp/wprs-imagick-fixture'

    # 1. WP_Image_Editor_Imagick remaining 10 symbols
    add('imagick_extra', ['set_imagick_time_limit', fdir])
    add('imagick_extra', ['thumbnail_and_strip_meta', fdir])
    add('imagick_extra', ['save_hooks', fdir])
    add('imagick_extra', ['pdf_setup_and_load', fdir])

    # 2. WP_Customize_Image_Control (4 deprecated methods)
    add('customize_image_control', [])

    # 3. WP_Customize_Background_Image_Control + Setting (3 methods)
    add('customize_bg_image', [])

    # 4. WP_Customize_Header_Image_Control (6 methods)
    add('customize_header_image_control', ['props_and_template'])
    add('customize_header_image_control', ['prepare_and_enqueue'])
    add('customize_header_image_control', ['render_content', {'width': 1000, 'height': 250}, True])
    add('customize_header_image_control', ['render_content', {'width': 800, 'height': 0}, True])
    add('customize_header_image_control', ['render_content', {'width': 0, 'height': 300}, False])
    add('customize_header_image_control', ['render_content', {'video': True, 'width': 1000, 'height': 250}, True])

    # 5. WP_Customize_Header_Image_Setting (3 methods: sanitize, sanitize_choice, update)
    add('customize_header_image_setting', ['sanitize', 'remove-header'])
    add('customize_header_image_setting', ['sanitize', '  <b>random-default-image</b>  '])
    add('customize_header_image_setting', ['sanitize', 12345])
    add('customize_header_image_setting', ['sanitize', {
        'attachment_id': 0,
        'url': 'https://example.com/header.jpg',
        'thumbnail_url': 'https://example.com/header-thumb.jpg',
        'timestamp': 1700000000,
        'width': 1200,
        'height': 300,
        'alt_text': '  My <b>Header</b>  ',
        'attachment_parent': 0,
        'evil_extra_key': 'should-be-dropped',
    }])
    add('customize_header_image_setting', ['sanitize', {
        'choice': {
            'url': 'https://example.com/legacy.jpg',
            'width': '800',
            'height': '200',
            'unknown': 'dropped',
        }
    }])
    add('customize_header_image_setting', ['sanitize', {'url': 'javascript:alert(1)'}])
    add('customize_header_image_setting', ['sanitize', {'thumbnail_url': ''}])
    add('customize_header_image_setting', ['sanitize', {'attachment_id': ['not-scalar']}])
    add('customize_header_image_setting', ['sanitize', {'attachment_id': 1}])
    add('customize_header_image_setting', ['update', 'remove-header'])
    add('customize_header_image_setting', ['update', 'random-default-image'])
    add('customize_header_image_setting', ['update', {
        'url': 'https://example.com/h.jpg',
        'thumbnail_url': 'https://example.com/h-t.jpg',
        'width': 1000,
        'height': 250,
    }])
    add('customize_header_image_setting', ['update', {
        'attachment_id': 99,
        'url': 'https://example.com/h2.jpg',
        'thumbnail_url': 'https://example.com/h2-t.jpg',
        'width': 1000,
        'height': 250,
    }])

    return calls


def oembed_classes_calls():
    calls = []

    def add(fn, args):
        calls.append({'fn': fn, 'args': args})

    # WP_oEmbed: _add_provider_early, _remove_provider_early, sanitize_provider, oembed_providers
    add('oembed_early_and_sanitize', [])
    # WP_oEmbed: __call, _fetch_with_format, oembed_fetch_url, oembed_remote_get_args, oembed_linktypes, pre_oembed_result, oembed_result
    add('oembed_call_and_fetch', [])
    # WP_oEmbed_Controller: register_routes, oembed_default_width
    add('oembed_controller', ['register_routes', None])
    add('oembed_controller', ['register_routes', 720])
    # WP_oEmbed_Controller: get_item, oembed_request_post_id
    add('oembed_controller', ['get_item', 'https://unknown.example.com/nope', None])
    add('oembed_controller', ['get_item', 'https://unknown.example.com/override', 1001])
    # WP_oEmbed_Controller: get_proxy_item, oembed_result, rest_oembed_ttl
    add('oembed_controller', ['get_proxy_item', 'https://www.youtube.com/watch?v=dQw4w9WgXcQ'])
    # WP_Embed: __construct, maybe_run_ajax_cache, run_shortcode, shortcode, autoembed, autoembed_callback, cache_oembed, delete_oembed_caches, find_oembed_post_id + 4 hooks
    add('wp_embed_class', ['construct'])
    add('wp_embed_class', ['maybe_run_ajax_cache', None, False])
    add('wp_embed_class', ['maybe_run_ajax_cache', 1001, False])
    add('wp_embed_class', ['maybe_run_ajax_cache', 1001, True])
    add('wp_embed_class', ['run_shortcode_and_autoembed'])
    add('wp_embed_class', ['cache_and_delete', 1001])
    add('wp_embed_class', ['find_oembed_post_id'])

    return calls


def embed_functions_calls():
    calls = []

    def add(fn, args):
        calls.append({'fn': fn, 'args': args})

    # _wp_oembed_get_object, wp_oembed_register_route
    add('embed_object_and_route', [])
    # wp_maybe_load_embeds, load_default_embeds, wp_audio_embed_handler, wp_video_embed_handler,
    # wp_embed_handler_youtube + hook wp_embed_handler_youtube
    add('embed_maybe_load_and_youtube', [])
    # get_post_embed_url + post_embed_url, get_oembed_endpoint_url + oembed_endpoint_url,
    # wp_oembed_add_discovery_links + oembed_discovery_links
    add('embed_urls_and_discovery', [])
    # get_post_embed_html + embed_html, get_oembed_response_data + oembed_min_max_width + oembed_response_data,
    # get_oembed_response_data_rich, get_oembed_response_data_for_url + oembed_request_post_id,
    # wp_filter_pre_oembed_result
    add('embed_html_and_response_data', [])
    # _oembed_create_xml, _oembed_rest_pre_serve_request
    add('embed_xml_and_serve', [])
    # wp_filter_oembed_iframe_title_attribute + oembed_iframe_title_attribute
    add('embed_iframe_title_filter', [])
    # wp_embed_excerpt_attachment, wp_enqueue_embed_styles, print_embed_scripts, print_embed_sharing_dialog
    add('embed_template_remaining', [])

    return calls


class LocalFtpServer:
    """Deterministic in-memory loopback FTP server for WP_Filesystem_{FTPext,ftpsockets} parity."""

    CONNECT_TIMEOUT = 30
    TRANSFER_TIMEOUT = 4 * 60

    def __init__(self):
        import socket
        import threading

        self._lock = threading.Lock()
        self._stop = False
        self.reset()
        self._sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        self._sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self._sock.bind(('127.0.0.1', 0))
        self.port = self._sock.getsockname()[1]
        self._sock.listen(16)
        self._sock.settimeout(0.2)
        self._thread = threading.Thread(target=self._serve, daemon=True)
        self._thread.start()

    def reset(self):
        with self._lock:
            self.dirs = {'/': 0o755}
            self.files = {}

    def stop(self):
        self._stop = True
        try:
            self._sock.close()
        except OSError:
            pass
        self._thread.join(timeout=2.0)

    def _serve(self):
        import threading

        while not self._stop:
            try:
                conn, _ = self._sock.accept()
            except OSError:
                continue
            t = threading.Thread(target=self._handle_client, args=(conn,), daemon=True)
            t.start()

    @staticmethod
    def _norm(cwd, arg):
        import posixpath

        if not arg:
            return cwd
        if arg.startswith('/'):
            p = posixpath.normpath(arg)
        else:
            p = posixpath.normpath(posixpath.join(cwd, arg))
        return p if p.startswith('/') else '/' + p

    @staticmethod
    def _mode_str(is_dir, mode):
        lead = 'd' if is_dir else '-'
        bits = ''
        for shift in (6, 3, 0):
            v = (mode >> shift) & 7
            bits += ('r' if v & 4 else '-') + ('w' if v & 2 else '-') + ('x' if v & 1 else '-')
        return lead + bits

    def _handle_client(self, conn):
        import posixpath
        import socket

        conn.settimeout(self.CONNECT_TIMEOUT)
        cwd = '/'
        user = ''
        authed = False
        rnfr = None
        pasv_sock = None

        def send(line):
            conn.sendall((line + '\r\n').encode('utf-8'))

        def close_pasv():
            nonlocal pasv_sock
            if pasv_sock is not None:
                try:
                    pasv_sock.close()
                except OSError:
                    pass
                pasv_sock = None

        try:
            send('220 Local WPRS FTP Server')
            buf = b''
            while not self._stop:
                while b'\n' not in buf:
                    chunk = conn.recv(4096)
                    if not chunk:
                        return
                    buf += chunk
                raw_line, buf = buf.split(b'\n', 1)
                line = raw_line.decode('utf-8', errors='replace').rstrip('\r')
                if not line:
                    continue
                parts = line.split(' ', 1)
                cmd = parts[0].upper()
                arg = parts[1] if len(parts) > 1 else ''

                if cmd == 'USER':
                    user = arg.strip()
                    send('331 Password required')
                elif cmd == 'PASS':
                    if user == 'wpuser' and arg == 'wppass':
                        authed = True
                        conn.settimeout(self.TRANSFER_TIMEOUT)
                        send('230 Logged in')
                    else:
                        authed = False
                        send('530 Login incorrect')
                elif cmd == 'QUIT':
                    send('221 Goodbye')
                    return
                elif not authed:
                    send('530 Not logged in')
                elif cmd == 'SYST':
                    send('215 UNIX Type: L8')
                elif cmd == 'FEAT':
                    send('211-Features:\r\n MDTM\r\n SIZE\r\n211 End')
                elif cmd == 'TYPE':
                    send('200 Type set')
                elif cmd == 'PWD':
                    send(f'257 "{cwd}" is current directory')
                elif cmd == 'CWD':
                    target = self._norm(cwd, arg.strip())
                    with self._lock:
                        ok = target in self.dirs
                    if ok:
                        cwd = target
                        send('250 OK')
                    else:
                        send('550 No such directory')
                elif cmd == 'CDUP':
                    cwd = posixpath.dirname(cwd) or '/'
                    send('250 OK')
                elif cmd == 'PASV':
                    close_pasv()
                    pasv_sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
                    pasv_sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                    pasv_sock.bind(('127.0.0.1', 0))
                    pasv_sock.listen(1)
                    pasv_sock.settimeout(self.TRANSFER_TIMEOUT)
                    p = pasv_sock.getsockname()[1]
                    send(f'227 Entering Passive Mode (127,0,0,1,{p >> 8},{p & 255}).')
                elif cmd == 'MKD':
                    target = self._norm(cwd, arg.strip())
                    parent = posixpath.dirname(target)
                    with self._lock:
                        if parent in self.dirs and target not in self.dirs and target not in self.files:
                            self.dirs[target] = 0o755
                            ok = True
                        else:
                            ok = False
                    if ok:
                        send(f'257 "{target}" created')
                    else:
                        send('550 Cannot create directory')
                elif cmd == 'RMD':
                    target = self._norm(cwd, arg.strip())
                    prefix = '/' if target == '/' else target + '/'
                    with self._lock:
                        has_child = any(k.startswith(prefix) and k != target for k in self.dirs) or any(
                            k.startswith(prefix) for k in self.files
                        )
                        if target != '/' and target in self.dirs and not has_child:
                            del self.dirs[target]
                            ok = True
                        else:
                            ok = False
                    send('250 Removed' if ok else '550 Cannot remove directory')
                elif cmd == 'DELE':
                    target = self._norm(cwd, arg.strip())
                    with self._lock:
                        ok = self.files.pop(target, None) is not None
                    send('250 Deleted' if ok else '550 Not found')
                elif cmd == 'RNFR':
                    target = self._norm(cwd, arg.strip())
                    with self._lock:
                        exists = target in self.files or target in self.dirs
                    if exists:
                        rnfr = target
                        send('350 Ready for RNTO')
                    else:
                        rnfr = None
                        send('550 Not found')
                elif cmd == 'RNTO':
                    target = self._norm(cwd, arg.strip())
                    parent = posixpath.dirname(target)
                    with self._lock:
                        ok = False
                        if rnfr is not None and parent in self.dirs:
                            if rnfr in self.files:
                                self.files[target] = self.files.pop(rnfr)
                                ok = True
                            elif rnfr in self.dirs and rnfr != '/':
                                old_pref = rnfr + '/'
                                new_pref = target + '/'
                                moved_dirs = {
                                    (target if k == rnfr else new_pref + k[len(old_pref):]): v
                                    for k, v in list(self.dirs.items())
                                    if k == rnfr or k.startswith(old_pref)
                                }
                                for k in list(self.dirs.keys()):
                                    if k == rnfr or k.startswith(old_pref):
                                        del self.dirs[k]
                                self.dirs.update(moved_dirs)
                                moved_files = {
                                    (new_pref + k[len(old_pref):]): v
                                    for k, v in list(self.files.items())
                                    if k.startswith(old_pref)
                                }
                                for k in list(self.files.keys()):
                                    if k.startswith(old_pref):
                                        del self.files[k]
                                self.files.update(moved_files)
                                ok = True
                    rnfr = None
                    send('250 Renamed' if ok else '550 Cannot rename')
                elif cmd == 'SIZE':
                    target = self._norm(cwd, arg.strip())
                    with self._lock:
                        entry = self.files.get(target)
                    if entry is not None:
                        send(f'213 {len(entry["data"])}')
                    else:
                        send('550 Not found')
                elif cmd == 'MDTM':
                    target = self._norm(cwd, arg.strip())
                    with self._lock:
                        entry = self.files.get(target)
                    if entry is not None:
                        send('213 20231114221320')
                    else:
                        send('550 Not found')
                elif cmd == 'SITE':
                    sp = arg.strip().split(' ', 2)
                    if len(sp) == 3 and sp[0].upper() == 'CHMOD':
                        try:
                            mode = int(sp[1], 8)
                        except ValueError:
                            send('500 Invalid mode')
                            continue
                        target = self._norm(cwd, sp[2].strip())
                        with self._lock:
                            if target in self.files:
                                self.files[target]['mode'] = mode
                                ok = True
                            elif target in self.dirs:
                                self.dirs[target] = mode
                                ok = True
                            else:
                                ok = False
                        send('200 OK' if ok else '550 Not found')
                    else:
                        send('500 Unknown SITE')
                elif cmd == 'RETR':
                    target = self._norm(cwd, arg.strip())
                    with self._lock:
                        entry = self.files.get(target)
                        data = entry['data'] if entry is not None else None
                    if data is None or pasv_sock is None:
                        close_pasv()
                        send('550 Not found')
                    else:
                        send('150 Opening data connection')
                        data_conn, _ = pasv_sock.accept()
                        try:
                            data_conn.sendall(data)
                        finally:
                            data_conn.close()
                            close_pasv()
                        send('226 Transfer complete')
                elif cmd == 'STOR':
                    target = self._norm(cwd, arg.strip())
                    parent = posixpath.dirname(target)
                    with self._lock:
                        ok = parent in self.dirs
                    if not ok or pasv_sock is None:
                        close_pasv()
                        send('550 Cannot store')
                    else:
                        send('150 Opening data connection')
                        data_conn, _ = pasv_sock.accept()
                        chunks = []
                        try:
                            while True:
                                c = data_conn.recv(8192)
                                if not c:
                                    break
                                chunks.append(c)
                        finally:
                            data_conn.close()
                            close_pasv()
                        with self._lock:
                            self.files[target] = {'data': b''.join(chunks), 'mode': 0o644, 'mtime': 1700000000}
                        send('226 Transfer complete')
                elif cmd in ('NLST', 'LIST'):
                    toks = [t for t in arg.strip().split(' ') if t]
                    path_toks = [t for t in toks if not t.startswith('-')]
                    raw_target = ' '.join(path_toks)
                    target = self._norm(cwd, raw_target)
                    with self._lock:
                        in_files = target in self.files
                        in_dirs = target in self.dirs
                        lines = []
                        if cmd == 'NLST':
                            if in_files:
                                lines = [raw_target or posixpath.basename(target)]
                            elif in_dirs:
                                prefix = '/' if target == '/' else target + '/'
                                children = []
                                for k in sorted(self.dirs.keys()):
                                    if k != target and k.startswith(prefix):
                                        rest = k[len(prefix):]
                                        if '/' not in rest:
                                            children.append(rest)
                                for k in sorted(self.files.keys()):
                                    if k.startswith(prefix):
                                        rest = k[len(prefix):]
                                        if '/' not in rest:
                                            children.append(rest)
                                lines = sorted(children)
                        else:
                            if in_files:
                                ent = self.files[target]
                                mstr = self._mode_str(False, ent['mode'])
                                lines = [f'{mstr} 1 wpuser wpgroup {len(ent["data"])} Nov 14 2023 {posixpath.basename(target)}']
                            elif in_dirs:
                                dmode = self._mode_str(True, self.dirs[target])
                                lines.append(f'{dmode} 1 wpuser wpgroup 0 Nov 14 2023 .')
                                lines.append(f'{dmode} 1 wpuser wpgroup 0 Nov 14 2023 ..')
                                prefix = '/' if target == '/' else target + '/'
                                items = []
                                for k, m in self.dirs.items():
                                    if k != target and k.startswith(prefix):
                                        rest = k[len(prefix):]
                                        if '/' not in rest:
                                            items.append((rest, True, m, 0))
                                for k, ent in self.files.items():
                                    if k.startswith(prefix):
                                        rest = k[len(prefix):]
                                        if '/' not in rest:
                                            items.append((rest, False, ent['mode'], len(ent['data'])))
                                for name, is_d, m, sz in sorted(items):
                                    mstr = self._mode_str(is_d, m)
                                    lines.append(f'{mstr} 1 wpuser wpgroup {sz} Nov 14 2023 {name}')
                    if (not in_files and not in_dirs) or pasv_sock is None:
                        close_pasv()
                        send('550 Not found')
                    else:
                        send('150 Opening ASCII data connection')
                        data_conn, _ = pasv_sock.accept()
                        try:
                            payload = ('\r\n'.join(lines) + ('\r\n' if lines else '')).encode('utf-8')
                            if payload:
                                data_conn.sendall(payload)
                        finally:
                            data_conn.close()
                            close_pasv()
                        send('226 Transfer complete')
                else:
                    send(f'502 Command {cmd} not implemented')
        except OSError:
            pass
        finally:
            close_pasv()
            try:
                conn.close()
            except OSError:
                pass


def fs_remote_calls(port, closed_port):
    calls = []
    # 1. WP_Filesystem_FTPext: constructor validation, connect errors, retry, full CRUD & parselisting
    calls.append({'fn': 'fs_ftpext', 'args': [None, [['state'], ['connect'], ['state']]]})
    calls.append({'fn': 'fs_ftpext', 'args': [
        {'hostname': '127.0.0.1', 'port': closed_port, 'username': 'wpuser', 'password': 'wppass', 'connection_type': 'ftps'},
        [['state'], ['connect'], ['state']],
    ]})
    calls.append({'fn': 'fs_ftpext', 'args': [
        {'hostname': '127.0.0.1', 'port': port, 'username': 'wpuser', 'password': 'wrong'},
        [['connect'], ['state']],
    ]})
    calls.append({'fn': 'fs_ftpext', 'args': [
        {'hostname': '127.0.0.1', 'port': port, 'username': 'wpuser', 'password': 'wppass'},
        [
            ['connect'], ['cwd'],
            ['mkdir', '/a'], ['mkdir', '/a/sub'], ['mkdir', ''], ['mkdir', '/m', 0o700],
            ['exists', '/a'], ['exists', '/a/sub'], ['exists', ''], ['exists', '/nope'],
            ['is_dir', '/a'], ['is_dir', '/a/sub'], ['is_dir', '/nope'],
            ['put_contents', '/a/hello.txt', "line1\nline2\nline3"],
            ['put_contents', '/a/.hidden', 'secret', 0o600],
            ['put_contents', '/a/sub/deep.txt', 'deep'],
            ['get_contents', '/a/hello.txt'], ['get_contents', '/a/nope.txt'],
            ['get_contents_array', '/a/hello.txt'], ['get_contents_array', '/a/nope.txt'],
            ['exists', '/a/hello.txt'], ['is_file', '/a/hello.txt'], ['is_file', '/a'],
            ['is_readable', '/a/hello.txt'], ['is_writable', '/a/hello.txt'],
            ['atime', '/a/hello.txt'], ['mtime', '/a/hello.txt'], ['mtime', '/a/nope.txt'],
            ['size', '/a/hello.txt'], ['size', '/a/nope.txt'], ['touch', '/a/hello.txt', 1700000000, 1700000000],
            ['chmod', '/a/hello.txt', 0o640], ['chmod', '/a/sub', 0o750, True], ['chmod', '/nope'],
            ['chdir', '/a'], ['cwd'],
            ['owner', 'hello.txt'], ['group', 'hello.txt'], ['getchmod', 'hello.txt'],
            ['owner', '/a/hello.txt'], ['getchmod', '/a/hello.txt'],
            ['chdir', '/'], ['cwd'],
            ['dirlist', '/a'], ['dirlist', '/a', False], ['dirlist', '/a', True, True],
            ['dirlist', '/a/hello.txt'], ['dirlist', '/nope'],
            ['copy', '/a/hello.txt', '/a/copy.txt'], ['copy', '/a/hello.txt', '/a/copy.txt'],
            ['copy', '/a/hello.txt', '/a/copy.txt', True, 0o600], ['copy', '/a/nope', '/a/x'],
            ['move', '/a/copy.txt', '/a/moved.txt'], ['exists', '/a/copy.txt'], ['get_contents', '/a/moved.txt'],
            ['delete', ''], ['delete', '/a/moved.txt', False, 'f'], ['exists', '/a/moved.txt'],
            ['delete', '/a'], ['rmdir', '/a', True], ['exists', '/a'],
            ['parselisting', '-rw-r--r-- 1 alice staff 1234 Jan 15 2024 hello.txt'],
            ['parselisting', 'drwxr-xr-x 2 bob dev 4096 2025-03-20 14:05 subdir'],
            ['parselisting', 'lrwxrwxrwx 1 root wheel 11 Nov 14 2023 link -> target.txt'],
            ['parselisting', 'total 4'],
            ['destruct'],
        ],
    ]})

    # 2. WP_Filesystem_ftpsockets: constructor validation, connect errors, full CRUD
    calls.append({'fn': 'fs_ftpsockets', 'args': [None, [['state'], ['connect'], ['state']]]})
    calls.append({'fn': 'fs_ftpsockets', 'args': [
        {'hostname': '127.0.0.1', 'port': str(closed_port), 'username': 'wpuser', 'password': 'wppass'},
        [['state'], ['connect'], ['state']],
    ]})
    calls.append({'fn': 'fs_ftpsockets', 'args': [
        {'hostname': '127.0.0.1', 'port': port, 'username': 'wpuser', 'password': 'wrong'},
        [['connect'], ['state']],
    ]})
    calls.append({'fn': 'fs_ftpsockets', 'args': [
        {'hostname': '127.0.0.1', 'port': port, 'username': 'wpuser', 'password': 'wppass'},
        [
            ['connect'], ['cwd'],
            ['mkdir', '/s'], ['mkdir', '/s/sub'], ['mkdir', ''], ['mkdir', '/sm', 0o700],
            ['exists', '/s'], ['exists', '/s/sub'], ['exists', ''], ['exists', '/nope'],
            ['is_dir', '/s'], ['is_dir', '/s/sub'], ['is_dir', '/nope'],
            ['put_contents', '/s/hello.txt', "line1\nline2\nline3"],
            ['put_contents', '/s/.hidden', 'secret', 0o600],
            ['put_contents', '/s/sub/deep.txt', 'deep'],
            ['get_contents', '/s/hello.txt'], ['get_contents', '/s/nope.txt'],
            ['get_contents_array', '/s/hello.txt'], ['get_contents_array', '/s/nope.txt'],
            ['exists', '/s/hello.txt'], ['is_file', '/s/hello.txt'], ['is_file', '/s'],
            ['is_readable', '/s/hello.txt'], ['is_writable', '/s/hello.txt'],
            ['atime', '/s/hello.txt'], ['mtime', '/s/hello.txt'], ['mtime', '/s/nope.txt'],
            ['size', '/s/hello.txt'], ['size', '/s/nope.txt'], ['touch', '/s/hello.txt', 1700000000, 1700000000],
            ['chmod', '/s/hello.txt', 0o640], ['chmod', '/s/sub', 0o750, True], ['chmod', '/nope'],
            ['chdir', '/s'], ['cwd'],
            ['owner', 'hello.txt'], ['group', 'hello.txt'], ['getchmod', 'hello.txt'],
            ['owner', '/s/hello.txt'], ['getchmod', '/s/hello.txt'],
            ['chdir', '/'], ['cwd'],
            ['dirlist', '/s'], ['dirlist', '/s', False], ['dirlist', '/s', True, True],
            ['dirlist', '/s/hello.txt'], ['dirlist', '/nope'],
            ['copy', '/s/hello.txt', '/s/copy.txt'], ['copy', '/s/hello.txt', '/s/copy.txt'],
            ['copy', '/s/hello.txt', '/s/copy.txt', True, 0o600], ['copy', '/s/nope', '/s/x'],
            ['move', '/s/copy.txt', '/s/moved.txt'], ['exists', '/s/copy.txt'], ['get_contents', '/s/moved.txt'],
            ['delete', ''], ['delete', '/s/moved.txt', False, 'f'], ['exists', '/s/moved.txt'],
            ['delete', '/s'], ['rmdir', '/s', True], ['exists', '/s'],
            ['destruct'],
        ],
    ]})

    # 3. WP_Filesystem_SSH2: constructor (no_ssh2_ext) + all 30 methods
    calls.append({'fn': 'fs_ssh2', 'args': [
        {'hostname': '127.0.0.1', 'username': 'wp', 'password': 'secret'},
        [
            ['state'], ['connect'], ['state'],
            ['sftp_path', '/'], ['sftp_path', '/var/www/html'], ['sftp_path', 'rel/file.txt'],
            ['set_sftp_link', '99'], ['sftp_path', '/'], ['sftp_path', '/a/b'], ['set_sftp_link', None],
            ['run_command', 'ls'], ['run_command', 'ls', True],
            ['get_contents', '/x'], ['get_contents_array', '/x'], ['put_contents', '/x', 'hi'],
            ['cwd'], ['chdir', '/tmp'], ['chgrp', '/x', 'staff'], ['chmod', '/x', 0o644], ['chown', '/x', 'wp'],
            ['owner', '/x'], ['getchmod', '/x'], ['group', '/x'],
            ['copy', '/x', '/y'], ['move', '/x', '/y'], ['delete', '/x'], ['rmdir', '/x'],
            ['exists', '/x'], ['is_file', '/x'], ['is_dir', '/x'],
            ['is_readable', '/x'], ['is_writable', '/x'],
            ['atime', '/x'], ['mtime', '/x'], ['size', '/x'], ['touch', '/x'],
            ['mkdir', '/x'], ['dirlist', '/x'],
        ],
    ]})
    return calls


def run_fs_remote_suite(native, root, local, binary, config, selected):
    suite = 'taxonomy-api:fs-remote'
    if selected is not None and selected != suite:
        return []
    import socket

    # Keep the refused-connection port bound without listening so another
    # instance cannot reuse it between the PHP and Rust runs.
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as closed:
        closed.bind(('127.0.0.1', 0))
        server = LocalFtpServer()
        inputs = local / f'taxonomy-api-fs-remote-{os.getpid()}.json'
        try:
            calls = fs_remote_calls(server.port, closed.getsockname()[1])
            inputs.write_text(json.dumps({'setup': dataset(), 'calls': calls}))
            server.reset()
            expected = json.loads(native.wp('eval-file', str(root / 'harness/php/taxonomy-api-check.php'), str(inputs)))
            server.reset()
            result = subprocess.run([str(binary), 'taxonomy-api-check', '--config', str(config), str(inputs)],
                                    text=True, capture_output=True, timeout=600)
        finally:
            server.stop()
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


def misc_rewrite_calls():
    return [
        {'id': 'got-rewrite-filters', 'fn': 'misc_rewrite_ops', 'args': ['got_rewrite_filters']},
        {'id': 'insert-with-markers-hook', 'fn': 'misc_rewrite_ops', 'args': ['insert_with_markers_hook']},
        {'id': 'save-mod-rewrite-rules', 'fn': 'misc_rewrite_ops', 'args': ['save_mod_rewrite_rules']},
        {'id': 'iis7-and-save-dom', 'fn': 'misc_rewrite_ops', 'args': ['iis7_and_save_dom']},
    ]


def edit_tags_hooks_calls():
    msg_pairs = [
        ['category', 0],
        ['category', 1],
        ['category', 3],
        ['category', 6],
        ['post_tag', 2],
        ['post_tag', 5],
        ['link_category', 1],
        ['link_category', 4],
        ['custom_tax', 1],
    ]
    return [
        {'id': 'edit-tag-messages-default', 'fn': 'edit_tag_messages_test', 'args': [msg_pairs, False]},
        {'id': 'edit-tag-messages-filtered', 'fn': 'edit_tag_messages_test', 'args': [msg_pairs, True]},
        {'id': 'edit-tag-form-category', 'fn': 'edit_tag_form_hooks_test', 'args': ['category', 10]},
        {'id': 'edit-tag-form-post-tag', 'fn': 'edit_tag_form_hooks_test', 'args': ['post_tag', 20]},
        {'id': 'edit-tag-form-link-category', 'fn': 'edit_tag_form_hooks_test', 'args': ['link_category', 40]},
        {'id': 'edit-tags-category', 'fn': 'edit_tags_hooks_test', 'args': ['category']},
        {'id': 'edit-tags-post-tag', 'fn': 'edit_tags_hooks_test', 'args': ['post_tag']},
        {'id': 'edit-tags-link-category', 'fn': 'edit_tags_hooks_test', 'args': ['link_category']},
    ]


def custom_background_calls():
    return [
        {'fn': 'custom_background_lifecycle'},
        {'fn': 'custom_background_take_action'},
        {'fn': 'custom_background_admin_page'},
        {'fn': 'custom_background_upload_and_ajax'},
    ]


def term_data_embed_hooks_calls():
    return [
        {'fn': 'block_bindings_term_data'},
        {'fn': 'embed_theme_compat_hooks'},
        {'fn': 'media_upload_misc_hooks'},
    ]


def site_icon_tag_cloud_calls():
    return [
        {'fn': 'site_icon_ops'},
        {'fn': 'widget_tag_cloud_ops'},
    ]


def template_post_media_calls():
    return [
        {'fn': 'template_media_checklist_ops'},
        {'fn': 'post_taxonomy_media_ops'},
    ]


def meta_boxes_tax_media_calls():
    return [
        {'fn': 'meta_boxes_tax_media_ops'},
    ]


def ajax_tax_media_hooks_calls():
    return [
        {'fn': 'ajax_tax_media_hooks_ops'},
    ]


def link_post_template_hooks_calls():
    return [
        {'fn': 'link_post_template_hooks_ops'},
    ]


def icons_and_pattern_cats_calls(fixture=None):
    fdir = str(fixture) if fixture is not None else '/tmp/wprs-icons-fixture'
    return [
        {'fn': 'icon_collections_registry', 'args': []},
        {'fn': 'icons_registry_and_helpers', 'args': [fdir]},
        {'fn': 'rest_icons_controllers', 'args': []},
        {'fn': 'rest_block_pattern_categories_controller', 'args': []},
    ]


def canonical_api_calls():
    return [
        {'fn': 'canonical_api_ops'},
    ]


def link_template_rewrite_hooks_calls():
    return [
        {'fn': 'link_template_rewrite_hooks_ops'},
    ]


def general_template_hooks_calls():
    return [
        {'fn': 'general_template_hooks_ops'},
    ]


def theme_header_hooks_calls():
    return [
        {'fn': 'theme_header_hooks_ops'},
    ]


def rest_posts_tax_media_calls():
    return [
        {'fn': 'rest_posts_tax_media_ops'},
    ]


def bookmarks_calls():
    return [
        {'fn': 'bookmarks_suite'},
    ]


def link_template_hooks_calls():
    return [
        {'fn': 'link_template_hooks_ops'},
    ]


def links_widget_hooks_calls():
    return [
        {'fn': 'links_widget_hooks_test'},
    ]


def opml_parse_and_gallery_context_calls():
    return [
        {'fn': 'opml_parse_and_gallery_context_test'},
    ]


def sitemaps_core_calls():
    return [
        {'fn': 'sitemaps_core_test'},
    ]


def sitemaps_providers_calls():
    return [
        {'fn': 'sitemaps_providers_test'},
    ]


def theme_remaining_calls():
    return [
        {'fn': 'theme_remaining_probe'},
    ]


def admin_theme_calls():
    return [
        {'fn': 'admin_theme_probe'},
    ]


def rest_themes_controller_calls():
    return [
        {'fn': 'rest_themes_controller_probe'},
    ]


def rest_menu_locations_controller_calls():
    return [
        {'fn': 'rest_menu_locations_controller_probe'},
    ]


def nav_menu_remaining_calls():
    return [
        {'fn': 'nav_menu_remaining_probe'},
    ]


def nav_menu_template_calls():
    return [
        {'fn': 'nav_menu_template_ops'},
    ]


def admin_nav_menu_theme_install_calls():
    return [
        {'fn': 'admin_nav_menu_theme_install_ops'},
    ]


def theme_upgrader_calls():
    return [
        {'fn': 'theme_upgrader_ops'},
    ]


def theme_install_list_table_calls():
    return [
        {'fn': 'theme_install_list_table_ops'},
    ]


def rest_menus_and_converter_calls():
    return [
        {'fn': 'rest_menus_and_converter_ops'},
    ]


def admin_menu_api_calls():
    return [
        {'fn': 'admin_menu_api_ops'},
    ]


def theme_hooks_and_recovery_mode_calls():
    return [
        {'fn': 'theme_hooks_and_recovery_mode_ops'},
    ]


def customize_nav_menu_settings_calls():
    return [
        {'fn': 'customize_nav_menu_settings_ops'},
    ]


def customize_nav_menus_api_calls():
    return [
        {'fn': 'customize_nav_menus_api_ops'},
    ]


def customize_selective_refresh_calls():
    return [
        {'fn': 'customize_selective_refresh_ops'},
    ]


def customize_settings_api_calls():
    return [
        {'fn': 'customize_settings_api_ops'},
    ]


def customize_controls_api_calls():
    return [
        {'fn': 'customize_controls_api_ops'},
    ]


def customize_widgets_api_calls():
    return [
        {'fn': 'customize_widgets_api_ops'},
    ]


def customize_manager_api_calls():
    return [
        {'fn': 'customize_manager_api_ops'},
    ]


def dashboard_hooks_calls():
    return [
        {'fn': 'dashboard_hooks_ops'},
    ]


def editor_hooks_calls():
    return [
        {'fn': 'editor_hooks_ops'},
    ]


def admin_template_post_hooks_calls():
    return [
        {'fn': 'admin_template_post_hooks_ops'},
    ]


def general_template_remaining_hooks_calls():
    return [
        {'fn': 'general_template_remaining_hooks_ops'},
    ]


def feed_formatting_remaining_hooks_calls():
    return [
        {'fn': 'feed_formatting_remaining_hooks_ops'},
    ]


def option_meta_remaining_hooks_calls():
    return [
        {'fn': 'option_meta_remaining_hooks_ops'},
    ]


def comment_remaining_hooks_calls():
    return [
        {'fn': 'comment_remaining_hooks_ops'},
    ]


def post_functions_remaining_hooks_calls():
    return [
        {'fn': 'post_functions_remaining_hooks_ops'},
    ]


def script_pluggable_login_remaining_hooks_calls():
    return [
        {'fn': 'script_pluggable_login_remaining_hooks_ops'},
    ]


def rest_ajax_plugins_remaining_hooks_calls():
    return [
        {'fn': 'rest_ajax_plugins_remaining_hooks_ops'},
    ]


def admin_screens_remaining_hooks_calls():
    return [
        {'fn': 'admin_screens_remaining_hooks_ops'},
    ]


def blocks_cron_editor_remaining_hooks_calls():
    return [
        {'fn': 'blocks_cron_editor_remaining_hooks_ops'},
    ]


def http_plugin_load_remaining_hooks_calls():
    return [
        {'fn': 'http_plugin_load_remaining_hooks_ops'},
    ]


def user_ability_template_remaining_hooks_calls():
    return [
        {'fn': 'user_ability_template_remaining_hooks_ops'},
    ]


def list_block_upgrader_remaining_hooks_calls():
    return [
        {'fn': 'list_block_upgrader_remaining_hooks_ops'},
    ]


def feeds_adminbar_export_remaining_hooks_calls():
    return [
        {'fn': 'feeds_adminbar_export_remaining_hooks_ops'},
    ]


def blocks_rest_revision_remaining_hooks_calls():
    return [
        {'fn': 'blocks_rest_revision_remaining_hooks_ops'},
    ]


def widgets_wp_plugins_remaining_hooks_calls():
    return [
        {'fn': 'widgets_wp_plugins_remaining_hooks_ops'},
    ]


def speculative_widgets_blocks_remaining_hooks_calls():
    return [
        {'fn': 'speculative_widgets_blocks_remaining_hooks_ops'},
    ]


def misc_three_two_remaining_hooks_calls():
    return [
        {'fn': 'misc_three_two_remaining_hooks_ops'},
    ]


def misc_two_one_remaining_hooks_calls():
    return [
        {'fn': 'misc_two_one_remaining_hooks_ops'},
    ]


def final_single_remaining_hooks_calls():
    return [
        {'fn': 'final_single_remaining_hooks_ops'},
    ]


def compat_cache_calls():
    return [
        {'fn': 'compat_cache_ops'},
    ]


def feed_connectors_calls():
    return [
        {'fn': 'feed_connectors_ops'},
    ]


def admin_bar_block_templates_calls():
    return [
        {'fn': 'admin_bar_block_templates_ops'},
    ]


def load_noop_calls():
    return [
        {'fn': 'load_noop_api'},
    ]


def pluggable_schema_misc_calls():
    return [
        {'fn': 'pluggable_schema_misc_api'},
    ]


def user_fonts_dashboard_misc_calls():
    return [
        {'fn': 'user_fonts_dashboard_misc_api'},
    ]


def post_metabox_plugin_template_calls():
    return [
        {'fn': 'post_metabox_plugin_template_api'},
    ]


def blocks_view_https_speculative_calls():
    return [
        {'fn': 'blocks_view_https_speculative_api'},
    ]


def signup_ajax_rss_install_calls():
    return [
        {'fn': 'signup_ajax_rss_install_api'},
    ]


def final_small_files_functions_calls():
    return [
        {'fn': 'final_small_files_functions_api'},
    ]


def core_adminbar_ability_recovery_deps_calls():
    return [
        {'fn': 'core_adminbar_ability_recovery_deps_api'},
    ]


def list_tables_diff_atom_calls():
    return [
        {'fn': 'list_tables_diff_atom_api'},
    ]


def rest_plugins_apppass_fonts_calls():
    return [
        {'fn': 'rest_plugins_apppass_fonts_api'},
    ]


def rest_templates_styles_comments_users_calls():
    return [
        {'fn': 'rest_templates_styles_comments_users_api'},
    ]


def admin_deprecated_calls():
    return [
        {'fn': 'admin_deprecated_api'},
    ]


def includes_deprecated_part1_calls():
    return [
        {'fn': 'includes_deprecated_part1_api'},
    ]


def includes_deprecated_part2_calls():
    return [
        {'fn': 'includes_deprecated_part2_api'},
    ]


def rest_remaining_controllers_calls():
    return [
        {'fn': 'rest_remaining_controllers_api'},
    ]


def rest_posts_rss_pop3_json_calls():
    return [
        {'fn': 'rest_posts_rss_pop3_json_api'},
    ]


def core_snoopy_lists_viewcfg_error_health_calls():
    return [
        {'fn': 'core_snoopy_lists_viewcfg_error_health_api'},
    ]


def core_pointers_events_importer_cache_http_nav_phpass_hook_calls():
    return [
        {'fn': 'core_pointers_events_importer_cache_http_nav_phpass_hook_api'},
    ]


def core_abilities_ai_editor_recovery_token_conn_http_list_calls():
    return [
        {'fn': 'core_abilities_ai_editor_recovery_token_conn_http_list_api'},
    ]


def core_speculation_cache_http_fatal_debug_privacy_regex_interactivity_calls():
    return [
        {'fn': 'core_speculation_cache_http_fatal_debug_privacy_regex_interactivity_api'},
    ]


def core_final_remaining_classes_hooks_calls():
    return [
        {'fn': 'core_final_remaining_classes_hooks_api'},
    ]


def ms_site_network_blogs_load_constants_calls():
    return [
        {'fn': 'ms_site_network_blogs_load_constants_api'},
    ]


def ms_functions_calls():
    return [
        {'fn': 'ms_functions_api'},
    ]


def ms_admin_and_list_tables_calls():
    return [
        {'fn': 'ms_admin_and_list_tables_api'},
    ]


def ms_deprecated_network_hooks_calls():
    return [
        {'fn': 'ms_deprecated_network_hooks_api'},
    ]


def l10n_core_calls():
    return [
        {'fn': 'l10n_core_api'},
    ]


def l10n_classes_calls():
    return [
        {'fn': 'l10n_classes_api'},
    ]


def pomo_calls():
    return [
        {'fn': 'pomo_api'},
    ]


def text_diff_calls():
    return [
        {'fn': 'text_diff_api'},
    ]


def psr_interfaces_calls():
    return [
        {'fn': 'psr_interfaces_api'},
    ]


def http_discovery_calls():
    return [
        {'fn': 'http_discovery_api'},
    ]


def ai_client_core_calls():
    return [
        {'fn': 'ai_client_core_api'},
    ]


def ai_client_providers_calls():
    return [
        {'fn': 'ai_client_providers_api'},
    ]


def getid3_modules_calls():
    return [
        {'fn': 'getid3_modules_api'},
    ]


def simplepie_core_calls():
    return [
        {'fn': 'simplepie_core_api'},
    ]


def simplepie_extras_calls():
    return [
        {'fn': 'simplepie_extras_api'},
    ]


def upgrader_core_calls():
    return [
        {'fn': 'upgrader_core_api'},
    ]


def _cases(native, root, local, binary, config, selected, file_calls, fixture=None):
    return (
        run_suite('taxonomy-api:term-class', native, root, local, binary, config, selected, term_class_calls())
        + run_suite('taxonomy-api:taxonomy-class', native, root, local, binary, config, selected, taxonomy_class_calls())
        + run_suite('taxonomy-api:tax-query', native, root, local, binary, config, selected, tax_query_calls())
        + run_suite('taxonomy-api:category', native, root, local, binary, config, selected, category_calls())
        + run_suite('taxonomy-api:term-meta', native, root, local, binary, config, selected, term_meta_calls())
        + run_suite('taxonomy-api:object-terms', native, root, local, binary, config, selected, object_term_calls())
        + run_suite('taxonomy-api:slug-link', native, root, local, binary, config, selected, slug_link_calls())
        + run_suite('taxonomy-api:term-query', native, root, local, binary, config, selected, term_query_calls())
        + run_suite('taxonomy-api:term-writes', native, root, local, binary, config, selected, term_write_calls())
        + run_suite('taxonomy-api:admin-taxonomy', native, root, local, binary, config, selected, admin_taxonomy_calls())
        + run_suite('taxonomy-api:file-helpers', native, root, local, binary, config, selected, file_calls)
        + run_suite('taxonomy-api:media-filters', native, root, local, binary, config, selected, media_filter_calls())
        + run_suite('taxonomy-api:category-template', native, root, local, binary, config, selected, category_template_calls())
        + run_suite('taxonomy-api:url-to-postid', native, root, local, binary, config, selected, url_to_postid_calls())
        + run_suite('taxonomy-api:image-caption', native, root, local, binary, config, selected, image_caption_calls())
        + run_suite('taxonomy-api:sanitize-register-hooks', native, root, local, binary, config, selected, sanitize_register_hook_calls())
        + run_suite('taxonomy-api:walker-category', native, root, local, binary, config, selected, walker_category_calls())
        + run_suite('taxonomy-api:adjacent-image', native, root, local, binary, config, selected, adjacent_image_calls())
        + run_suite('taxonomy-api:insert-url-form', native, root, local, binary, config, selected, insert_url_form_calls())
        + run_suite('taxonomy-api:fs-direct', native, root, local, binary, config, selected, fs_direct_calls())
        + run_fs_remote_suite(native, root, local, binary, config, selected)
        + run_suite('taxonomy-api:file-media-ops', native, root, local, binary, config, selected, file_media_ops_calls())
        + run_suite('taxonomy-api:media-ops', native, root, local, binary, config, selected, media_ops_calls())
        + run_suite('taxonomy-api:media-upload-hooks', native, root, local, binary, config, selected, media_upload_hook_calls())
        + run_suite('taxonomy-api:media-more', native, root, local, binary, config, selected, media_more_calls())
        + run_suite('taxonomy-api:media-templates', native, root, local, binary, config, selected, media_templates_calls())
        + run_suite('taxonomy-api:media-remaining', native, root, local, binary, config, selected, media_remaining_calls())
        + run_suite('taxonomy-api:image-walker-split', native, root, local, binary, config, selected, image_walker_split_calls(fixture))
        + run_suite('taxonomy-api:terms-list-table', native, root, local, binary, config, selected, terms_list_table_calls())
        + run_suite('taxonomy-api:media-list-table', native, root, local, binary, config, selected, media_list_table_calls())
        + run_suite('taxonomy-api:image-editor-widgets', native, root, local, binary, config, selected, image_editor_widgets_calls(fixture))
        + run_suite('taxonomy-api:media-widgets-sub', native, root, local, binary, config, selected, media_widgets_sub_calls())
        + run_suite('taxonomy-api:custom-image-header', native, root, local, binary, config, selected, custom_image_header_calls(fixture))
        + run_suite('taxonomy-api:rest-taxonomies-terms', native, root, local, binary, config, selected, rest_taxonomies_terms_calls())
        + run_suite('taxonomy-api:rest-attachments-controller', native, root, local, binary, config, selected, rest_attachments_controller_calls(fixture))
        + run_suite('taxonomy-api:ability-categories-upgrader', native, root, local, binary, config, selected, ability_categories_upgrader_calls(fixture))
        + run_suite('taxonomy-api:imagick-customize-image', native, root, local, binary, config, selected, imagick_customize_image_calls(fixture))
        + run_suite('taxonomy-api:oembed-classes', native, root, local, binary, config, selected, oembed_classes_calls())
        + run_suite('taxonomy-api:embed-functions', native, root, local, binary, config, selected, embed_functions_calls())
        + run_suite('taxonomy-api:misc-rewrite', native, root, local, binary, config, selected, misc_rewrite_calls())
        + run_suite('taxonomy-api:edit-tags-hooks', native, root, local, binary, config, selected, edit_tags_hooks_calls())
        + run_suite('taxonomy-api:custom-background', native, root, local, binary, config, selected, custom_background_calls())
        + run_suite('taxonomy-api:term-data-embed-hooks', native, root, local, binary, config, selected, term_data_embed_hooks_calls())
        + run_suite('taxonomy-api:site-icon-tag-cloud', native, root, local, binary, config, selected, site_icon_tag_cloud_calls())
        + run_suite('taxonomy-api:template-post-media', native, root, local, binary, config, selected, template_post_media_calls())
        + run_suite('taxonomy-api:meta-boxes-tax-media', native, root, local, binary, config, selected, meta_boxes_tax_media_calls())
        + run_suite('taxonomy-api:ajax-tax-media-hooks', native, root, local, binary, config, selected, ajax_tax_media_hooks_calls())
        + run_suite('taxonomy-api:link-post-template-hooks', native, root, local, binary, config, selected, link_post_template_hooks_calls())
        + run_suite('taxonomy-api:icons-and-pattern-cats', native, root, local, binary, config, selected, icons_and_pattern_cats_calls(fixture))
        + run_suite('taxonomy-api:canonical-api', native, root, local, binary, config, selected, canonical_api_calls())
        + run_suite('taxonomy-api:link-template-rewrite-hooks', native, root, local, binary, config, selected, link_template_rewrite_hooks_calls())
        + run_suite('taxonomy-api:general-template-hooks', native, root, local, binary, config, selected, general_template_hooks_calls())
        + run_suite('taxonomy-api:theme-header-hooks', native, root, local, binary, config, selected, theme_header_hooks_calls())
        + run_suite('taxonomy-api:rest-posts-tax-media', native, root, local, binary, config, selected, rest_posts_tax_media_calls())
        + run_suite('taxonomy-api:bookmarks', native, root, local, binary, config, selected, bookmarks_calls())
        + run_suite('taxonomy-api:link-template-hooks', native, root, local, binary, config, selected, link_template_hooks_calls())
        + run_suite('taxonomy-api:links-widget-hooks', native, root, local, binary, config, selected, links_widget_hooks_calls())
        + run_suite('taxonomy-api:opml-parse-and-gallery-context', native, root, local, binary, config, selected, opml_parse_and_gallery_context_calls())
        + run_suite('taxonomy-api:sitemaps-core', native, root, local, binary, config, selected, sitemaps_core_calls())
        + run_suite('taxonomy-api:sitemaps-providers', native, root, local, binary, config, selected, sitemaps_providers_calls())
        + run_suite('taxonomy-api:theme-remaining', native, root, local, binary, config, selected, theme_remaining_calls())
        + run_suite('taxonomy-api:admin-theme', native, root, local, binary, config, selected, admin_theme_calls())
        + run_suite('taxonomy-api:rest-themes-controller', native, root, local, binary, config, selected, rest_themes_controller_calls())
        + run_suite('taxonomy-api:rest-menu-locations-controller', native, root, local, binary, config, selected, rest_menu_locations_controller_calls())
        + run_suite('taxonomy-api:nav-menu-remaining', native, root, local, binary, config, selected, nav_menu_remaining_calls())
        + run_suite('taxonomy-api:nav-menu-template', native, root, local, binary, config, selected, nav_menu_template_calls())
        + run_suite('taxonomy-api:admin-nav-menu-theme-install', native, root, local, binary, config, selected, admin_nav_menu_theme_install_calls())
        + run_suite('taxonomy-api:theme-upgrader', native, root, local, binary, config, selected, theme_upgrader_calls())
        + run_suite('taxonomy-api:theme-install-list-table', native, root, local, binary, config, selected, theme_install_list_table_calls())
        + run_suite('taxonomy-api:rest-menus-and-converter', native, root, local, binary, config, selected, rest_menus_and_converter_calls())
        + run_suite('taxonomy-api:admin-menu-api', native, root, local, binary, config, selected, admin_menu_api_calls())
        + run_suite('taxonomy-api:theme-hooks-and-recovery-mode', native, root, local, binary, config, selected, theme_hooks_and_recovery_mode_calls())
        + run_suite('taxonomy-api:customize-nav-menu-settings', native, root, local, binary, config, selected, customize_nav_menu_settings_calls())
        + run_suite('taxonomy-api:customize-nav-menus-api', native, root, local, binary, config, selected, customize_nav_menus_api_calls())
        + run_suite('taxonomy-api:customize-selective-refresh', native, root, local, binary, config, selected, customize_selective_refresh_calls())
        + run_suite('taxonomy-api:customize-settings-api', native, root, local, binary, config, selected, customize_settings_api_calls())
        + run_suite('taxonomy-api:customize-controls-api', native, root, local, binary, config, selected, customize_controls_api_calls())
        + run_suite('taxonomy-api:customize-widgets-api', native, root, local, binary, config, selected, customize_widgets_api_calls())
        + run_suite('taxonomy-api:customize-manager-api', native, root, local, binary, config, selected, customize_manager_api_calls())
        + run_suite('taxonomy-api:dashboard-hooks', native, root, local, binary, config, selected, dashboard_hooks_calls())
        + run_suite('taxonomy-api:editor-hooks', native, root, local, binary, config, selected, editor_hooks_calls())
        + run_suite('taxonomy-api:admin-template-post-hooks', native, root, local, binary, config, selected, admin_template_post_hooks_calls())
        + run_suite('taxonomy-api:general-template-remaining-hooks', native, root, local, binary, config, selected, general_template_remaining_hooks_calls())
        + run_suite('taxonomy-api:feed-formatting-remaining-hooks', native, root, local, binary, config, selected, feed_formatting_remaining_hooks_calls())
        + run_suite('taxonomy-api:option-meta-remaining-hooks', native, root, local, binary, config, selected, option_meta_remaining_hooks_calls())
        + run_suite('taxonomy-api:comment-remaining-hooks', native, root, local, binary, config, selected, comment_remaining_hooks_calls())
        + run_suite('taxonomy-api:post-functions-remaining-hooks', native, root, local, binary, config, selected, post_functions_remaining_hooks_calls())
        + run_suite('taxonomy-api:script-pluggable-login-remaining-hooks', native, root, local, binary, config, selected, script_pluggable_login_remaining_hooks_calls())
        + run_suite('taxonomy-api:rest-ajax-plugins-remaining-hooks', native, root, local, binary, config, selected, rest_ajax_plugins_remaining_hooks_calls())
        + run_suite('taxonomy-api:admin-screens-remaining-hooks', native, root, local, binary, config, selected, admin_screens_remaining_hooks_calls())
        + run_suite('taxonomy-api:blocks-cron-editor-remaining-hooks', native, root, local, binary, config, selected, blocks_cron_editor_remaining_hooks_calls())
        + run_suite('taxonomy-api:http-plugin-load-remaining-hooks', native, root, local, binary, config, selected, http_plugin_load_remaining_hooks_calls())
        + run_suite('taxonomy-api:user-ability-template-remaining-hooks', native, root, local, binary, config, selected, user_ability_template_remaining_hooks_calls())
        + run_suite('taxonomy-api:list-block-upgrader-remaining-hooks', native, root, local, binary, config, selected, list_block_upgrader_remaining_hooks_calls())
        + run_suite('taxonomy-api:feeds-adminbar-export-remaining-hooks', native, root, local, binary, config, selected, feeds_adminbar_export_remaining_hooks_calls())
        + run_suite('taxonomy-api:blocks-rest-revision-remaining-hooks', native, root, local, binary, config, selected, blocks_rest_revision_remaining_hooks_calls())
        + run_suite('taxonomy-api:widgets-wp-plugins-remaining-hooks', native, root, local, binary, config, selected, widgets_wp_plugins_remaining_hooks_calls())
        + run_suite('taxonomy-api:speculative-widgets-blocks-remaining-hooks', native, root, local, binary, config, selected, speculative_widgets_blocks_remaining_hooks_calls())
        + run_suite('taxonomy-api:misc-three-two-remaining-hooks', native, root, local, binary, config, selected, misc_three_two_remaining_hooks_calls())
        + run_suite('taxonomy-api:misc-two-one-remaining-hooks', native, root, local, binary, config, selected, misc_two_one_remaining_hooks_calls())
        + run_suite('taxonomy-api:final-single-remaining-hooks', native, root, local, binary, config, selected, final_single_remaining_hooks_calls())
        + run_suite('taxonomy-api:compat-cache', native, root, local, binary, config, selected, compat_cache_calls())
        + run_suite('taxonomy-api:feed-connectors', native, root, local, binary, config, selected, feed_connectors_calls())
        + run_suite('taxonomy-api:admin-bar-block-templates', native, root, local, binary, config, selected, admin_bar_block_templates_calls())
        + run_suite('taxonomy-api:load-noop', native, root, local, binary, config, selected, load_noop_calls())
        + run_suite('taxonomy-api:pluggable-schema-misc', native, root, local, binary, config, selected, pluggable_schema_misc_calls())
        + run_suite('taxonomy-api:user-fonts-dashboard-misc', native, root, local, binary, config, selected, user_fonts_dashboard_misc_calls())
        + run_suite('taxonomy-api:post-metabox-plugin-template', native, root, local, binary, config, selected, post_metabox_plugin_template_calls())
        + run_suite('taxonomy-api:blocks-view-https-speculative', native, root, local, binary, config, selected, blocks_view_https_speculative_calls())
        + run_suite('taxonomy-api:signup-ajax-rss-install', native, root, local, binary, config, selected, signup_ajax_rss_install_calls())
        + run_suite('taxonomy-api:final-small-files-functions', native, root, local, binary, config, selected, final_small_files_functions_calls())
        + run_suite('taxonomy-api:core-adminbar-ability-recovery-deps', native, root, local, binary, config, selected, core_adminbar_ability_recovery_deps_calls())
        + run_suite('taxonomy-api:list-tables-diff-atom', native, root, local, binary, config, selected, list_tables_diff_atom_calls())
        + run_suite('taxonomy-api:rest-plugins-apppass-fonts', native, root, local, binary, config, selected, rest_plugins_apppass_fonts_calls())
        + run_suite('taxonomy-api:rest-templates-styles-comments-users', native, root, local, binary, config, selected, rest_templates_styles_comments_users_calls())
        + run_suite('taxonomy-api:admin-deprecated', native, root, local, binary, config, selected, admin_deprecated_calls())
        + run_suite('taxonomy-api:includes-deprecated-part1', native, root, local, binary, config, selected, includes_deprecated_part1_calls())
        + run_suite('taxonomy-api:includes-deprecated-part2', native, root, local, binary, config, selected, includes_deprecated_part2_calls())
        + run_suite('taxonomy-api:rest-remaining-controllers', native, root, local, binary, config, selected, rest_remaining_controllers_calls())
        + run_suite('taxonomy-api:rest-posts-rss-pop3-json', native, root, local, binary, config, selected, rest_posts_rss_pop3_json_calls())
        + run_suite('taxonomy-api:core-snoopy-lists-viewcfg-error-health', native, root, local, binary, config, selected, core_snoopy_lists_viewcfg_error_health_calls())
        + run_suite('taxonomy-api:core-pointers-events-importer-cache-http-nav-phpass-hook', native, root, local, binary, config, selected, core_pointers_events_importer_cache_http_nav_phpass_hook_calls())
        + run_suite('taxonomy-api:core-abilities-ai-editor-recovery-token-conn-http-list', native, root, local, binary, config, selected, core_abilities_ai_editor_recovery_token_conn_http_list_calls())
        + run_suite('taxonomy-api:core-speculation-cache-http-fatal-debug-privacy-regex-interactivity', native, root, local, binary, config, selected, core_speculation_cache_http_fatal_debug_privacy_regex_interactivity_calls())
        + run_suite('taxonomy-api:core-final-remaining-classes-hooks', native, root, local, binary, config, selected, core_final_remaining_classes_hooks_calls())
        + run_suite('taxonomy-api:ms-site-network-blogs-load-constants', native, root, local, binary, config, selected, ms_site_network_blogs_load_constants_calls())
        + run_suite('taxonomy-api:ms-functions', native, root, local, binary, config, selected, ms_functions_calls())
        + run_suite('taxonomy-api:ms-admin-and-list-tables', native, root, local, binary, config, selected, ms_admin_and_list_tables_calls())
        + run_suite('taxonomy-api:ms-deprecated-network-hooks', native, root, local, binary, config, selected, ms_deprecated_network_hooks_calls())
        + run_suite('taxonomy-api:l10n-core', native, root, local, binary, config, selected, l10n_core_calls())
        + run_suite('taxonomy-api:l10n-classes', native, root, local, binary, config, selected, l10n_classes_calls())
        + run_suite('taxonomy-api:pomo', native, root, local, binary, config, selected, pomo_calls())
        + run_suite('taxonomy-api:text-diff', native, root, local, binary, config, selected, text_diff_calls())
        + run_suite('taxonomy-api:psr-interfaces', native, root, local, binary, config, selected, psr_interfaces_calls())
        + run_suite('taxonomy-api:http-discovery', native, root, local, binary, config, selected, http_discovery_calls())
        + run_suite('taxonomy-api:ai-client-core', native, root, local, binary, config, selected, ai_client_core_calls())
        + run_suite('taxonomy-api:ai-client-providers', native, root, local, binary, config, selected, ai_client_providers_calls())
        + run_suite('taxonomy-api:getid3-modules', native, root, local, binary, config, selected, getid3_modules_calls())
        + run_suite('taxonomy-api:simplepie-core', native, root, local, binary, config, selected, simplepie_core_calls())
        + run_suite('taxonomy-api:simplepie-extras', native, root, local, binary, config, selected, simplepie_extras_calls())
        + run_suite('taxonomy-api:upgrader-core', native, root, local, binary, config, selected, upgrader_core_calls())
        + run_suite('taxonomy-api:generate-password-ajax', native, root, local, binary, config, selected, [{'id': 'generate-password-ajax', 'fn': 'generate_password_ajax_api'}])
        + run_suite('taxonomy-api:custom-update-action', native, root, local, binary, config, selected, [
            {'fn': 'custom_update_action',
             'args': ['action=wprs-custom', 'update-custom_wprs-custom', '<p>Custom update</p>'],
             'record_hooks': ['update-custom_wprs-custom']},
            {'fn': 'custom_update_action', 'args': ['action=slash%5Cquote%27'],
             'record_hooks': [r"update-custom_slash\\quote\'"]},
            {'fn': 'custom_update_action', 'args': [''],
             'record_hooks': ['update-custom_']},
        ])
        + run_suite('taxonomy-api:edit-site-export', native, root, local, binary, config, selected, [{'id': 'edit-site-export', 'fn': 'edit_site_export_api'}])
        + run_suite('taxonomy-api:ancestors-count', native, root, local, binary, config, selected, ancestor_calls())
        + run_suite('taxonomy-api:rewrite-functions', native, root, local, binary, config, selected, rewrite_function_calls())
        + run_suite('taxonomy-api:numeric-slugs', native, root, local, binary, config, selected, numeric_slug_calls())
        + run_suite('taxonomy-api:writes', native, root, local, binary, config, selected, write_calls())
    )
