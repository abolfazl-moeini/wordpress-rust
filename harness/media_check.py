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

    # add_image_size, has_image_size, remove_image_size, set_post_thumbnail_size.
    out.append([
        seed_step,
        call('has_image_size', name='1536x1536'),
        call('has_image_size', name='2048x2048'),
        call('has_image_size', name='thumbnail'),
        call('has_image_size', name='custom-card'),
        call('has_image_size', name='post-thumbnail'),
        call('add_image_size', name='custom-card', width=400, height=300, crop=True),
        call('has_image_size', name='custom-card'),
        call('set_post_thumbnail_size', width=640, height=360, crop=True),
        call('has_image_size', name='post-thumbnail'),
        call('attachment_image_src', id=777001, size='custom-card'),
        call('attachment_image_src', id=777001, size='post-thumbnail'),
        call('remove_image_size', name='custom-card'),
        call('remove_image_size', name='custom-card'),
        call('has_image_size', name='custom-card'),
        call('remove_image_size', name='1536x1536'),
        call('has_image_size', name='1536x1536'),
        call('remove_image_size', name='1536x1536'),
        call('add_image_size', name='1536x1536', width=1536, height=1536, crop=False),
        call('has_image_size', name='1536x1536'),
        call('remove_image_size', name='never-existed'),
    ])

    # get_image_tag differential checks.
    out.append([
        seed_step,
        call('get_image_tag', id=777001, alt='Hero "alt"', title='Hero Title', align='left', size='medium'),
        call('get_image_tag', id=777001, alt='No title', title='', align='none', size='large'),
        call('get_image_tag', id=777001, alt='Zero title', title='0', align='center', size='thumbnail'),
        call('get_image_tag', id=777001, alt='Array size', title='Sized', align='right', size=[200, 150]),
        call('get_image_tag', id=777003, alt='Doc', title='Doc', align='none', size='medium'),
        call('get_image_tag', id=999999, alt='Missing', title='Gone', align='none', size='medium'),
    ])

    # attachment_url_to_postid differential checks (temporary postmeta rows, cleaned up).
    out.append([
        call(
            'attachment_url_to_postid_probe',
            rows=[
                {'post_id': 999881, 'file': '2026/11/probe-photo.jpg'},
                {'post_id': 999882, 'file': '2026/11/CasePhoto.jpg'},
                {'post_id': 999883, 'file': '2026/11/casephoto.jpg'},
            ],
            urls=[
                f'{base_url}2026/11/probe-photo.jpg',
                f'https://example.org/wp-content/uploads/2026/11/probe-photo.jpg',
                '2026/11/probe-photo.jpg',
                f'{base_url}2026/11/casephoto.jpg',
                f'{base_url}2026/11/CasePhoto.jpg',
                f'{base_url}2026/11/does-not-exist.jpg',
                '',
            ],
        ),
    ])

    # wp_expand_dimensions differential checks.
    out.append([
        call('expand_dimensions', ew=200, eh=100, mw=400, mh=300),
        call('expand_dimensions', ew=100, eh=200, mw=400, mh=300),
        call('expand_dimensions', ew=16, eh=9, mw=640, mh=0),
        call('expand_dimensions', ew=16, eh=9, mw=0, mh=360),
        call('expand_dimensions', ew=3, eh=2, mw=100, mh=100),
        call('expand_dimensions', ew=0, eh=100, mw=400, mh=300),
    ])

    # Image format & metadata helpers: wp_get_webp_info, wp_get_avif_info,
    # wp_getimagesize, file_is_valid_image, file_is_displayable_image,
    # wp_exif_frac2dec, wp_exif_date2ts, wp_get_image_alttext, wp_read_image_metadata.
    import base64
    import struct
    from media_upload_check import with_exif, with_iptc, _jpeg_segment

    gd_samples = json.loads(subprocess.check_output([
        'php', '-r',
        '$im = imagecreatetruecolor(40, 30);'
        'ob_start(); imagejpeg($im); $j = ob_get_clean();'
        'ob_start(); imagegif($im); $g = ob_get_clean();'
        'ob_start(); imagewebp($im); $w = ob_get_clean();'
        'echo json_encode(["jpeg" => base64_encode($j), "gif" => base64_encode($g), "webp" => base64_encode($w)]);',
    ], text=True, env={k: v for k, v in os.environ.items() if k != 'PHP_INI_SCAN_DIR'}))
    png_hex = png_bytes(40, 30).hex()
    jpeg_raw = base64.b64decode(gd_samples['jpeg'])
    gif_raw = base64.b64decode(gd_samples['gif'])
    webp_lossy_raw = base64.b64decode(gd_samples['webp'])

    # Synthetic lossless VP8L (48x32) and animated-alpha VP8X (120x80), >= 40 bytes.
    w_bits = (48 - 1) & 0x3FFF
    h_bits = (32 - 1) & 0x3FFF
    vp8l_bits = w_bits | (h_bits << 14)
    vp8l_payload = b'\x2f' + struct.pack('<I', vp8l_bits) + b'\x00' * 20
    webp_lossless = b'RIFF' + struct.pack('<I', 4 + 8 + len(vp8l_payload)) + b'WEBPVP8L' + struct.pack('<I', len(vp8l_payload)) + vp8l_payload
    vp8x_payload = b'\x10\x00\x00\x00' + struct.pack('<I', 120 - 1)[:3] + struct.pack('<I', 80 - 1)[:3] + b'\x00' * 16
    webp_vp8x = b'RIFF' + struct.pack('<I', 4 + 8 + len(vp8x_payload)) + b'WEBPVP8X' + struct.pack('<I', len(vp8x_payload)) + vp8x_payload
    webp_short = b'RIFF' + struct.pack('<I', 16) + b'WEBPVP8 ' + struct.pack('<I', 4) + b'\x00' * 4

    # Minimal 24-bit 12x8 BMP.
    bmp_dib = struct.pack('<IiiHHIIiiII', 40, 12, 8, 1, 24, 0, 12 * 3 * 8, 2835, 2835, 0, 0)
    bmp_pixels = b'\x00' * (12 * 3 * 8)
    bmp_raw = b'BM' + struct.pack('<IHHI', 14 + len(bmp_dib) + len(bmp_pixels), 0, 0, 14 + len(bmp_dib)) + bmp_dib + bmp_pixels

    # Synthetic AVIF fixtures (8-bit pixi, 10-bit av1C + alpha, 12-bit mono av1C, invalid).
    def _iso_box(kind, body):
        return struct.pack('>I', 8 + len(body)) + kind + body

    def _iso_fullbox(kind, version, flags, body):
        return _iso_box(kind, struct.pack('>I', (version << 24) | flags) + body)

    def _make_avif(w, h, alpha=False, av1c_b2=None):
        ftyp = _iso_box(b'ftyp', b'avif\x00\x00\x00\x00avifmif1')
        pitm = _iso_fullbox(b'pitm', 0, 0, struct.pack('>H', 1))
        ispe = _iso_fullbox(b'ispe', 0, 0, struct.pack('>II', w, h))
        if av1c_b2 is None:
            chan = _iso_fullbox(b'pixi', 0, 0, bytes([3, 8, 8, 8]))
        else:
            chan = _iso_box(b'av1C', bytes([0x81, 0x00, av1c_b2, 0x00]))
        ipco_body = ispe + chan
        if alpha:
            ipco_body += _iso_fullbox(b'auxC', 0, 0, b'urn:mpeg:mpegB:cicp:systems:auxiliary:alpha\x00')
        ipco = _iso_box(b'ipco', ipco_body)
        ipma = _iso_fullbox(b'ipma', 0, 0, struct.pack('>IHBBB', 1, 1, 2, 1, 2))
        iprp = _iso_box(b'iprp', ipco + ipma)
        meta = _iso_fullbox(b'meta', 0, 0, pitm + iprp)
        return ftyp + meta

    avif_8bit = _make_avif(320, 240)
    avif_10bit_alpha = _make_avif(640, 480, alpha=True, av1c_b2=0x40)
    avif_12bit_mono = _make_avif(100, 50, alpha=False, av1c_b2=0x70)
    # Tiled AVIF where primary item 1 has ispe and tile item 2 has pixi via iref/dimg.
    avif_tiled = (
        _iso_box(b'ftyp', b'avif\x00\x00\x00\x00avifmif1')
        + _iso_fullbox(
            b'meta',
            0,
            0,
            _iso_fullbox(b'pitm', 0, 0, struct.pack('>H', 1))
            + _iso_box(
                b'iprp',
                _iso_box(
                    b'ipco',
                    _iso_fullbox(b'ispe', 0, 0, struct.pack('>II', 512, 256))
                    + _iso_fullbox(b'pixi', 0, 0, bytes([3, 10, 10, 10])),
                )
                + _iso_fullbox(b'ipma', 0, 0, struct.pack('>IHBBHBB', 2, 1, 1, 1, 2, 1, 2)),
            )
            + _iso_fullbox(
                b'iref',
                0,
                0,
                _iso_box(b'dimg', struct.pack('>HHH', 1, 1, 2)),
            ),
        )
    )
    avif_bad = _iso_box(b'ftyp', b'avif\x00\x00\x00\x00avifmif1')

    # JPEG with EXIF + XMP AltTextAccessibility (exact en_US, short en, x-default, malformed).
    xmp_en_us = (
        b'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
        b'<rdf:Description xmlns:Iptc4xmpCore="http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/">'
        b'<Iptc4xmpCore:AltTextAccessibility><rdf:Alt>'
        b'<rdf:li xml:lang="x-default">Default alt</rdf:li>'
        b'<rdf:li xml:lang="en">Short English alt</rdf:li>'
        b'<rdf:li xml:lang="en_US">Exact US alt</rdf:li>'
        b'</rdf:Alt></Iptc4xmpCore:AltTextAccessibility>'
        b'</rdf:Description></rdf:RDF></x:xmpmeta>'
    )
    xmp_short_en = (
        b'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
        b'<rdf:Description xmlns:Iptc4xmpCore="http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/">'
        b'<Iptc4xmpCore:AltTextAccessibility><rdf:Alt>'
        b'<rdf:li xml:lang="x-default">Default alt</rdf:li>'
        b'<rdf:li xml:lang="en">Short English alt</rdf:li>'
        b'</rdf:Alt></Iptc4xmpCore:AltTextAccessibility>'
        b'</rdf:Description></rdf:RDF></x:xmpmeta>'
    )
    xmp_default_only = (
        b'<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
        b'<rdf:Description xmlns:Iptc4xmpCore="http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/">'
        b'<Iptc4xmpCore:AltTextAccessibility><rdf:Alt>'
        b'<rdf:li xml:lang="x-default">Fallback alt text</rdf:li>'
        b'</rdf:Alt></Iptc4xmpCore:AltTextAccessibility>'
        b'</rdf:Description></rdf:RDF></x:xmpmeta>'
    )
    xmp_malformed = b'<x:xmpmeta><broken></x:xmpmeta>'

    def _with_xmp(jpeg, xmp):
        return jpeg[:2] + _jpeg_segment(0xE1, b'http://ns.adobe.com/xap/1.0/\x00' + xmp) + jpeg[2:]

    exif_jpeg = with_exif(
        jpeg_raw,
        [(0x010E, 2, 'Alpine ridge'), (0x0110, 2, 'Rangefinder 50'), (0x013B, 2, 'Ada'), (0x0112, 3, 6)],
        [(0x829A, 5, (1, 250)), (0x829D, 5, (28, 10)), (0x8827, 3, 400),
         (0x9004, 2, '2024:06:15 08:30:00'), (0x920A, 5, (50, 1))],
    )
    exif_with_xmp = _with_xmp(exif_jpeg, xmp_en_us)
    iptc_jpeg = with_iptc(jpeg_raw, [(105, 'IPTC Headline'), (120, 'IPTC Caption'), (110, 'IPTC Credit'), (116, 'Copyright 2026'), (25, 'mountain'), (25, 'sunrise')])
    plain_text_hex = b'not an image file at all'.hex()

    out.append([
        call('webp_info', hex=webp_lossy_raw.hex()),
        call('webp_info', hex=webp_lossless.hex()),
        call('webp_info', hex=webp_vp8x.hex()),
        call('webp_info', hex=webp_short.hex()),
        call('webp_info', hex=png_hex),
        call('webp_info', missing=True),
        call('avif_info', hex=avif_8bit.hex()),
        call('avif_info', hex=avif_10bit_alpha.hex()),
        call('avif_info', hex=avif_12bit_mono.hex()),
        call('avif_info', hex=avif_tiled.hex()),
        call('avif_info', hex=avif_bad.hex()),
        call('avif_info', hex=png_hex),
        call('avif_info', missing=True),
        call('getimagesize', hex=png_hex),
        call('getimagesize', hex=jpeg_raw.hex()),
        call('getimagesize', hex=gif_raw.hex()),
        call('getimagesize', hex=webp_lossy_raw.hex()),
        call('getimagesize', hex=webp_lossless.hex()),
        call('getimagesize', hex=webp_vp8x.hex()),
        call('getimagesize', hex=bmp_raw.hex()),
        call('getimagesize', hex=avif_8bit.hex()),
        call('getimagesize', hex=plain_text_hex),
        call('getimagesize', missing=True),
        call('file_is_valid_image', hex=png_hex),
        call('file_is_valid_image', hex=jpeg_raw.hex()),
        call('file_is_valid_image', hex=webp_lossy_raw.hex()),
        call('file_is_valid_image', hex=avif_8bit.hex()),
        call('file_is_valid_image', hex=bmp_raw.hex()),
        call('file_is_valid_image', hex=plain_text_hex),
        call('file_is_valid_image', missing=True),
        call('file_is_displayable_image', hex=png_hex),
        call('file_is_displayable_image', hex=jpeg_raw.hex()),
        call('file_is_displayable_image', hex=gif_raw.hex()),
        call('file_is_displayable_image', hex=webp_lossy_raw.hex()),
        call('file_is_displayable_image', hex=avif_8bit.hex()),
        call('file_is_displayable_image', hex=bmp_raw.hex()),
        call('file_is_displayable_image', hex=plain_text_hex),
        call('file_is_displayable_image', missing=True),
        call('exif_frac2dec', value='1/4'),
        call('exif_frac2dec', value='28/10'),
        call('exif_frac2dec', value='100/25'),
        call('exif_frac2dec', value='50/0'),
        call('exif_frac2dec', value='0/5'),
        call('exif_frac2dec', value='42'),
        call('exif_frac2dec', value='3.5'),
        call('exif_frac2dec', value='1/2/3'),
        call('exif_frac2dec', value='abc/2'),
        call('exif_frac2dec', value=12),
        call('exif_frac2dec', value=True),
        call('exif_frac2dec', value=None),
        call('exif_date2ts', value='2024:06:15 08:30:00'),
        call('exif_date2ts', value='1970:01:01 00:00:00'),
        call('exif_date2ts', value='2024:02:29 12:00:00'),
        call('exif_date2ts', value='2023:02:29 12:00:00'),
        call('exif_date2ts', value='2023:13:01 00:00:00'),
        call('exif_date2ts', value='not-a-date'),
        call('image_alttext', hex=exif_with_xmp.hex()),
        call('image_alttext', hex=_with_xmp(jpeg_raw, xmp_short_en).hex()),
        call('image_alttext', hex=_with_xmp(jpeg_raw, xmp_default_only).hex()),
        call('image_alttext', hex=_with_xmp(jpeg_raw, xmp_malformed).hex()),
        call('image_alttext', hex=jpeg_raw.hex()),
        call('image_alttext', missing=True),
        call('read_image_metadata', hex=exif_with_xmp.hex()),
        call('read_image_metadata', hex=iptc_jpeg.hex()),
        call('read_image_metadata', hex=png_hex),
        call('read_image_metadata', hex=avif_8bit.hex()),
        call('read_image_metadata', hex=plain_text_hex),
        call('read_image_metadata', missing=True),
        # wp_get_image_encode_quality, wp_get_image_editor_output_format.
        call('image_encode_quality', mime='image/jpeg'),
        call('image_encode_quality', mime='image/webp'),
        call('image_encode_quality', mime='image/png'),
        call('image_encode_quality', mime='image/jpeg', default_quality=75),
        call('image_encode_quality', mime='image/jpeg', default_quality=0),
        call('image_encode_quality', mime='image/webp', default_quality=100),
        call('image_editor_output_format', filename='/tmp/photo.heic', mime='image/heic'),
        call('image_editor_output_format', filename='/tmp/photo.jpg', mime='image/jpeg'),
        # WP_Image_Editor base/helper methods on PNG, JPEG, and WebP images.
        call('image_editor_probe', hex=png_hex, ext='.png', ops=[
            {'op': 'test'},
            {'op': 'get_size'},
            {'op': 'get_suffix'},
            {'op': 'get_default_quality', 'mime': 'image/jpeg'},
            {'op': 'get_default_quality', 'mime': 'image/webp'},
            {'op': 'get_default_quality', 'mime': 'image/png'},
            {'op': 'get_quality'},
            {'op': 'set_quality', 'quality': 0},
            {'op': 'get_quality'},
            {'op': 'set_quality', 'quality': 90},
            {'op': 'get_quality'},
            {'op': 'set_quality', 'quality': 101},
            {'op': 'set_quality', 'quality': -5},
            {'op': 'set_quality', 'quality': None},
            {'op': 'get_quality'},
            {'op': 'get_extension', 'mime': 'image/jpeg'},
            {'op': 'get_extension', 'mime': 'image/png'},
            {'op': 'get_extension', 'mime': 'image/gif'},
            {'op': 'get_extension', 'mime': 'image/webp'},
            {'op': 'get_extension', 'mime': ''},
            {'op': 'get_extension', 'mime': None},
            {'op': 'get_extension', 'mime': 'image/x-nonexistent'},
            {'op': 'get_mime_type', 'ext': 'jpg'},
            {'op': 'get_mime_type', 'ext': 'jpeg'},
            {'op': 'get_mime_type', 'ext': 'PNG'},
            {'op': 'get_mime_type', 'ext': 'webp'},
            {'op': 'get_mime_type', 'ext': ''},
            {'op': 'get_mime_type', 'ext': None},
            {'op': 'get_mime_type', 'ext': 'nonexistentext'},
            {'op': 'get_output_format', 'filename': None, 'mime': None},
            {'op': 'get_output_format', 'filename': '/tmp/out.jpg', 'mime': None},
            {'op': 'get_output_format', 'filename': '/tmp/out.webp', 'mime': None},
            {'op': 'get_quality'},
            {'op': 'get_output_format', 'filename': '/tmp/out.heic', 'mime': None},
            {'op': 'get_quality'},
            {'op': 'get_output_format', 'filename': '/tmp/out.unknown', 'mime': None},
            {'op': 'get_output_format', 'filename': '/tmp/out.png', 'mime': 'image/jpeg'},
            {'op': 'get_output_format', 'filename': None, 'mime': 'image/png'},
            {'op': 'get_quality'},
            {'op': 'update_size', 'width': 320, 'height': 240},
            {'op': 'get_size'},
            {'op': 'get_suffix'},
            {'op': 'generate_filename', 'suffix': None, 'ext': None},
            {'op': 'generate_filename', 'suffix': '', 'ext': 'jpg'},
            {'op': 'generate_filename', 'suffix': 'scaled', 'ext': 'WEBP'},
            {'op': 'update_size', 'width': None, 'height': None},
            {'op': 'get_size'},
            {'op': 'get_suffix'},
        ]),
        call('image_editor_probe', hex=jpeg_raw.hex(), ext='.jpg', tag='jpeg-quality', ops=[
            {'op': 'get_quality'},
            {'op': 'get_output_format', 'filename': None, 'mime': 'image/webp'},
            {'op': 'get_quality'},
            {'op': 'get_output_format', 'filename': None, 'mime': None},
            {'op': 'get_quality'},
        ]),
        # WP_Image_Editor_GD / WP_Image_Editor_Imagick / WP_Image_Editor::make_image:
        # supports_mime_type, resize, crop, rotate, flip, make_subsize, multi_resize, save (with nested dir + conversion), stream.
        call('image_editor_probe', hex=png_bytes(80, 60).hex(), ext='.png', tag='ops-save-stream', ops=[
            {'op': 'supports_mime_type', 'mime': 'image/jpeg'},
            {'op': 'supports_mime_type', 'mime': 'image/png'},
            {'op': 'supports_mime_type', 'mime': 'image/gif'},
            {'op': 'supports_mime_type', 'mime': 'image/webp'},
            {'op': 'supports_mime_type', 'mime': 'application/x-not-an-image'},
            {'op': 'make_subsize', 'width': 40, 'height': 30, 'crop': False},
            {'op': 'make_subsize', 'width': 200, 'height': 200, 'crop': False},
            {'op': 'multi_resize', 'sizes': {
                'thumb': {'width': 30, 'height': 30, 'crop': True},
                'half': {'width': 40, 'height': 0, 'crop': False},
                'too_big': {'width': 400, 'height': 400, 'crop': False},
            }},
            {'op': 'rotate', 'angle': 90},
            {'op': 'flip', 'horz': True, 'vert': False},
            {'op': 'crop', 'src_x': 10, 'src_y': 10, 'src_w': 40, 'src_h': 50, 'src_abs': False},
            {'op': 'crop', 'src_x': 5, 'src_y': 5, 'src_w': 35, 'src_h': 45, 'dst_w': 20, 'dst_h': 24, 'src_abs': True},
            {'op': 'resize', 'width': 10, 'height': 12, 'crop': False},
            {'op': 'resize', 'width': 10, 'height': 12, 'crop': False},
            {'op': 'stream', 'mime': None},
            {'op': 'stream', 'mime': 'image/jpeg'},
            {'op': 'stream', 'mime': 'image/webp'},
            {'op': 'stream', 'mime': 'image/x-nonexistent'},
            {'op': 'save', 'dest': None, 'mime': None},
            {'op': 'save', 'dest': '<TMP>/nested/sub/converted.png', 'mime': 'image/jpeg'},
        ]),
        call(
            'image_to_edit_probe',
            tag='helpers',
            files={
                'photo.png': png_hex,
                'photo-20x15.png': png_bytes(20, 15).hex(),
                'photo-10x10.png': png_bytes(10, 10).hex(),
                'sample.jpg': jpeg_raw.hex(),
                'sample.gif': gif_raw.hex(),
                'sample.webp': webp_lossy_raw.hex(),
            },
            attachments=[
                {
                    'id': 9101,
                    'file': '<TMP>/photo.png',
                    'mime': 'image/png',
                    'meta': {
                        'width': 40,
                        'height': 30,
                        'file': '<TMP>/photo.png',
                        'sizes': {
                            'thumbnail': {'file': 'photo-10x10.png', 'width': 10, 'height': 10, 'mime-type': 'image/png'},
                            'medium': {'file': 'photo-20x15.png', 'width': 20, 'height': 15, 'mime-type': 'image/png'},
                        },
                    },
                },
                {'id': 9102, 'file': '<TMP>/sample.jpg', 'mime': 'image/jpeg'},
                {'id': 9103, 'file': '<TMP>/sample.gif', 'mime': 'image/gif'},
                {'id': 9104, 'file': '<TMP>/sample.webp', 'mime': 'image/webp'},
                {'id': 9105, 'file': '2026/11/missing-edit-test.jpg', 'mime': 'image/jpeg'},
                {'id': 9106, 'post_type': 'post'},
            ],
            ops=[
                # _load_image_to_edit_path: full, named sizes, array sizes, missing size, missing file URL fallback, non-attachment
                {'op': '_load_image_to_edit_path', 'id': 9101, 'size': 'full'},
                {'op': '_load_image_to_edit_path', 'id': 9101, 'size': 'thumbnail'},
                {'op': '_load_image_to_edit_path', 'id': 9101, 'size': 'medium'},
                {'op': '_load_image_to_edit_path', 'id': 9101, 'size': 'nonexistent'},
                {'op': '_load_image_to_edit_path', 'id': 9101, 'size': [20, 15]},
                {'op': '_load_image_to_edit_path', 'id': 9101, 'size': [100, 100]},
                {'op': '_load_image_to_edit_path', 'id': 9105, 'size': 'full'},
                {'op': '_load_image_to_edit_path', 'id': 9106, 'size': 'full'},
                {'op': '_load_image_to_edit_path', 'id': 999999, 'size': 'full'},
                # load_image_to_edit: PNG (full + intermediate), JPEG, GIF, WebP, wrong mime, unsupported mime, missing
                {'op': 'load_image_to_edit', 'id': 9101, 'mime': 'image/png', 'size': 'full'},
                {'op': 'load_image_to_edit', 'id': 9101, 'mime': 'image/png', 'size': 'medium'},
                {'op': 'load_image_to_edit', 'id': 9101, 'mime': 'image/png', 'size': [10, 10]},
                {'op': 'load_image_to_edit', 'id': 9102, 'mime': 'image/jpeg', 'size': 'full'},
                {'op': 'load_image_to_edit', 'id': 9103, 'mime': 'image/gif', 'size': 'full'},
                {'op': 'load_image_to_edit', 'id': 9104, 'mime': 'image/webp', 'size': 'full'},
                {'op': 'load_image_to_edit', 'id': 9101, 'mime': 'image/jpeg', 'size': 'full'},
                {'op': 'load_image_to_edit', 'id': 9101, 'mime': 'image/bmp', 'size': 'full'},
                {'op': 'load_image_to_edit', 'id': 9101, 'mime': '', 'size': 'full'},
                {'op': 'load_image_to_edit', 'id': 999999, 'mime': 'image/png', 'size': 'full'},
                # _copy_image_file: first copy, second unique copy, missing file, non-existent attachment
                {'op': '_copy_image_file', 'id': 9101},
                {'op': '_copy_image_file', 'id': 9101},
                {'op': '_copy_image_file', 'id': 9105},
                {'op': '_copy_image_file', 'id': 999999},
            ],
        ),
        call(
            'media_helpers_probe',
            tag='helpers',
            taxonomies=[
                {'name': 'wprs_tax_all', 'objects': ['attachment']},
                {'name': 'wprs_tax_img', 'objects': ['attachment:image']},
                {'name': 'wprs_tax_jpeg', 'objects': ['attachment:jpeg']},
                {'name': 'wprs_tax_mime', 'objects': ['attachment:image/jpeg']},
                {'name': 'wprs_tax_ext', 'objects': ['attachment:jpg']},
                {'name': 'wprs_tax_multi', 'objects': ['attachment:image', 'attachment:jpg']},
            ],
            attachments=[
                {'id': 9151, 'file': '2020/01/photo.jpg', 'mime': 'image/jpeg'},
                {'id': 9152, 'file': '2020/01/song.mp3', 'mime': 'audio/mpeg'},
                {'id': 9153, 'file': 'noext', 'mime': 'image/png'},
                {'id': 9154, 'file': '', 'mime': ''},
            ],
            parent_id=9200,
            children=[
                {'id': 9201, 'post_type': 'attachment', 'mime': 'image/jpeg', 'menu_order': 2},
                {'id': 9202, 'post_type': 'attachment', 'mime': 'image/jpeg', 'menu_order': 1},
                {'id': 9203, 'post_type': 'attachment', 'mime': 'audio/mpeg', 'menu_order': 0},
                {'id': 9204, 'post_type': 'attachment', 'mime': 'application/pdf', 'menu_order': 3},
                {'id': 9205, 'post_type': 'post', 'mime': '', 'menu_order': 0},
            ],
            ops=[
                {'op': 'wp_get_audio_extensions'},
                {'op': 'wp_get_video_extensions'},
                {'op': 'wp_max_upload_size'},
                {'op': 'wp_get_attachment_id3_keys', 'id': 9152, 'context': 'display'},
                {'op': 'wp_get_attachment_id3_keys', 'id': 9152, 'context': 'edit'},
                {'op': 'wp_get_attachment_id3_keys', 'id': 9152, 'context': 'js'},
                {'op': 'wp_get_attachment_id3_keys', 'id': 9152, 'context': 'other'},
                {'op': 'get_attachment_taxonomies', 'id': 9151},
                {'op': 'get_attachment_taxonomies', 'id': 9152},
                {'op': 'get_attachment_taxonomies', 'id': 9153},
                {'op': 'get_attachment_taxonomies', 'id': 9154},
                {'op': 'get_attachment_taxonomies', 'id': 999999},
                {'op': 'get_attachment_taxonomies', 'id': 0},
                {'op': 'get_attachment_taxonomies', 'array': {'ID': 9151, 'post_mime_type': 'image/jpeg'}},
                {'op': 'get_attached_media', 'type': 'image', 'post': 9200},
                {'op': 'get_attached_media', 'type': 'image/jpeg', 'post': 9200},
                {'op': 'get_attached_media', 'type': 'audio', 'post': 9200},
                {'op': 'get_attached_media', 'type': '', 'post': 9200},
                {'op': 'get_attached_media', 'type': 'video', 'post': 9200},
                {'op': 'get_attached_media', 'type': 'image', 'post': 999999},
                {'op': 'get_attached_media', 'type': 'image', 'post': 0},
            ],
        ),
        call(
            'adjacent_image_links_probe',
            tag='adj-links',
            parent_id=9300,
            children=[
                {
                    'id': 9301,
                    'post_type': 'attachment',
                    'title': 'First Photo',
                    'mime': 'image/jpeg',
                    'menu_order': 1,
                    'file': '2020/01/first.jpg',
                    'meta': {
                        'width': 400,
                        'height': 300,
                        'file': '2020/01/first.jpg',
                        'sizes': {
                            'thumbnail': {
                                'file': 'first-150x150.jpg',
                                'width': 150,
                                'height': 150,
                                'mime-type': 'image/jpeg',
                            },
                            'medium': {
                                'file': 'first-300x225.jpg',
                                'width': 300,
                                'height': 225,
                                'mime-type': 'image/jpeg',
                            },
                        },
                    },
                },
                {
                    'id': 9302,
                    'post_type': 'attachment',
                    'title': 'Second Photo',
                    'mime': 'image/jpeg',
                    'menu_order': 2,
                    'file': '2020/01/second.jpg',
                    'meta': {
                        'width': 600,
                        'height': 400,
                        'file': '2020/01/second.jpg',
                        'sizes': {
                            'thumbnail': {
                                'file': 'second-150x150.jpg',
                                'width': 150,
                                'height': 150,
                                'mime-type': 'image/jpeg',
                            },
                        },
                    },
                },
                {
                    'id': 9303,
                    'post_type': 'attachment',
                    'title': '',
                    'mime': 'image/png',
                    'menu_order': 2,
                    'file': '2020/01/third-no-title.png',
                },
                {
                    'id': 9304,
                    'post_type': 'attachment',
                    'title': 'Audio Track',
                    'mime': 'audio/mpeg',
                    'menu_order': 0,
                    'file': '2020/01/track.mp3',
                },
                {
                    'id': 9305,
                    'post_type': 'post',
                    'title': 'Child Post',
                    'mime': '',
                    'menu_order': 0,
                },
            ],
            ops=[
                # First image: no previous, next is 9302
                {'op': 'get_previous_image_link', 'current': 9301},
                {'op': 'previous_image_link', 'current': 9301},
                {'op': 'get_next_image_link', 'current': 9301},
                {'op': 'next_image_link', 'current': 9301},
                # Middle image: previous is 9301, next is 9303
                {'op': 'get_previous_image_link', 'current': 9302},
                {'op': 'get_previous_image_link', 'current': 9302, 'size': 'medium'},
                {'op': 'get_previous_image_link', 'current': 9302, 'size': [120, 80]},
                {'op': 'get_previous_image_link', 'current': 9302, 'size': 'thumbnail', 'text': 'Prev Photo'},
                {'op': 'get_previous_image_link', 'current': 9302, 'size': 'none', 'text': False},
                {'op': 'previous_image_link', 'current': 9302, 'size': 'thumbnail', 'text': 'Go Back'},
                {'op': 'get_next_image_link', 'current': 9302},
                {'op': 'get_next_image_link', 'current': 9302, 'size': 'none', 'text': ''},
                {'op': 'next_image_link', 'current': 9302, 'size': 'thumbnail', 'text': 'Forward'},
                # Last image: previous is 9302, no next
                {'op': 'get_adjacent_image_link', 'current': 9303, 'prev': True},
                {'op': 'adjacent_image_link', 'current': 9303, 'prev': True, 'size': 'thumbnail', 'text': 'Earlier'},
                {'op': 'get_adjacent_image_link', 'current': 9303, 'prev': False},
                {'op': 'adjacent_image_link', 'current': 9303, 'prev': False},
                # Non-image attachment (9304): PHP foreach ends at last index (2), prev -> 1 (9302), next -> empty
                {'op': 'get_adjacent_image_link', 'current': 9304, 'prev': True},
                {'op': 'get_adjacent_image_link', 'current': 9304, 'prev': False},
            ],
        ),
        call(
            'media_embedded_probe',
            tag='embedded',
            ops=[
                {
                    'content': '<p>Hello</p><audio src="a.mp3"></audio><video controls><source src="b.mp4" /></video><embed src="c.swf" /><iframe src="https://example.com">fallback</iframe><object data="d.pdf"></object><img src="e.jpg" />',
                    'types': None,
                },
                {
                    'content': '<audio src="a.mp3"></audio><video src="b.mp4"></video><iframe src="c"></iframe>',
                    'types': 'video',
                },
                {
                    'content': '<audio src="a.mp3"></audio><video src="b.mp4"></video><iframe src="c"></iframe>',
                    'types': ['iframe', 'audio'],
                },
                {
                    'content': '<audio src="a.mp3"></audio><embed src="x.swf"/>',
                    'types': [],
                },
                {
                    'content': '<audio src="unclosed"><IFRAME src="upper"></IFRAME><iframe src="ok">\nline2\n</iframe><img src="x.jpg" />',
                    'types': None,
                },
                {
                    'content': '<audio src="a.mp3"></audio><img src="x.jpg" />',
                    'types': ['unknown'],
                },
                {
                    'content': '<audio foo>bar /><video>ok</video>',
                    'types': None,
                },
                {
                    'content': '<p>Plain text only</p>',
                    'types': None,
                },
            ],
        ),
        call(
            'post_galleries_probe',
            attachments=[
                {
                    'id': 9271,
                    'parent': 9281,
                    'title': 'Gal One',
                    'file': '2020/01/gal1.jpg',
                    'menu_order': 1,
                    'meta': {
                        'width': 800,
                        'height': 600,
                        'file': '2020/01/gal1.jpg',
                        'sizes': {
                            'thumbnail': {
                                'file': 'gal1-150x150.jpg',
                                'width': 150,
                                'height': 150,
                                'mime-type': 'image/jpeg',
                            }
                        },
                    },
                },
                {
                    'id': 9272,
                    'parent': 9281,
                    'title': 'Gal Two',
                    'file': '2020/01/gal2.jpg',
                    'menu_order': 2,
                    'meta': {
                        'width': 640,
                        'height': 480,
                        'file': '2020/01/gal2.jpg',
                        'sizes': {
                            'thumbnail': {
                                'file': 'gal2-150x150.jpg',
                                'width': 150,
                                'height': 150,
                                'mime-type': 'image/jpeg',
                            }
                        },
                    },
                },
                {
                    'id': 9273,
                    'parent': 0,
                    'title': 'Gal Three',
                    'file': '2020/01/gal3.jpg',
                    'menu_order': 3,
                    'meta': {
                        'width': 400,
                        'height': 300,
                        'file': '2020/01/gal3.jpg',
                    },
                },
            ],
            posts=[
                {
                    'id': 9280,
                    'title': 'Shortcode Gallery Post',
                    'content': '<p>Intro</p>[gallery ids="9271,9272" columns="2" link="file"]',
                },
                {
                    'id': 9281,
                    'title': 'Implicit Parent Gallery Post',
                    'content': '[gallery]',
                },
                {
                    'id': 9282,
                    'title': 'New Block Gallery Post',
                    'content': (
                        '<!-- wp:gallery -->\n'
                        '<figure class="wp-block-gallery">'
                        '<!-- wp:image {"id":9271} -->\n'
                        '<figure class="wp-block-image"><img src="http://example.com/a.jpg" alt=""/></figure>\n'
                        '<!-- /wp:image -->'
                        '<!-- wp:image {"id":9272} -->\n'
                        '<figure class="wp-block-image"><img src="http://example.com/b.jpg" alt=""/></figure>\n'
                        '<!-- /wp:image -->'
                        '</figure>\n'
                        '<!-- /wp:gallery -->'
                    ),
                },
                {
                    'id': 9283,
                    'title': 'Old Block Gallery Post',
                    'content': (
                        '<!-- wp:gallery {"ids":[9271,9273]} -->\n'
                        '<ul class="wp-block-gallery"><li><img src="http://example.com/x.jpg"/></li></ul>\n'
                        '<!-- /wp:gallery -->\n'
                        '<!-- wp:gallery -->\n'
                        '<ul class="wp-block-gallery"><li><img src="http://example.com/old1.jpg"/><img src="http://example.com/old2.jpg"/></li></ul>\n'
                        '<!-- /wp:gallery -->'
                    ),
                },
                {
                    'id': 9284,
                    'title': 'Nested Group Gallery Post',
                    'content': (
                        '[gallery ids="9273"]\n'
                        '<!-- wp:group --><div>'
                        '<!-- wp:gallery {"ids":[9272]} -->\n'
                        '<ul class="wp-block-gallery"><li><img src="http://example.com/n.jpg"/></li></ul>\n'
                        '<!-- /wp:gallery -->'
                        '</div><!-- /wp:group -->'
                    ),
                },
                {
                    'id': 9285,
                    'title': 'No Gallery Post',
                    'content': '<p>Just a paragraph</p>',
                },
            ],
            ops=[
                {'fn': 'get_post_galleries', 'post_id': 9280, 'html': True},
                {'fn': 'get_post_galleries', 'post_id': 9280, 'html': False},
                {'fn': 'get_post_gallery', 'post_id': 9280, 'html': True},
                {'fn': 'get_post_gallery', 'post_id': 9280, 'html': False},
                {'fn': 'get_post_galleries_images', 'post_id': 9280},
                {'fn': 'get_post_gallery_images', 'post_id': 9280},
                {'fn': 'get_post_galleries', 'post_id': 9281, 'html': False},
                {'fn': 'get_post_gallery_images', 'post_id': 9281},
                {'fn': 'get_post_galleries', 'post_id': 9282, 'html': True},
                {'fn': 'get_post_galleries', 'post_id': 9282, 'html': False},
                {'fn': 'get_post_gallery_images', 'post_id': 9282},
                {'fn': 'get_post_galleries', 'post_id': 9283, 'html': True},
                {'fn': 'get_post_galleries', 'post_id': 9283, 'html': False},
                {'fn': 'get_post_galleries_images', 'post_id': 9283},
                {'fn': 'get_post_galleries', 'post_id': 9284, 'html': False},
                {'fn': 'get_post_galleries_images', 'post_id': 9284},
                {'fn': 'get_post_galleries', 'post_id': 9285, 'html': True},
                {'fn': 'get_post_gallery', 'post_id': 9285, 'html': False},
                {'fn': 'get_post_gallery_images', 'post_id': 9285},
                {'fn': 'get_post_galleries', 'post_id': 999999, 'html': True},
                {'fn': 'gallery_shortcode', 'attr': {'ids': '9271,9272', 'columns': '2', 'size': 'thumbnail', 'link': 'file'}},
                {'fn': 'gallery_shortcode', 'attr': {'ids': '9271', 'itemtag': 'div', 'icontag': 'span', 'captiontag': 'p'}},
            ],
        ),
        call(
            'media_shortcodes_probe',
            ops=[
                {'fn': 'wp_mediaelement_fallback', 'url': 'https://example.com/audio.mp3'},
                {'fn': 'wp_mediaelement_fallback', 'url': 'https://example.com/video.mp4?a=1&b=2'},
                {'fn': 'wp_mediaelement_fallback', 'url': ''},
                {
                    'fn': 'img_caption_shortcode',
                    'attr': {'id': 'attachment_42', 'align': 'aligncenter', 'width': '300', 'caption': 'A nice photo'},
                    'content': '<img src="https://example.com/p.jpg" width="300" height="200" />',
                },
                {
                    'fn': 'img_caption_shortcode',
                    'attr': {'id': 'attachment_42', 'align': 'alignleft', 'width': '200', 'class': 'extra'},
                    'content': '<img src="https://example.com/p.jpg" width="200" height="100" /> Extracted caption',
                },
                {
                    'fn': 'img_caption_shortcode',
                    'attr': {'width': '0', 'caption': 'Ignored'},
                    'content': '<img src="https://example.com/p.jpg" />',
                },
                {
                    'fn': 'img_caption_shortcode',
                    'attr': {'caption_id': 'my_cap', 'width': '150', 'caption': 'Custom ID'},
                    'content': '<img src="https://example.com/p.jpg" />',
                },
                {
                    'fn': 'wp_audio_shortcode',
                    'attr': {'src': 'https://example.com/track.mp3', 'loop': 'on', 'preload': 'metadata'},
                },
                {
                    'fn': 'wp_audio_shortcode',
                    'attr': {'src': ''},
                },
                {
                    'fn': 'wp_video_shortcode',
                    'attr': {'src': 'https://example.com/clip.mp4', 'width': '640', 'height': '360', 'poster': 'https://example.com/p.jpg'},
                },
                {
                    'fn': 'wp_video_shortcode',
                    'attr': {'src': ''},
                },
            ],
        ),
        call(
            'playlist_probe',
            posts=[
                {'id': 9290, 'title': 'Playlist Parent', 'content': ''},
            ],
            attachments=[
                {
                    'id': 9291,
                    'parent': 9290,
                    'title': 'Alpha Song',
                    'excerpt': 'Track one caption',
                    'content': 'Track one description',
                    'file': '2020/01/alpha.mp3',
                    'mime': 'audio/mpeg',
                    'menu_order': 1,
                    'thumb_id': 9295,
                    'meta': {
                        'artist': 'The Testers',
                        'album': 'Test Album',
                        'genre': 'Rock',
                        'year': '2020',
                        'length_formatted': '3:21',
                    },
                },
                {
                    'id': 9292,
                    'parent': 9290,
                    'title': 'Beta Song <Live>',
                    'excerpt': '',
                    'content': '',
                    'file': '2020/01/beta.mp3',
                    'mime': 'audio/mpeg',
                    'menu_order': 2,
                    'meta': {
                        'artist': 'Solo Artist',
                        'length_formatted': '2:05',
                    },
                },
                {
                    'id': 9293,
                    'parent': 9290,
                    'title': 'Clip One',
                    'excerpt': 'First video',
                    'content': '',
                    'file': '2020/01/clip1.mp4',
                    'mime': 'video/mp4',
                    'menu_order': 1,
                    'meta': {
                        'width': 1280,
                        'height': 720,
                        'length_formatted': '0:45',
                    },
                },
                {
                    'id': 9294,
                    'parent': 9290,
                    'title': 'Clip Two',
                    'excerpt': '',
                    'content': '',
                    'file': '2020/01/clip2.mp4',
                    'mime': 'video/mp4',
                    'menu_order': 2,
                    'meta': {
                        'length_formatted': '1:10',
                    },
                },
                {
                    'id': 9295,
                    'parent': 9290,
                    'title': 'Cover Art',
                    'file': '2020/01/cover.jpg',
                    'mime': 'image/jpeg',
                    'meta': {
                        'width': 600,
                        'height': 600,
                        'file': '2020/01/cover.jpg',
                        'sizes': {
                            'thumbnail': {
                                'file': 'cover-150x150.jpg',
                                'width': 150,
                                'height': 150,
                                'mime-type': 'image/jpeg',
                            },
                        },
                    },
                },
            ],
            ops=[
                {'fn': 'wp_underscore_playlist_templates'},
                {'fn': 'wp_playlist_scripts', 'type': 'audio'},
                {'fn': 'wp_playlist_scripts', 'type': 'video'},
                {'fn': 'wp_playlist_shortcode', 'attr': {'ids': '9291,9292'}},
                {
                    'fn': 'wp_playlist_shortcode',
                    'attr': {
                        'ids': '9292,9291',
                        'style': 'dark',
                        'tracklist': 'false',
                        'tracknumbers': 'false',
                        'images': 'false',
                        'artists': 'false',
                    },
                },
                {'fn': 'wp_playlist_shortcode', 'attr': {'id': '9290'}},
                {'fn': 'wp_playlist_shortcode', 'attr': {'id': '9290', 'exclude': '9291'}},
                {'fn': 'wp_playlist_shortcode', 'attr': {'id': '9290', 'orderby': 'ID', 'order': 'DESC'}},
                {'fn': 'wp_playlist_shortcode', 'attr': {'type': 'video', 'ids': '9293,9294'}},
                {'fn': 'wp_playlist_shortcode', 'attr': {'type': 'video', 'ids': '9294'}},
                {'fn': 'wp_playlist_shortcode', 'attr': {'ids': '999998'}},
                {'fn': 'wp_playlist_shortcode', 'attr': {'ids': '9291,9292'}, 'is_feed': True},
            ],
        ),
        call(
            'maybe_generate_metadata_probe',
            tag='maybe-gen',
            png_hex=png_bytes(40, 30).hex(),
        ),
        call(
            'media_misc_probe',
            ops=[
                {'fn': 'wp_get_chromium_major_version', 'ua': None},
                {'fn': 'wp_get_chromium_major_version', 'ua': ''},
                {'fn': 'wp_get_chromium_major_version', 'ua': 'Mozilla/5.0 Safari/537.36'},
                {'fn': 'wp_get_chromium_major_version', 'ua': 'Mozilla/5.0 Chrome/136.0.0.0 Safari/537.36'},
                {'fn': 'wp_get_chromium_major_version', 'ua': 'Mozilla/5.0 Chrome/137.0.0.0 Safari/537.36'},
                {'fn': 'wp_get_chromium_major_version', 'ua': 'Mozilla/5.0 Chrome/abc Chrome/140.1.2'},
                {'fn': 'wp_get_chromium_major_version', 'ua': 'Chrome/0'},
                {
                    'fn': 'wp_add_crossorigin_attributes',
                    'html': (
                        '<script src="http://127.0.0.1:8081/a.js"></script>'
                        '<script src="https://cdn.example/b.js"></script>'
                        '<link rel="stylesheet" href="/local.css">'
                        '<link rel="stylesheet" href="https://cdn.example/c.css">'
                        '<video src="https://cdn.example/v.mp4"></video>'
                        '<video poster="https://cdn.example/p.jpg" src="/local.mp4"></video>'
                        '<audio><source src="https://cdn.example/a.mp3"></audio>'
                        '<video><source src="/local.mp4"></video>'
                        '<source src="https://cdn.example/orphan.mp3">'
                        '<script crossorigin src="https://cdn.example/x.js"></script>'
                        '<video crossorigin="use-credentials" src="https://cdn.example/u.mp4"></video>'
                        '<img src="https://cdn.example/i.png">'
                        '<script src></script>'
                    ),
                },
                {
                    'fn': 'wp_set_client_side_media_processing_flag',
                    'host': '127.0.0.1:8081',
                    'ua': 'Mozilla/5.0 Chrome/137.0.0.0',
                },
                {
                    'fn': 'wp_set_client_side_media_processing_flag',
                    'host': 'localhost:8081',
                    'ua': 'Mozilla/5.0 Safari/537.36',
                },
                {
                    'fn': 'wp_set_client_side_media_processing_flag',
                    'host': 'localhost:8081',
                    'ua': 'Mozilla/5.0 Chrome/136.0.0.0',
                },
                {
                    'fn': 'wp_set_client_side_media_processing_flag',
                    'host': 'sub.localhost',
                    'ua': 'Mozilla/5.0 Chrome/137.0.0.0',
                },
                {
                    'fn': 'wp_start_cross_origin_isolation_output_buffer',
                    'ua': 'Mozilla/5.0 Chrome/136.0.0.0',
                    'html': '<script src="https://cdn.example/a.js"></script>',
                },
                {
                    'fn': 'wp_start_cross_origin_isolation_output_buffer',
                    'ua': 'Mozilla/5.0 Chrome/137.0.0.0',
                    'html': '<script src="https://cdn.example/a.js"></script><link href="/local.css">',
                },
                {
                    'fn': 'wp_show_heic_upload_error',
                    'settings': {'runtimes': 'html5', 'url': '/wp-admin/async-upload.php'},
                },
                {
                    'fn': 'wp_show_heic_upload_error',
                    'settings': [],
                },
                {'fn': 'wpview_media_sandbox_styles'},
                # wp_get_media_creation_timestamp
                {'fn': 'wp_get_media_creation_timestamp', 'metadata': {}},
                {'fn': 'wp_get_media_creation_timestamp', 'metadata': {'fileformat': ''}},
                {'fn': 'wp_get_media_creation_timestamp', 'metadata': {'fileformat': 'mp3'}},
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'asf',
                        'asf': {'file_properties_object': {'creation_date_unix': 1700000000}},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'asf',
                        'asf': {'file_properties_object': {'creation_date_unix': '1700000123'}},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {'fileformat': 'asf', 'asf': {}},
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'matroska',
                        'matroska': {'comments': {'creation_time': ['2023-05-15T10:20:30Z']}},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'webm',
                        'matroska': {'comments': {'creation_time': ['2023-05-15 10:20:30']}},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'webm',
                        'matroska': {'comments': {'creation_time': ['not-a-date']}},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'matroska',
                        'matroska': {'info': [{'DateUTC_unix': 1650000000}]},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'quicktime',
                        'quicktime': {'moov': {'subatoms': [{'creation_time_unix': 1600000000}]}},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {
                        'fileformat': 'mp4',
                        'quicktime': {'moov': {'subatoms': [{'creation_time_unix': '1600000500'}]}},
                    },
                },
                {
                    'fn': 'wp_get_media_creation_timestamp',
                    'metadata': {'fileformat': 'mp4', 'quicktime': {}},
                },
                # wp_add_id3_tag_data
                {
                    'fn': 'wp_add_id3_tag_data',
                    'metadata': {'existing': 'keep'},
                    'data': {
                        'id3v2': {
                            'comments': {
                                'title': ['<b>Song</b><script>alert(1)</script>'],
                                'artist': ['Artist A', 'Ignored B'],
                                'length': ['123'],
                                'empty_field': [],
                                'terms_of_use': ['yright notice. All rights reserved.'],
                                'nested': [['<em>Inner</em><script>x</script>']],
                            },
                            'APIC': [
                                {
                                    'data': 'IMGDATA',
                                    'image_mime': 'image/jpeg',
                                    'image_width': 100,
                                    'image_height': 80,
                                }
                            ],
                        },
                        'id3v1': {'comments': {'title': ['Should Not Overwrite']}},
                    },
                },
                {
                    'fn': 'wp_add_id3_tag_data',
                    'metadata': {},
                    'data': {
                        'id3v2': {'comments': {}},
                        'id3v1': {
                            'comments': {
                                'title': ['Fallback Title'],
                                'terms_of_use': ['Already Copyright notice.'],
                                'scalar_comment': '<i>Scalar</i><script>bad</script>',
                            }
                        },
                        'comments': {
                            'picture': [{'data': 'PNGDATA', 'image_mime': 'image/png'}]
                        },
                    },
                },
                {
                    'fn': 'wp_add_id3_tag_data',
                    'metadata': {},
                    'data': {
                        'id3v2': {'APIC': [{'data': ''}]},
                        'comments': {
                            'picture': [{'data': 'SHOULD_NOT_USE', 'image_mime': 'image/png'}]
                        },
                    },
                },
                # wp_read_video_metadata
                {
                    'fn': 'wp_read_video_metadata',
                    'path': '/nonexistent/wprs-missing-video.mp4',
                },
                {
                    'fn': 'wp_read_video_metadata',
                    'path': os.path.join(os.path.dirname(os.path.abspath(__file__)), 'media', '320x240.mp4'),
                },
                {
                    'fn': 'wp_read_video_metadata',
                    'path': os.path.join(os.path.dirname(os.path.abspath(__file__)), 'media', '64x48.mp4'),
                },
            ],
        ),
    ])
    # wp-admin/includes/media.php caption and editor HTML helpers:
    # _cleanup_image_add_caption, image_add_caption, get_image_send_to_editor,
    # image_media_send_to_editor, media_send_to_editor.
    out.append([
        seed_step,
        call(
            'media_helper_probe',
            ops=[
                # _cleanup_image_add_caption
                {'fn': '_cleanup_image_add_caption', 'text': '<a\n\thref="https://example.test"\r\nclass="x">'},
                {'fn': '_cleanup_image_add_caption', 'text': 'no\nnewlines\there\r\nend'},
                {'fn': '_cleanup_image_add_caption', 'text': 'plain text'},
                # image_add_caption
                {
                    'fn': 'image_add_caption',
                    'html': '<img src="a.jpg" width="300" height="200" class="alignleft size-medium wp-image-42" />',
                    'id': 42,
                    'caption': 'Simple caption',
                    'title': 'Title',
                    'align': 'left',
                    'url': '',
                    'size': 'medium',
                    'alt': '',
                },
                {
                    'fn': 'image_add_caption',
                    'html': '<img src="a.jpg" width="300" class="aligncenter size-medium" />',
                    'id': 0,
                    'caption': '',
                    'title': '',
                    'align': 'center',
                    'url': '',
                    'size': 'medium',
                    'alt': '',
                },
                {
                    'fn': 'image_add_caption',
                    'html': '<img src="a.jpg" class="alignright" />',
                    'id': 42,
                    'caption': 'No width attribute',
                    'title': '',
                    'align': 'right',
                    'url': '',
                    'size': 'medium',
                    'alt': '',
                },
                {
                    'fn': 'image_add_caption',
                    'html': '<a href="https://example.test"><img src="a.jpg" width=\'640\' class=\'size-large alignnone\' /></a>',
                    'id': 99,
                    'caption': "Line 1 \r\n\t <a href=\"https://example.test\"\n\ttitle=\"hello\">link</a>\n\nLine 3",
                    'title': '',
                    'align': '',
                    'url': 'https://example.test',
                    'size': 'large',
                    'alt': '',
                },
                {
                    'fn': 'image_add_caption',
                    'html': '<img src="a.jpg" width="auto" width="150" class="alignleft alignright" />',
                    'id': -5,
                    'caption': '0',
                    'title': '',
                    'align': 'left',
                    'url': '',
                    'size': 'thumbnail',
                    'alt': '',
                },
                {
                    'fn': 'image_add_caption',
                    'html': '<img src="a.jpg" width="150" class="alignleft alignright" />',
                    'id': -5,
                    'caption': '  Leading spaces  \n\tSecond line  ',
                    'title': '',
                    'align': '0',
                    'url': '',
                    'size': 'thumbnail',
                    'alt': '',
                },
                # get_image_send_to_editor
                {
                    'fn': 'get_image_send_to_editor',
                    'id': 777001,
                    'caption': '',
                    'title': 'Ignored title',
                    'align': 'none',
                    'url': '',
                    'rel': False,
                    'size': 'medium',
                    'alt': 'Alt text',
                },
                {
                    'fn': 'get_image_send_to_editor',
                    'id': 777001,
                    'caption': 'A caption\nwith newline',
                    'title': 'Ignored',
                    'align': 'left',
                    'url': 'http://127.0.0.1:8081/?attachment_id=777001',
                    'rel': True,
                    'size': 'medium',
                    'alt': 'Alt "quoted"',
                },
                {
                    'fn': 'get_image_send_to_editor',
                    'id': 777001,
                    'caption': 'Custom rel',
                    'title': '',
                    'align': 'right',
                    'url': 'https://example.test/photo',
                    'rel': 'noopener "nofollow"',
                    'size': 'thumbnail',
                    'alt': '',
                },
                {
                    'fn': 'get_image_send_to_editor',
                    'id': 777001,
                    'caption': '',
                    'title': '',
                    'align': 'center',
                    'url': 'https://example.test/photo',
                    'rel': '0',
                    'size': [200, 150],
                    'alt': 'Custom dims',
                },
                # image_media_send_to_editor
                {
                    'fn': 'image_media_send_to_editor',
                    'html': '<a href="fallback">Fallback</a>',
                    'id': 777001,
                    'attachment': {
                        'url': 'http://127.0.0.1:8081/?attachment_id=777001',
                        'align': 'left',
                        'image-size': 'medium',
                        'image_alt': 'Photo alt',
                        'post_excerpt': 'Photo caption',
                        'post_title': 'Photo title',
                    },
                },
                {
                    'fn': 'image_media_send_to_editor',
                    'html': '<a href="fallback">Fallback</a>',
                    'id': 777001,
                    'attachment': {
                        'url': 'https://example.test/plain.jpg',
                        'align': '',
                        'image-size': '',
                        'image_alt': '',
                        'post_excerpt': '',
                        'post_title': 'Plain title',
                    },
                },
                {
                    'fn': 'image_media_send_to_editor',
                    'html': '<a href="notes.txt">Notes</a>',
                    'id': 777005,
                    'attachment': {
                        'url': 'http://127.0.0.1:8081/wp-content/uploads/2020/01/notes.txt',
                        'post_excerpt': '',
                        'post_title': 'Notes',
                    },
                },
                # media_send_to_editor
                {
                    'fn': 'media_send_to_editor',
                    'html': '<img src="http://127.0.0.1:8081/a.jpg" alt="Hello" />',
                },
                {
                    'fn': 'media_send_to_editor',
                    'html': '</script><a href="/x">Café & "quotes"</a>\nLine 2',
                },
            ],
        ),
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
