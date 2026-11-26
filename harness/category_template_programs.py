"""Random programs for the theme-api:category-template suite: the
category-template.php functions and the category walkers, over a small term
hierarchy seeded into both databases for the suite and removed afterwards."""
import random

# term_id, name, slug, taxonomy, parent, description, count
TERMS = [
    (900001, 'Parent Cat', 'parent-cat', 'category', 0, "Parent <b>desc</b> -- 'quoted'", 0),
    (900002, 'Child Cat', 'child-cat', 'category', 900001, 'Child line one\n\nline two', 1),
    (900003, 'Grand Child', 'grand-child', 'category', 900002, '', 2),
    (900004, 'Second Tag', 'second-tag', 'post_tag', 0, 'A tag [gallery] "x"', 2),
    (900005, '10 Numbers', '10-numbers', 'category', 0, '', 1),
    (900006, 'Café & "Quotes"', 'cafe-quotes', 'post_tag', 0, '', 1),
]
RELATIONSHIPS = [(5, 900003), (5, 900004), (1, 900002), (1, 900006), (6, 900003), (6, 900004), (7, 900005)]

POSTS = [0, 1, 2, 5, 6, 7, 999999, '5', None, False]
TERM_IDS = [0, 1, 2, 3, 4, 10, 11, 12, 900001, 900002, 900003, 900004, 900005, 900006, 999999, '900002', 'abc', None, -5]
TAXONOMIES = ['category', 'post_tag', 'nav_menu', 'nope', 'post_format', '']
SEPARATORS = ['', ', ', ' / ', '|', None]
NAMES = ['Apple', 'apple', 'Banana', 'b10', 'b9', 'Zeta', 'älpha', '10', '9', 'x & y', '', '<em>t</em>']


def _term_value(rng):
    r = rng.random()
    if r < 0.15:
        return rng.choice(['Parent Cat', 'child-cat', 'grand-child', 'Second Tag', 'second-tag', 'nope', '10',
                           '10-numbers', 'Uncategorized', 'uncategorized'])
    if r < 0.25:
        return [rng.choice(TERM_IDS[:-3]) for _ in range(rng.randrange(0, 3))] + [rng.choice(['parent-cat', 'Child Cat', 'x'])]
    return rng.choice(TERM_IDS)


def _element(rng, term_id, ids, taxonomy):
    e = {'term_id': term_id, 'parent': rng.choice([0, 0] + ids + [99]) if ids else rng.choice([0, 0, 99]),
         'name': rng.choice(NAMES), 'slug': f's{term_id}', 'taxonomy': taxonomy,
         'count': rng.randrange(0, 1500), 'description': rng.choice(['', 'Desc <b>x</b>', 'A "q"'])}
    return e


def _elements(rng):
    taxonomy = rng.choice(['category', 'category', 'post_tag'])
    ids = []
    out = []
    for _ in range(rng.randrange(0, 8)):
        term_id = rng.choice([n for n in range(2, 40) if n not in ids])
        out.append(_element(rng, term_id, ids, taxonomy))
        ids.append(term_id)
    rng.shuffle(out)
    return out, ids


def _walk(rng, dropdown):
    elements, ids = _elements(rng)
    options = {}
    if dropdown:
        if rng.random() < 0.5:
            options['show_count'] = rng.choice([0, 1, True])
        if rng.random() < 0.5:
            options['selected'] = rng.choice(ids + [0, '', 's3']) if ids else 0
        if rng.random() < 0.4:
            options['value_field'] = rng.choice(['slug', 'name', 'nope', 'term_id'])
    else:
        if rng.random() < 0.7:
            options['style'] = rng.choice(['list', 'list', 'none'])
        for name in ('show_count', 'use_desc_for_title'):
            if rng.random() < 0.4:
                options[name] = rng.choice([0, 1])
        if rng.random() < 0.3:
            options['separator'] = rng.choice([', ', '<br />', ''])
        if rng.random() < 0.35 and ids:
            options['current_category'] = rng.choice([rng.choice(ids), ','.join(str(i) for i in ids[:2]), ids[:2]])
    depth = rng.choice([-2, -1, 0, 0, 1, 2, 3])
    return ['walk_dropdown' if dropdown else 'walk', elements, depth, options]


def _tag(rng, i):
    t = {'name': rng.choice(NAMES), 'count': rng.choice([0, 1, 2, 5, 10, 100, 1000, 12345]),
         'link': rng.choice(['http://example.com/t/' + str(i), '#', 'javascript:alert(1)', '/rel?x=1&y=2']),
         'slug': f't{i}'}
    if rng.random() < 0.5:
        t['id'] = rng.choice([i, 100 + i, f'k{i}'])
    return t


def _cloud(rng):
    tags = [_tag(rng, i) for i in range(rng.randrange(0, 7))]
    args = {}
    for name, values in (('smallest', [8, 10, 8.5, '12']), ('largest', [22, 8, 30, 15.75, '22']),
                         ('unit', ['pt', 'px', 'em', '%']), ('number', [0, 1, 2, 3, -1, '2']),
                         ('format', ['flat', 'list', 'array', 'x']), ('separator', ["\n", ', ', '']),
                         ('orderby', ['name', 'count', 'x']), ('order', ['ASC', 'DESC', 'asc']),
                         ('show_count', [0, 1, True]), ('filter', [0, 1])):
        if rng.random() < 0.4:
            args[name] = rng.choice(values)
    r = rng.random()
    if r < 0.15:
        args['topic_count_text'] = {'singular': '%s topic', 'plural': '%s topics', 'context': None, 'domain': None}
    elif r < 0.25:
        args['topic_count_text_callback'] = 'default_topic_count_text'
    elif r < 0.35:
        args['single_text'] = '%s one'
        args['multiple_text'] = '%s many'
    return ['cloud', tags, rng.choice([args, args, ''])]


def _step(rng):
    kind = rng.choice(['link', 'tag_link', 'parents', 'term_parents', 'get_category', 'by_id', 'cat_list',
                       'the_category', 'in_category', 'cat_desc', 'tag_desc', 'term_desc', 'terms', 'term_list',
                       'tags', 'tag_list', 'the_terms', 'has_category', 'has_tag', 'has_term', 'scale',
                       'name_sort', 'count_sort', 'cloud', 'cloud', 'walk', 'walk', 'walk', 'walk_dropdown',
                       'walk_dropdown', 'paged_walk', 'paged_walk'])
    term = lambda: rng.choice(TERM_IDS)
    post = lambda: rng.choice(POSTS)
    tax = lambda: rng.choice(TAXONOMIES)
    sep = lambda: rng.choice(SEPARATORS)
    if kind in ('link', 'tag_link', 'by_id', 'cat_desc', 'tag_desc', 'term_desc'):
        return [kind, term()]
    if kind == 'parents':
        return [kind, term(), rng.choice([True, False, 1, 0, 'false']), rng.choice(['/', ' » ', '']), rng.choice([True, False])]
    if kind == 'term_parents':
        args = {}
        for name, values in (('format', ['name', 'slug', 'x']), ('separator', ['/', ' > ', '']),
                             ('link', [True, False, 'false', 0, 'yes']), ('inclusive', [True, False, 'false', 0])):
            if rng.random() < 0.5:
                args[name] = rng.choice(values)
        return [kind, term(), rng.choice(['category', 'category', 'post_tag', 'nope', '']), rng.choice([args, args, ''])]
    if kind in ('get_category', 'tags'):
        return [kind, post()]
    if kind in ('cat_list', 'the_category'):
        return [kind, sep() or '', rng.choice(['', 'multiple', 'single', 'SINGLE', 'x']), post()]
    if kind in ('in_category', 'has_category', 'has_tag'):
        return [kind, _term_value(rng) if rng.random() < 0.8 else rng.choice(['', None, 0, []]), post()]
    if kind == 'has_term':
        return [kind, _term_value(rng) if rng.random() < 0.8 else '', tax(), post()]
    if kind == 'terms':
        return [kind, post(), tax()]
    if kind in ('term_list', 'the_terms'):
        return [kind, post(), tax(), rng.choice(['', 'Tags: ', '<p>']), rng.choice([', ', '', ' | ']), rng.choice(['', '</p>'])]
    if kind == 'tag_list':
        return [kind, rng.choice(['', 'Tags: ']), rng.choice([', ', '']), rng.choice(['', '.']), post()]
    if kind == 'scale':
        return [kind, rng.choice([0, 1, 2, 9, 10, 99, 1000, 12345, '7', 2.5])]
    if kind == 'name_sort':
        return [kind, {'name': rng.choice(NAMES)}, {'name': rng.choice(NAMES)}]
    if kind == 'count_sort':
        return [kind, {'count': rng.choice([0, 1, 5, '7', 2.5])}, {'count': rng.choice([0, 3, '7', 1.25])}]
    if kind == 'cloud':
        return _cloud(rng)
    if kind == 'paged_walk':
        step = _walk(rng, rng.random() < 0.5)
        options = step[3]
        for name in ('reverse_top_level', 'reverse_children'):
            if rng.random() < 0.3:
                options[name] = rng.choice([0, 1, True])
        style = 'list' if step[0] == 'walk' else 'dropdown'
        return ['paged_walk', step[1], step[2], rng.choice([0, 1, 1, 2, 3]), rng.choice([-1, 1, 2, 3]), style, options]
    return _walk(rng, kind == 'walk_dropdown')


def programs(count=500, seed=1414):
    rng = random.Random(seed)
    return [{'op': 'cattpl', 'steps': [_step(rng) for _ in range(rng.randrange(2, 8))]} for _ in range(count)]


_COUNTERS = {}


def _q(value):
    return "'" + str(value).replace('\\', '\\\\').replace("'", "\\'") + "'"


def setup(native, insert):
    import db_seed
    import instance
    ids = ','.join(str(t[0]) for t in TERMS)
    for database in (instance.REFERENCE_DB, instance.TARGET_DB):
        if insert:
            _COUNTERS[database] = {t: db_seed.auto_increment(native, database, t) for t in ('wp_terms', 'wp_term_taxonomy')}
        native.sql(f"DELETE FROM `{database}`.wp_term_relationships WHERE term_taxonomy_id IN ({ids});"
                   f" DELETE FROM `{database}`.wp_term_taxonomy WHERE term_taxonomy_id IN ({ids});"
                   f" DELETE FROM `{database}`.wp_terms WHERE term_id IN ({ids})")
        if not insert:
            for table, value in _COUNTERS[database].items():
                db_seed.restore_auto_increment(native, database, table, value)
            continue
        statements = []
        for term_id, name, slug, taxonomy, parent, description, count in TERMS:
            statements.append(f"INSERT INTO `{database}`.wp_terms (term_id, name, slug, term_group) VALUES"
                              f" ({term_id}, {_q(name)}, {_q(slug)}, 0)")
            statements.append(f"INSERT INTO `{database}`.wp_term_taxonomy (term_taxonomy_id, term_id, taxonomy, description, parent, count)"
                              f" VALUES ({term_id}, {term_id}, {_q(taxonomy)}, {_q(description)}, {parent}, {count})")
        for object_id, tt in RELATIONSHIPS:
            statements.append(f"INSERT INTO `{database}`.wp_term_relationships (object_id, term_taxonomy_id, term_order)"
                              f" VALUES ({object_id}, {tt}, 0)")
        native.sql('SET NAMES utf8mb4; ' + '; '.join(statements))
