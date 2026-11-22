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

    # Responsive image markup and intermediate size generation:
    # wp_get_attachment_image/_src/_url/_srcset/_sizes, get_the_post_thumbnail,
    # wp_calculate_image_srcset/sizes, wp_image_add_srcset_and_sizes,
    # wp_image_src_get_dimensions, wp_image_file_matches_image_meta,
    # _wp_get_image_size_from_meta, _wp_get_attachment_relative_path,
    # wp_image_matches_ratio, image_hwstring, wp_filter_content_tags with
    # attachment metadata, and image_make_intermediate_size.
    base_url = 'http://127.0.0.1:8081/wp-content/uploads/'
    sized_meta = {
        'width': 1600,
        'height': 1200,
        'file': '2020/01/sized.jpg',
        'sizes': {
            'thumbnail': {'file': 'sized-150x150.jpg', 'width': 150, 'height': 150, 'mime-type': 'image/jpeg'},
            'medium': {'file': 'sized-300x225.jpg', 'width': 300, 'height': 225, 'mime-type': 'image/jpeg'},
            'medium_large': {'file': 'sized-768x576.jpg', 'width': 768, 'height': 576, 'mime-type': 'image/jpeg'},
            'large': {'file': 'sized-1024x768.jpg', 'width': 1024, 'height': 768, 'mime-type': 'image/jpeg'},
            '1536x1536': {'file': 'sized-1536x1152.jpg', 'width': 1536, 'height': 1152, 'mime-type': 'image/jpeg'},
        },
    }
    edited_meta = {
        'width': 800,
        'height': 600,
        'file': '2020/01/edited-e1700000000123.jpg',
        'original_image': 'edited.jpg',
        'sizes': {
            'thumbnail': {'file': 'edited-e1700000000123-150x150.jpg', 'width': 150, 'height': 150, 'mime-type': 'image/jpeg'},
            'medium': {'file': 'edited-e1700000000123-300x225.jpg', 'width': 300, 'height': 225, 'mime-type': 'image/jpeg'},
            'large': {'file': 'edited-1024x768.jpg', 'width': 1024, 'height': 768, 'mime-type': 'image/jpeg'},
        },
    }
    gif_meta = {
        'width': 600,
        'height': 400,
        'file': '2020/01/anim.gif',
        'sizes': {
            'thumbnail': {'file': 'anim-150x150.gif', 'width': 150, 'height': 150, 'mime-type': 'image/gif'},
            'medium': {'file': 'anim-300x200.gif', 'width': 300, 'height': 200, 'mime-type': 'image/gif'},
        },
    }
    legacy_meta = {
        'width': 1024,
        'height': 768,
        'file': 'wp-content/uploads/2008/06/legacy.jpg',
        'sizes': {
            'thumbnail': {'file': 'legacy-150x150.jpg', 'width': 150, 'height': 150, 'mime-type': 'image/jpeg'},
            'medium': {'file': 'legacy-300x225.jpg', 'width': 300, 'height': 225, 'mime-type': 'image/jpeg'},
        },
    }
    seed_step = call('seed', attachments=[
        {'id': 777001, 'file': '2020/01/sized.jpg', 'alt': '  A <b>sized</b> fixture  ', 'meta': sized_meta},
        {'id': 777002, 'file': '2020/01/edited-e1700000000123.jpg', 'alt': 'Edited alt', 'meta': edited_meta},
        {'id': 777003, 'file': '2020/01/anim.gif', 'mime': 'image/gif', 'alt': 'Animated', 'meta': gif_meta},
        {'id': 777004, 'file': 'wp-content/uploads/2008/06/legacy.jpg', 'alt': '', 'meta': legacy_meta},
        {'id': 777005, 'file': '2020/01/notes.txt', 'mime': 'text/plain', 'alt': ''},
        {'id': 777006, 'post_type': 'post', 'title': 'Thumb post', 'thumbnail_id': 777001},
    ])

    responsive = [seed_step]
    for size in ('thumbnail', 'medium', 'medium_large', 'large', '1536x1536', 'full', 'unknown', '',
                 [400, 300], [100, 100], [0, 300], []):
        responsive.append(call('attachment_image_src', id=777001, size=size))
        responsive.append(call('attachment_image_url', id=777001, size=size))
        responsive.append(call('attachment_image', id=777001, size=size))
    for size in ('thumbnail', 'medium', 'large', 'full', [400, 300]):
        responsive.append(call('attachment_image_srcset', id=777001, size=size))
        responsive.append(call('attachment_image_sizes', id=777001, size=size))
    # Attribute overrides, icon fallback, edited/GIF/legacy attachments, post thumbnails.
    responsive.extend([
        call('attachment_image', id=777001, size='large', loop=True),
        call('attachment_image', id=777001, size='medium',
             attr={'class': 'custom-img', 'alt': 'Custom "alt"', 'decoding': 'sync', 'loading': False}),
        call('attachment_image', id=777001, size='medium',
             attr={'width': '400', 'height': '300', 'fetchpriority': 'low'}),
        call('attachment_image', id=777001, size='medium',
             attr={'sizes': '50vw'}),
        call('attachment_image', id=777001, size='medium',
             attr={'srcset': 'custom.jpg 1x', 'decoding': 'invalid'}),
        call('attachment_image', id=777002, size='full'),
        call('attachment_image', id=777002, size='medium'),
        call('attachment_image_srcset', id=777002, size='medium'),
        call('attachment_image', id=777003, size='full'),
        call('attachment_image', id=777003, size='medium'),
        call('attachment_image_srcset', id=777003, size='full'),
        call('attachment_image_srcset', id=777003, size='medium'),
        call('attachment_image', id=777004, size='medium'),
        call('attachment_image_src', id=777005, size='thumbnail', icon=False),
        call('attachment_image_src', id=777005, size='thumbnail', icon=True),
        call('attachment_image_url', id=777005, size='thumbnail', icon=True),
        call('attachment_image', id=777005, size='thumbnail', icon=False),
        call('attachment_image', id=777005, size='thumbnail', icon=True),
        call('attachment_image_src', id=999999, size='thumbnail'),
        call('attachment_image', id=999999, size='thumbnail'),
        call('post_thumbnail', post_id=777006, size='large', loop=True),
        call('post_thumbnail', post_id=777006, size='medium', loop=False),
        call('post_thumbnail', post_id=999999, size='medium'),
    ])
    out.append(responsive)

    # wp_filter_content_tags with attachment metadata (width/height and srcset/sizes injection).
    content_with_meta = [
        seed_step,
        call('filter', f'<img class="wp-image-777001" src="{base_url}2020/01/sized-1024x768.jpg" alt="">',
             'the_content', loop=True),
        call('filter', f'<img class="wp-image-777001" src="{base_url}2020/01/sized.jpg" style="width: 400px;" alt="">',
             'the_content', loop=True),
        call('filter', f'<img class="wp-image-777002" src="{base_url}2020/01/edited-e1700000000123.jpg" alt="">',
             'the_content', loop=True),
        call('filter', f'<img class="wp-image-777002" src="{base_url}2020/01/edited.jpg" width="800" height="600" alt="">',
             'the_content', loop=True),
        call('filter',
             f'<p><img class="wp-image-777001" src="{base_url}2020/01/sized-300x225.jpg" alt=""></p>'
             f'<p><img class="wp-image-777002" src="{base_url}2020/01/edited-e1700000000123-300x225.jpg" alt=""></p>',
             'the_content', loop=True),
    ]
    out.append(content_with_meta)

    # Direct helper calls: wp_calculate_image_srcset, wp_calculate_image_sizes,
    # wp_image_add_srcset_and_sizes, wp_image_src_get_dimensions,
    # wp_image_file_matches_image_meta, _wp_get_image_size_from_meta,
    # _wp_get_attachment_relative_path, wp_image_matches_ratio, image_hwstring.
    helpers = [
        seed_step,
        call('calculate_srcset', size=[1024, 768], src=f'{base_url}2020/01/sized-1024x768.jpg', meta=sized_meta),
        call('calculate_srcset', size=[300, 225], src=f'{base_url}2020/01/sized-300x225.jpg', meta=sized_meta),
        call('calculate_srcset', size=[150, 150], src=f'{base_url}2020/01/sized-150x150.jpg', meta=sized_meta),
        call('calculate_srcset', size=[0, 0], src=f'{base_url}2020/01/sized.jpg', meta=sized_meta),
        call('calculate_srcset', size=[800, 600], src=f'{base_url}2020/01/edited-e1700000000123.jpg', meta=edited_meta),
        call('calculate_srcset', size=[600, 400], src=f'{base_url}2020/01/anim.gif', meta=gif_meta),
        call('calculate_srcset', size=[300, 200], src=f'{base_url}2020/01/anim-300x200.gif', meta=gif_meta),
        call('calculate_sizes', size=[400, 300]),
        call('calculate_sizes', size=[0, 300]),
        call('calculate_sizes', size='medium', meta=sized_meta),
        call('calculate_sizes', size='full', meta=sized_meta),
        call('calculate_sizes', size='unknown', meta=sized_meta),
        call('calculate_sizes', size='large', id=777001),
        call('add_srcset_and_sizes',
             image=f'<img src="{base_url}2020/01/sized-1024x768.jpg" width="1024" height="768" alt="">',
             meta=sized_meta, id=777001),
        call('add_srcset_and_sizes',
             image=f'<img src="{base_url}2020/01/sized-300x225.jpg?ver=1" alt="">',
             meta=sized_meta, id=777001),
        call('add_srcset_and_sizes',
             image=f'<img src="{base_url}2020/01/sized-300x225.jpg" sizes="50vw" alt="">',
             meta=sized_meta, id=777001),
        call('add_srcset_and_sizes',
             image=f'<img src="{base_url}2020/01/edited.jpg" width="800" height="600" alt="">',
             meta=edited_meta, id=777002),
        call('src_get_dimensions', src=f'{base_url}2020/01/sized.jpg', meta=sized_meta),
        call('src_get_dimensions', src=f'{base_url}2020/01/sized-300x225.jpg', meta=sized_meta),
        call('src_get_dimensions', src=f'{base_url}2020/01/other.jpg', meta=sized_meta),
        call('file_matches_meta', location=f'{base_url}2020/01/sized.jpg?ver=2', meta=sized_meta),
        call('file_matches_meta', location=f'{base_url}2020/01/sized-768x576.jpg', meta=sized_meta),
        call('file_matches_meta', location=f'{base_url}2020/01/edited.jpg', meta=edited_meta),
        call('file_matches_meta', location=f'{base_url}2020/01/unrelated.jpg', meta=sized_meta),
        call('file_matches_meta', location='a.jpg', meta={'file': 'a.j'}),
        call('size_from_meta', size_name='full', meta=sized_meta),
        call('size_from_meta', size_name='medium', meta=sized_meta),
        call('size_from_meta', size_name='missing', meta=sized_meta),
        call('relative_path', file='2020/01/sized.jpg'),
        call('relative_path', file='sized.jpg'),
        call('relative_path', file='/var/www/wp-content/uploads/2020/01/sized.jpg'),
        call('relative_path', file='wp-content/uploads/legacy.jpg'),
        call('matches_ratio', w1=1600, h1=1200, w2=300, h2=225),
        call('matches_ratio', w1=1200, h1=800, w2=1024, h2=683),
        call('matches_ratio', w1=1600, h1=1200, w2=150, h2=150),
        call('hwstring', width=800, height=600),
        call('hwstring', width=800, height=0),
        call('hwstring', width=0, height=600),
        call('hwstring', width=0, height=0),
    ]
    out.append(helpers)

    # image_make_intermediate_size differential checks.
    from image_edit_check import png_bytes
    png_400x300 = png_bytes(400, 300).hex()
    out.append([
        call('make_intermediate_size', png_hex=png_400x300, filename='sample.png', width=200, height=200, crop=False),
        call('make_intermediate_size', png_hex=png_400x300, filename='sample.png', width=150, height=150, crop=True),
        call('make_intermediate_size', png_hex=png_400x300, filename='sample.png', width=120, height=100, crop=['left', 'top']),
        call('make_intermediate_size', png_hex=png_400x300, filename='sample.png', width=120, height=100, crop=['right', 'bottom']),
        call('make_intermediate_size', png_hex=png_400x300, filename='sample.png', width=0, height=0, crop=False),
        call('make_intermediate_size', png_hex=png_400x300, filename='sample.png', width=800, height=600, crop=False),
        call('make_intermediate_size', png_hex='', filename='missing.png', width=150, height=150, crop=True),
    ])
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
