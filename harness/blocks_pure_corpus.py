"""Pure helpers of wp-includes/blocks.php; results always come from the pinned PHP."""
import random

SOURCE = 'wp-includes/blocks.php'
SCRIPT = 'harness/php/blocks-pure-golden.php'
COUNTS = {
    'remove_block_asset_path_prefix': 64,
    'generate_block_asset_handle': 192,
    'get_comment_delimited_block_content': 256,
    'has_block': 192,
    'remove_serialized_parent_block': 96,
    'extract_serialized_parent_block': 96,
    'wp_migrate_old_typography_shape': 128,
    'get_block_metadata_i18n_schema': 1,
    'traverse_and_serialize_block': 256,
    'traverse_and_serialize_blocks': 256,
    'apply_block_hooks_to_content': 384,
    'insert_hooked_blocks': 192,
    'set_ignored_hooked_blocks_metadata': 192,
    'get_hooked_blocks': 1,
    'get_dynamic_block_names': 1,
    '_wp_filter_post_meta_footnotes': 256,
    '_wp_footnotes_kses_init': 64,
}
GOLDENS = {name: (SOURCE, count) for name, count in COUNTS.items()}

NAMES = ['core/paragraph', 'core/image', 'core/', 'core/core/x', 'my/block', 'a/b/c', 'x', '', 'Core/Paragraph',
         'core/query-pagination-next', 'plugin/Block_1']
ATTRS = [{}, [], {'a': 1}, {'a': 'x<y>&"z"'}, {'a': '--', 'b': '\\'}, {'list': [1, 2, {'k': None}]}, {'url': 'a/b'},
         {'é': 'ü ☃'}, {'n': 1.5, 't': True, 'f': False}, {'--': '--'}, ['a', 'b'], {'a': {'b': {'c': {}}}}]
CONTENTS = ['', '0', 'x', '<p>hi</p>', 'a<!-- b -->c', ' ', '<!-- wp:inner /-->', 'é']
PARENTS = ['<!-- wp:a -->x<!-- /wp:a -->', '<!-- wp:a {"k":1} --><!-- wp:b -->y<!-- /wp:b --><!-- /wp:a -->',
           '<!-- wp:a /-->', 'no markers', '', '-->', '<!--', 'a-->b<!--c', '<!-- wp:a -->', '--><!--', '<!-- x -->',
           '<!-- wp:a -->é<!-- /wp:a -->']
CONTENT_DOCS = [
    '<!-- wp:group --><div><!-- wp:paragraph --><p>a</p><!-- /wp:paragraph --><!-- wp:image {"id":1} /--></div><!-- /wp:group -->',
    'plain <!-- wp:a /--> text <!-- wp:b {"x":1} --><!-- wp:c /--><!-- wp:d /--><!-- /wp:b --> tail',
    '<!-- wp:columns --><div><!-- wp:column --><!-- wp:p /--><!-- /wp:column --><!-- wp:column /--></div><!-- /wp:columns -->',
    '<!-- wp:a --><!-- wp:b --><!-- wp:c --><!-- wp:d /--><!-- /wp:c --><!-- /wp:b --><!-- /wp:a -->',
    '', 'just text', '<!-- wp:a /--><!-- wp:b /--><!-- wp:c /-->', '<!-- wp:core/x {"a":"<>&"} /-->',
    '<!-- wp:a -->x<!-- wp:b /-->y<!-- wp:c /-->z<!-- /wp:a -->',
]
METADATA = [
    {'name': 'my/b'}, {'name': 'my/b', 'supports': {}}, {'name': 'my/b', 'supports': {'fontSize': True}},
    {'name': 'my/b', 'supports': {'lineHeight': True, 'fontSize': False, 'align': True}},
    {'name': 'my/b', 'supports': {'typography': {'fontSize': True}, 'lineHeight': True}},
    {'name': 'my/b', 'supports': {'typography': 'x', '__experimentalFontFamily': True}},
    {'name': 'my/b', 'supports': {'__experimentalFontStyle': 1, '__experimentalFontWeight': 2,
                                   '__experimentalLetterSpacing': 3, '__experimentalTextDecoration': 4,
                                   '__experimentalTextTransform': 5, 'fontSize': 6, 'lineHeight': 7}},
    {'name': 'my/b', 'supports': None}, {'name': 'my/b', 'supports': []}, {'name': 'a<b>', 'supports': {'fontSize': 0}},
    {'name': 'my/b', 'supports': {'fontSize': None}}, {'name': 'my/b', 'supports': {'typography': {}, 'fontSize': []}},
]


HOOK_CONTENTS = [
    '<!-- wp:group --><div><!-- wp:paragraph --><p>a</p><!-- /wp:paragraph --><!-- wp:paragraph --><p>b</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
    '<!-- wp:template-part {"slug":"header"} /--><!-- wp:post-content /--><!-- wp:template-part {"slug":"footer","theme":"other"} /-->',
    '<!-- wp:paragraph /--><!-- wp:more /--><!-- wp:navigation /-->',
    '<!-- wp:paragraph {"metadata":{"ignoredHookedBlocks":["x/a"]}} /-->',
    '<!-- wp:group --><!-- wp:group --><!-- wp:paragraph /--><!-- /wp:group --><!-- /wp:group -->',
    'plain text only', '', '<!-- wp:more --><!--more--><!-- /wp:more --><!-- wp:paragraph /-->',
    '<!-- wp:columns --><div><!-- wp:column --><!-- wp:paragraph /--><!-- /wp:column --><!-- wp:column /--></div><!-- /wp:columns -->',
]
ANCHORS = ['core/paragraph', 'core/group', 'core/template-part', 'core/post-content', 'core/column', 'core/columns', 'core/more']
POSITIONS = ['before', 'after', 'first_child', 'last_child']
HOOK_TYPES = ['x/a', 'x/b', 'core/paragraph', 'core/more', 'core/navigation', 'x/c']


def hook_filters(rng):
    filters = []
    for _ in range(rng.randrange(0, 4)):
        kind = rng.choice(['types', 'types', 'types', 'types_clear', 'block_attrs', 'block_null', 'specific'])
        if kind == 'types':
            filters.append({'kind': kind, 'anchor': rng.choice(ANCHORS), 'position': rng.choice(POSITIONS),
                            'add': rng.sample(HOOK_TYPES, rng.randrange(1, 3)), 'priority': rng.choice([5, 10, 20])})
        elif kind == 'types_clear':
            filters.append({'kind': kind, 'anchor': rng.choice(ANCHORS), 'priority': rng.choice([10, 30])})
        elif kind == 'block_attrs':
            filters.append({'kind': kind, 'type': rng.choice(HOOK_TYPES), 'attrs': rng.choice([{'k': 'v'}, {'n': 1}, {}])})
        elif kind == 'block_null':
            filters.append({'kind': kind, 'type': rng.choice(HOOK_TYPES)})
        else:
            filters.append({'kind': kind, 'type': rng.choice(HOOK_TYPES), 'html': rng.choice(['<p>x</p>', ''])})
    return filters


FOOTNOTES = [
    [{'id': 'a1', 'content': 'text'}], [{'id': 'A B', 'content': '<b>bold</b><script>x</script>'}],
    [{'id': 'x', 'content': ''}, {'id': '', 'content': 'y'}, {'id': 'ok', 'content': 'fine'}],
    [{'id': 'q', 'content': 'say "hi" \\ it\'s <a href="javascript:x">l</a>'}], [], {}, 'x', 5, None,
    [{'id': 1, 'content': 'n'}], [{'id': 0, 'content': 'z'}], [{'id': '9', 'content': '0'}], ['str', 3, None],
    [{'id': 'é!', 'content': 'ünï <em>c</em>'}], {'k': {'id': 'a', 'content': 'b'}}, [{'content': 'no id'}, {'id': 'no content'}],
    [{'id': 'm', 'content': '<p onclick="x">p</p><img src=x onerror=y>'}], [{'id': 'U_1-x', 'content': '&amp; &lt; &#8212;'}],
]


def footnote_programs(count, rng):
    out = []
    while len(out) < count:
        value = rng.choice(FOOTNOTES)
        import json
        text = json.dumps(value) if rng.random() < 0.9 else rng.choice(['', 'not json', '[', '{"a":', 'null', 'true', '"str"'])
        out.append({'hex': text.encode().hex()})
    return out


def footnote_init_programs(count, rng):
    out = []
    while len(out) < count:
        ops = []
        for _ in range(rng.randrange(2, 8)):
            kind = rng.choice(['init', 'init', 'remove', 'force', 'has', 'apply'])
            if kind == 'init':
                ops.append({'op': 'init', 'can': rng.choice([True, False])})
            elif kind == 'force':
                ops.append({'op': 'force', 'arg': rng.choice([True, False, 0, 1, '', 'x', None, []])})
            elif kind == 'apply':
                import json
                ops.append({'op': 'apply', 'hex': json.dumps(rng.choice(FOOTNOTES)).encode().hex()})
            else:
                ops.append({'op': kind})
        out.append({'ops': ops})
    return out


def programs_for(function):
    rng = random.Random(f'blocks-{function}')
    count = COUNTS[function]
    out = []
    if function == 'remove_block_asset_path_prefix':
        values = ['file:./x.js', 'file:x', 'file:', 'file:./', 'x', 'file:./a/b', 'FILE:x', '', 'file:.//x', 'file:../x',
                  'file:file:./x', ' file:x', 'file:.', 'script.js', 'file:./é']
        while len(out) < count:
            out.append({'hex': rng.choice(values).encode().hex()})
    elif function == 'generate_block_asset_handle':
        core_fields = ['editorScript', 'editorStyle', 'script', 'style', 'viewScript', 'viewScriptModule', 'viewStyle',
                       'editorScriptModule', 'scriptModule', 'ViewScriptMODULE', 'x', '', 'viewx', 'editor']
        plain_fields = ['editorScript', 'editorStyle', 'script', 'style', 'viewScript', 'viewScriptModule', 'viewStyle']
        while len(out) < count:
            name = rng.choice(NAMES)
            field = rng.choice(core_fields if name.startswith('core/') else plain_fields)
            out.append({'name': name, 'field': field, 'index': rng.choice([0, 0, 1, 2, 5])})
    elif function == 'get_comment_delimited_block_content':
        while len(out) < count:
            out.append({'name': rng.choice(NAMES + [None]), 'attrs': rng.choice(ATTRS),
                        'content': rng.choice(CONTENTS).encode().hex()})
    elif function == 'has_block':
        contents = ['<!-- wp:paragraph -->x<!-- /wp:paragraph -->', '<!-- wp:core/paragraph {"a":1} /-->',
                    '<!-- wp:my/block /-->', '<!-- wp:image /-->', 'no blocks', '', '<!-- wp:paragraph/-->',
                    '<!-- wp:a/b {"x":1} -->', '<!-- wp:paragraph  -->', '<!--wp:paragraph -->', '<!-- wp:Paragraph -->']
        names = ['paragraph', 'core/paragraph', 'my/block', 'image', 'core/image', 'a/b', 'a', '', 'Paragraph', 'core/']
        while len(out) < count:
            out.append({'name': rng.choice(names), 'content': rng.choice(contents).encode().hex()})
    elif function in ('remove_serialized_parent_block', 'extract_serialized_parent_block'):
        while len(out) < count:
            out.append({'hex': rng.choice(PARENTS).encode().hex()})
    elif function == 'wp_migrate_old_typography_shape':
        while len(out) < count:
            out.append({'metadata': rng.choice(METADATA)})
    elif function == 'get_block_metadata_i18n_schema':
        out.append({})
    elif function == 'apply_block_hooks_to_content':
        while len(out) < count:
            out.append({'hex': rng.choice(HOOK_CONTENTS).encode().hex(), 'filters': hook_filters(rng),
                        'callback': rng.choice(['insert_hooked_blocks', 'insert_hooked_blocks', 'set_ignored_hooked_blocks_metadata',
                                                'insert_hooked_blocks_and_set_ignored_hooked_blocks_metadata'])})
    elif function in ('insert_hooked_blocks', 'set_ignored_hooked_blocks_metadata'):
        while len(out) < count:
            anchor = rng.choice(ANCHORS)
            position = rng.choice(POSITIONS)
            hooked = {anchor: {position: rng.sample(HOOK_TYPES, rng.randrange(0, 4))}}
            out.append({'hex': rng.choice(HOOK_CONTENTS[:5] + HOOK_CONTENTS[7:]).encode().hex(), 'filters': hook_filters(rng),
                        'position': position, 'hooked': hooked})
    elif function == '_wp_filter_post_meta_footnotes':
        out = footnote_programs(count, rng)
    elif function == '_wp_footnotes_kses_init':
        out = footnote_init_programs(count, rng)
    elif function in ('get_hooked_blocks', 'get_dynamic_block_names'):
        out.append({})
    else:
        while len(out) < count:
            out.append({'hex': rng.choice(CONTENT_DOCS).encode().hex(), 'pre': rng.choice(['none', 'tag', 'mutate']),
                        'post': rng.choice(['none', 'tag', 'mutate']), 'index': rng.randrange(0, 3)})
    return out
