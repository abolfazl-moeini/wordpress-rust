"""media.php content tag filtering: wp_filter_content_tags, the_content and
wp_get_loading_optimization_attributes programs on both systems."""
import json
import os
import subprocess

BIG = '<img src="http://127.0.0.1:8081/big.png" width="800" height="600" alt="">'
SMALL = '<img src="http://127.0.0.1:8081/small.png" width="100" height="100">'
FRAME = '<iframe src="https://example.test/embed" width="560" height="315"></iframe>'


def call(fn, content=None, context=None, loop=False, **extra):
    row = {'fn': fn, 'in_the_loop': loop}
    if content is not None:
        row['content'] = content
    if context is not None:
        row['context'] = context
    row.update(extra)
    return row


def programs():
    filter_contexts = [None, 'the_content', 'template', 'template_part_header', 'get_header_image_tag', 'widget_text_content', 'the_excerpt']
    single = [
        BIG, SMALL, FRAME,
        '<p>No tags here.</p>',
        '<IMG src="a.png" width="800" height="600">',
        '<img src="a.png">',
        "<img src='a.png' width='800' height='600'>",
        '<img width="800" height="600" alt="no source">',
        '<img src="a.png" width="800">',
        '<img src="a.png" width="800" height="600" loading="eager">',
        '<img src="a.png" width="800" height="600" loading="lazy">',
        '<img src="a.png" width="800" height="600" fetchpriority="low">',
        '<img src="a.png" width="800" height="600" fetchpriority="high">',
        '<img src="a.png" width="800" height="600" fetchpriority="auto">',
        '<img src="a.png" width="800" height="600" decoding="sync">',
        '<img src="a.png" width="800" height="600" sizes="(max-width: 800px) 100vw, 800px" srcset="a.png 800w">',
        '<img src="a.png" width="800" height="600" loading="lazy" sizes="auto, 800px">',
        '<img src="a.png" width="800" height="600" loading="lazy" sizes="100vw">',
        '<img src="a.png" width="" height="600" loading="lazy" sizes="100vw">',
        '<img class="wp-image-42" src="http://127.0.0.1:8081/wp-content/uploads/a.png" alt="">',
        '<img class="size-full wp-image-999999" src="a.png?ver=1" width="800" height="600">',
        '<img class="wp-image-0" src="a.png" width="800" height="600">',
        '<iframe src="x" width="560"></iframe>',
        '<iframe width="560" height="315"></iframe>',
        '<iframe src="x" width="560" height="315" loading="eager"></iframe>',
        '<p>' + BIG + '</p><p>' + BIG + '</p>' + FRAME + FRAME,
    ]
    out = []
    for context in filter_contexts:
        for loop in (False, True):
            out.append([call('filter', html, context, loop) for html in single])
    # Counter progression inside and outside the main loop.
    for loop in (False, True):
        out.append([call('filter', BIG, 'the_content', loop) for _ in range(5)])
        out.append([call('filter', SMALL, 'the_content', loop), call('filter', BIG + BIG + SMALL + BIG, 'the_content', loop),
                    call('filter', FRAME + BIG, 'the_content', loop)])
        out.append([call('filter', BIG, 'template_part_header', loop), call('filter', BIG, 'the_content', loop),
                    call('filter', SMALL, 'template_part_header', loop), call('filter', BIG, 'template_part_header', loop)])
    # Through the_content: wpautop, texturize and the other default filters.
    out.append([call('the_content', 'Para one.\n\n' + BIG + '\n\n' + FRAME, loop=True, post=5),
                call('the_content', 'Second ' + SMALL + ' & more.', loop=True, post=5),
                call('the_content', '<!-- wp:paragraph --><p>Block ' + BIG + '</p><!-- /wp:paragraph -->', post=5)])
    attrs = [
        {'src': 'a.png', 'width': 800, 'height': 600},
        {'src': 'a.png', 'width': 800, 'height': 600, 'loading': 'lazy'},
        {'src': 'a.png', 'width': 800, 'height': 600, 'fetchpriority': 'low'},
        {'src': 'a.png', 'width': 800, 'height': 600, 'decoding': 'sync'},
        {'src': 'a.png'},
    ]
    for context in ['the_content', 'template', 'template_part_header', 'wp_get_attachment_image']:
        for tag in ('img', 'iframe', 'video'):
            out.append([call('attrs', context=context, loop=loop, tag=tag, attr=attr)
                        for attr in attrs for loop in (False, True)])
    return out


def cases(native, root, local, binary, config, selected):
    suite = 'media:content-tags'
    if selected is not None and selected != suite:
        return []
    corpus = programs()
    inputs = local / f'media-content-tags-{os.getpid()}.json'
    inputs.write_text(json.dumps(corpus))
    try:
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/media-content-tags.php'), str(inputs)))
        result = subprocess.run([str(binary), 'content-tags-check', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=120)
    finally:
        inputs.unlink(missing_ok=True)
    if result.returncode:
        raise RuntimeError('Content tags probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = []
    for program, want, got in zip(corpus, expected, actual):
        for step, a, b in zip(program, want, got):
            if a != b:
                differences.append({'call': step, 'reference': a, 'wprs': b})
    if len(expected) != len(actual):
        differences.append({'count': [len(expected), len(actual)]})
    calls = sum(len(p) for p in corpus)
    return [{'id': suite, 'kind': 'media', 'passed': not differences, 'programs': calls,
             'differences': differences}]
