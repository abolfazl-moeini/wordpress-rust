"""Read-only parity probes for core dynamic blocks ported after the widget
blocks (breadcrumbs, reusable blocks, media and interactive 7.x blocks)
against the pinned PHP renderers. Run after preparing the smoke fixture:
    ./harness/.local/venv/bin/python harness/dynamic_blocks_check.py [block ...]
With WPRS_FAMILY=unit the UNIT_PATHS run against the unit fixture's plain
variant. The theme-block oracle and Rust query-check output are compared
exactly.
"""
import difflib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import instance
import runner


def block(name, attrs=None):
    return f'<!-- wp:{name} ' + json.dumps(attrs) + ' /-->' if attrs else f'<!-- wp:{name} /-->'


MEDIA_TEXT = ('<!-- wp:media-text {"mediaId":12,"mediaType":"image"} --><div class="wp-block-media-text is-stacked-on-mobile"><figure class="wp-block-media-text__media"><img src="http://127.0.0.1:8081/a.png" alt="" class="wp-image-12 size-full"/></figure><div class="wp-block-media-text__content"><!-- wp:paragraph --><p>Beside the media.</p><!-- /wp:paragraph --></div></div><!-- /wp:media-text -->')
IMAGE = ('<!-- wp:image {{"id":{id},"sizeSlug":"large","linkDestination":"none"}} --><figure class="wp-block-image size-large">'
         '<img src="http://127.0.0.1:8081/{id}.jpg" alt="" class="wp-image-{id}"/></figure><!-- /wp:image -->')


def gallery(attrs, images='', caption=''):
    return ('<!-- wp:gallery ' + json.dumps(attrs) + ' --><figure class="wp-block-gallery has-nested-images columns-default is-cropped">'
            + (images or IMAGE.format(id=12) + IMAGE.format(id=13)) + caption + '</figure><!-- /wp:gallery -->')


BLOCKS = {
    'breadcrumbs': [
        block('breadcrumbs'),
        block('breadcrumbs', {'showOnHomePage': True}),
        block('breadcrumbs', {'showHomeItem': False}),
        block('breadcrumbs', {'showCurrentItem': False}),
        block('breadcrumbs', {'showHomeItem': False, 'showCurrentItem': False, 'showOnHomePage': True}),
        block('breadcrumbs', {'separator': '\\ "x" >'}),
        block('breadcrumbs', {'separator': 5, 'prefersTaxonomy': True}),
        block('breadcrumbs', {'align': 'wide', 'className': 'custom', 'anchor': 'crumbs'}),
        block('breadcrumbs', {'fontSize': 'small', 'style': {'spacing': {'padding': {'top': '1rem'}}, 'color': {'text': '#112233'}}}),
    ],
    'block': [
        block('block'),
        block('block', {'ref': 90001}),
        block('block', {'ref': '90001'}),
        block('block', {'ref': 90001.0, 'className': 'ignored'}),
        block('block', {'ref': 90002}),
        block('block', {'ref': 90003}),
        block('block', {'ref': 90004}),
        block('block', {'ref': 90005}),
        block('block', {'ref': 90006}),
        block('block', {'ref': 90007}),
        block('block', {'ref': 1}),
        block('block', {'ref': 99999}),
        block('block', {'ref': 90001, 'content': {'x': {'values': {'a': 1}}}}),
        block('block', {'ref': 90001}) + block('block', {'ref': 90001}),
    ],
    'media-text': [
        MEDIA_TEXT,
        MEDIA_TEXT.replace('"mediaType":"image"', '"mediaType":"image","useFeaturedImage":true'),
        MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":true,"mediaPosition":"right"').replace(' is-stacked-on-mobile', ' has-media-on-the-right is-stacked-on-mobile'),
        MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":true,"imageFill":true,"focalPoint":{"x":0.25,"y":0.755}').replace(' is-stacked-on-mobile', ' is-stacked-on-mobile is-image-fill'),
        MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":true,"imageFill":true,"mediaSizeSlug":"large"'),
        MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":true,"imageFill":true,"focalPoint":{"x":-0.001}'),
        MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":"false"'),
        MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":true').replace('<figure class="wp-block-media-text__media">', '<figure class="wp-block-media-text__media" style="x">'),
        MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":true,"mediaPosition":"right"') + MEDIA_TEXT.replace('"mediaType":"image"', '"useFeaturedImage":true'),
        '<!-- wp:media-text {"useFeaturedImage":true,"align":"wide","className":"custom"} --><div class="wp-block-media-text alignwide custom"><figure class="wp-block-media-text__media"></figure><div class="wp-block-media-text__content"></div></div><!-- /wp:media-text -->',
    ],
    'gallery': [
        gallery({'linkTo': 'none'}),
        gallery({'columns': 2, 'linkTo': 'none'}),
        gallery({'style': {'spacing': {'blockGap': '1rem'}}}),
        gallery({'style': {'spacing': {'blockGap': {'left': 'var:preset|spacing|30', 'top': '2px'}}}}),
        gallery({'style': {'spacing': {'blockGap': {'top': '2px'}}}}),
        gallery({'style': {'spacing': {'blockGap': '0'}}}),
        gallery({'style': {'spacing': {'blockGap': 'calc(1px + 2px)'}}}),
        gallery({'style': {'spacing': {'blockGap': None}}}),
        gallery({}, IMAGE.format(id=12).replace('{"id":12,', '{"id":12,"data-id":"x7",') + IMAGE.format(id=13).replace('"id":13,', '')),
        gallery({'align': 'wide', 'className': 'custom', 'imageCrop': False}, '', '<figcaption class="blocks-gallery-caption wp-element-caption">Gallery caption</figcaption>'),
        '<!-- wp:group --><div class="wp-block-group">' + gallery({}) + '</div><!-- /wp:group -->' + gallery({'columns': 3}),
        gallery({'randomOrder': False}),
        # shuffle() of identical images: the order cannot show, the markup does.
        gallery({'randomOrder': True}, IMAGE.format(id=12) + IMAGE.format(id=12)),
        gallery({'randomOrder': True}, IMAGE.format(id=13)),
        # Viewport gaps under the default breakpoints (get_viewport_media_queries).
        gallery({'style': {'@mobile': {'spacing': {'blockGap': '4px'}}}}),
        gallery({'style': {'spacing': {'blockGap': '1rem'}, '@tablet': {'spacing': {'blockGap': {'left': 'var:preset|spacing|20'}}}, '@mobile': {'spacing': {'blockGap': '0'}}}}),
        gallery({'style': {'@mobile': {'spacing': {'blockGap': None}}, '@tablet': {'spacing': {}}}}),
        # The same viewport gaps on the layout support of other containers.
        '<!-- wp:group {"style":{"@mobile":{"spacing":{"blockGap":"3px"}}}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"spacing":{"blockGap":"1em"},"@tablet":{"spacing":{"blockGap":"var:preset|spacing|40"}}},"layout":{"type":"constrained","contentSize":"600px"}} --><div class="wp-block-group"><p>a</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"spacing":{"blockGap":{"top":"1px","left":"2px"}}}},"layout":{"type":"flex","flexWrap":"nowrap"}} --><div class="wp-block-group"><p>a</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"spacing":{"blockGap":"0"}},"@tablet":{"spacing":{"blockGap":"calc(1px)"}}},"layout":{"type":"grid","columnCount":3,"minimumColumnWidth":"10rem"}} --><div class="wp-block-group"><p>a</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"spacing":{"blockGap":"5px"}}},"layout":{"type":"grid","columnCount":2}} --><div class="wp-block-group"><p>a</p></div><!-- /wp:group -->',
    ],
    # Viewport (@mobile/@tablet) container layout overrides (wp_get_layout_style viewport_overrides).
    'layout-viewport': [
        '<!-- wp:group {"style":{"@mobile":{"layout":{"contentSize":"300px"}}},"layout":{"type":"constrained","contentSize":"600px","wideSize":"900px"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"contentSize":null}},"@tablet":{"layout":{"wideSize":""}}},"layout":{"type":"constrained","contentSize":"600px","wideSize":"900px"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@tablet":{"layout":{"justifyContent":"left"}}},"layout":{"type":"constrained","contentSize":"600px"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"justifyContent":"right","wideSize":"500px"}}},"layout":{"type":"constrained"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"spacing":{"padding":{"left":"1px"}},"@mobile":{"layout":{"contentSize":"20rem"},"spacing":{"blockGap":"2px"}}},"layout":{"type":"constrained"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"orientation":"vertical"}}},"layout":{"type":"flex","justifyContent":"space-between","verticalAlignment":"center"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"flexWrap":"nowrap","justifyContent":"right"}},"@tablet":{"layout":{"verticalAlignment":"stretch"}}},"layout":{"type":"flex"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"justifyContent":"stretch"}}},"layout":{"type":"flex","orientation":"vertical"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"orientation":"horizontal","flexWrap":"wrap"}}},"layout":{"type":"flex","orientation":"vertical","flexWrap":"nowrap"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"columnCount":1}},"@tablet":{"layout":{"columnCount":2,"rowCount":3}}},"layout":{"type":"grid","minimumColumnWidth":"12rem"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"minimumColumnWidth":"8rem"}}},"layout":{"type":"grid","columnCount":3}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"autoFit":true},"spacing":{"blockGap":"1rem"}}},"layout":{"type":"grid","columnCount":3,"minimumColumnWidth":"10rem"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"columnCount":null,"minimumColumnWidth":null}}},"layout":{"type":"grid","columnCount":4}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":{"type":"flex"}}},"layout":{"type":"default"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"@mobile":{"layout":[]},"@tablet":{"layout":{"contentSize":"10px"}}},"layout":{"inherit":true}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:columns {"style":{"@mobile":{"layout":{"orientation":"vertical"}}}} --><div class="wp-block-columns"><!-- wp:column --><div class="wp-block-column"><p>a</p></div><!-- /wp:column --></div><!-- /wp:columns -->',
    ],
    # Viewport (@mobile/@tablet) child layouts and grid child layouts (wp_get_child_layout_style_rules).
    'layout-child': [
        '<!-- wp:group {"layout":{"type":"flex"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"selfStretch":"fixed","flexSize":"200px"},"@mobile":{"layout":{"selfStretch":"fill"}}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"selfStretch":"fixedNoShrink","flexSize":"10rem"},"@mobile":{"layout":{"selfStretch":"fit"}},"@tablet":{"layout":{"selfStretch":"fixed","flexSize":"5rem"}}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"@mobile":{"layout":{"selfStretch":"fixedNoShrink","flexSize":"50%"}}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"selfStretch":"fill"},"@tablet":{"layout":{"flexSize":"3px"}}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"grid","columnCount":3}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"columnSpan":2,"rowSpan":2}}} --><p>a</p><!-- /wp:paragraph --><!-- wp:paragraph {"style":{"layout":{"columnStart":2,"rowStart":1}}} --><p>b</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"grid","minimumColumnWidth":"10rem"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"columnSpan":"3"}}} --><p>a</p><!-- /wp:paragraph --><!-- wp:paragraph {"style":{"layout":{"columnStart":2,"columnSpan":2}}} --><p>b</p><!-- /wp:paragraph --><!-- wp:paragraph {"style":{"layout":{"columnStart":3}}} --><p>c</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"grid","minimumColumnWidth":"150px","columnCount":4}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"columnSpan":1,"rowSpan":3}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"grid"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"columnSpan":2},"@mobile":{"layout":{"columnSpan":1,"rowStart":2}},"@tablet":{"layout":{"columnStart":null}}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"grid","minimumColumnWidth":"12.5vw"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"columnStart":"2","columnSpan":"2"}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"grid","minimumColumnWidth":"abc"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"layout":{"columnSpan":4}}} --><p>a</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"style":{"layout":{"selfStretch":"fill"},"@mobile":{"layout":{"selfStretch":"fit","contentSize":"300px"}}},"layout":{"type":"constrained"}} --><div class="wp-block-group"><p>a</p></div><!-- /wp:group -->',
        '<!-- wp:paragraph {"style":{"@mobile":{"layout":{"columnSpan":2}},"@tablet":{"layout":{"rowSpan":"2","columnStart":1}}}} --><p>a</p><!-- /wp:paragraph -->',
        '<!-- wp:paragraph {"style":{"layout":{"type":"flex"},"@mobile":{"layout":[]}}} --><p>a</p><!-- /wp:paragraph -->',
    ],
    # Pseudo-state (:hover) and responsive (@mobile/@tablet) state styles (block-supports/states.php).
    'states': [
        '<!-- wp:paragraph {"style":{"@mobile":{"color":{"text":"#ff0000","background":"#00ff00"},"typography":{"fontSize":"12px","textAlign":"center"}}}} --><p>a</p><!-- /wp:paragraph -->',
        '<!-- wp:paragraph {"style":{"@tablet":{"color":{"text":"var:preset|color|contrast"},"spacing":{"padding":{"top":"var:preset|spacing|20","left":"3px"}}}}} --><p>a</p><!-- /wp:paragraph -->',
        '<!-- wp:paragraph {"style":{"@mobile":{"color":{"text":"red"}}}} --><p>a</p><!-- /wp:paragraph --><!-- wp:paragraph {"style":{"@mobile":{"color":{"text":"red"}}}} --><p>b</p><!-- /wp:paragraph -->',
        '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button {"style":{":hover":{"color":{"background":"#111111","text":"#eeeeee"}},":focus":{"border":{"color":"#ff0000"}}}} --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons -->',
        '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button {"style":{"@mobile":{"dimensions":{"width":"100%"},"border":{"width":"2px","top":{"color":"red"}},":hover":{"color":{"gradient":"linear-gradient(red,blue)"}}},"@tablet":{"typography":{"writingMode":"vertical-rl","fontSize":"20px"}}}} --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons -->',
        '<!-- wp:group {"style":{"@mobile":{"spacing":{"padding":{"top":"1px"},"blockGap":"2px"},"layout":{"type":"flex"}}},"layout":{"type":"default"}} --><div class="wp-block-group"><p>a</p><p>b</p></div><!-- /wp:group -->',
        '<!-- wp:list {"style":{"@mobile":{"border":{"color":"#000000","radius":"4px"},"color":{"text":"blue"}}}} --><ul class="wp-block-list"><!-- wp:list-item --><li>a</li><!-- /wp:list-item --></ul><!-- /wp:list -->',
        '<!-- wp:image {"id":12,"style":{"@mobile":{"border":{"radius":"9px","width":"1px"},"dimensions":{"aspectRatio":"1"},"shadow":"var:preset|shadow|natural"}}} --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/12.jpg" alt="" class="wp-image-12"/></figure><!-- /wp:image -->',
        '<!-- wp:table {"style":{"@tablet":{"spacing":{"margin":{"top":"5px"}},"color":{"background":"#ffffff"},"border":{"style":"dashed","color":"#123"}}}} --><figure class="wp-block-table"><table><tbody><tr><td>a</td></tr></tbody></table></figure><!-- /wp:table -->',
        '<!-- wp:heading {"style":{"@tablet":[],"@mobile":{"layout":{"columnSpan":1}}}} --><h2 class="wp-block-heading">a</h2><!-- /wp:heading -->',
        '<!-- wp:group {"style":{"@mobile":{"color":{"text":"#111"},"elements":{"link":{"color":{"text":"#ff0000"},":hover":{"color":{"text":"#00ff00"}},":focus":[]},"heading":{"typography":{"fontSize":"20px"}}}}}} --><div class="wp-block-group"><h2>a</h2><a href="#">b</a></div><!-- /wp:group -->',
        '<!-- wp:paragraph {"style":{"@tablet":{"elements":{"button":{"border":{"color":"red"}},"caption":{"color":{"background":"#fff"}},"bogus":{"color":{"text":"red"}},"cite":[],"h3":{":hover":{"color":{"text":"red"}}}}}}} --><p>a</p><!-- /wp:paragraph -->',
        '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button {"style":{"@mobile":{"elements":{"link":{":visited":{"color":{"text":"purple"}}},"textInput":{"spacing":{"padding":{"top":"2px"}}}},":hover":{"color":{"text":"#123456"}}}}} --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons -->',
        '<!-- wp:heading {"style":{"@mobile":{"elements":{"h2":{"color":{"text":"red"}},"link":{"typography":{"textAlign":"right"}}}}}} --><h2 class="wp-block-heading">a</h2><!-- /wp:heading -->',
        '<!-- wp:image {"id":12,"style":{"@tablet":{"elements":{"caption":{"typography":{"fontStyle":"italic"}}}}}} --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/12.jpg" alt="" class="wp-image-12"/></figure><!-- /wp:image -->',
    ],
    # block_core_navigation_add_support_classes_to_container (navigation.php).
    'navigation-states': [
        '<!-- wp:navigation {"style":{"@mobile":{"layout":{"orientation":"vertical"}}},"layout":{"type":"flex","justifyContent":"center"}} --><!-- wp:navigation-link {"label":"A","url":"#a"} /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"style":{"@tablet":{"layout":{"justifyContent":"right","flexWrap":"nowrap"}},"@mobile":{"layout":{"justifyContent":"space-between","orientation":"vertical"}}}} --><!-- wp:navigation-link {"label":"A","url":"#a"} /--><!-- wp:navigation-submenu {"label":"S","url":"#s"} --><!-- wp:navigation-link {"label":"B","url":"#b"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"style":{":hover":{"color":{"text":"#ff0000"}}}} --><!-- wp:navigation-link {"label":"A","url":"#a"} /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"style":{"@mobile":{"color":{"background":"#00ff00"},"layout":{"orientation":"vertical","justifyContent":"left"}}},"layout":{"type":"flex","orientation":"horizontal","justifyContent":"bogus"}} --><!-- wp:navigation-link {"label":"A","url":"#a"} /--><!-- wp:navigation-submenu {"label":"S","url":"#s"} --><!-- wp:navigation-link {"label":"B","url":"#b"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"style":{"@mobile":{"layout":[]}}} --><!-- wp:navigation-link {"label":"A","url":"#a"} /--><!-- /wp:navigation -->',
    ],
    'video': [
        '<!-- wp:video {"id":%s} --><figure class="wp-block-video"><video controls src="http://127.0.0.1:8081/a.mp4"%s></video></figure><!-- /wp:video -->' % (id, extra)
        for id, extra in [('90101', ''), ('90101', ' style="max-width:100%"'), ('"90101"', ''), ('90102', ''), ('90103', ''),
                          ('90104', ''), ('1', ''), ('0', ''), ('90101', ' width="5" style="a&amp;b"')]
    ] + ['<!-- wp:video {"id":90101} --><figure class="wp-block-video"><img src="x"></figure><!-- /wp:video -->', block('video')],
    'navigation-overlay-close': [
        block('navigation-overlay-close'),
        block('navigation-overlay-close', {'displayMode': 'text'}),
        block('navigation-overlay-close', {'displayMode': 'both', 'text': 'Shut'}),
        block('navigation-overlay-close', {'displayMode': 'bogus', 'text': 'x'}),
        block('navigation-overlay-close', {'displayMode': 'text', 'text': ''}),
        block('navigation-overlay-close', {'displayMode': 'text', 'text': '0'}),
        block('navigation-overlay-close', {'displayMode': 'both', 'text': '<strong>Close</strong> &amp; <script>x</script>a & b'}),
        block('navigation-overlay-close', {'displayMode': 'text', 'text': '<a href="javascript:alert(1)" onclick="bad()">Exit</a> &mdash; <em class="ok">now</em>'}),
        block('navigation-overlay-close', {'displayMode': 'text', 'text': '<script></script>'}),
        block('navigation-overlay-close', {'className': 'custom', 'fontSize': 'small', 'style': {'spacing': {'padding': {'top': '4px'}}, 'color': {'text': '#123456'}}}),
    ],
    'icon': [block('icon'), block('icon', {'icon': ''}), block('icon', {'flipHorizontal': True})],
    'term-template': [
        '<!-- wp:terms-query %s --><div class="wp-block-terms-query"><!-- wp:term-template %s --><!-- wp:term-name {"isLink":true} /--><!-- wp:term-count /--><!-- /wp:term-template --></div><!-- /wp:terms-query -->' % (json.dumps(q), json.dumps(t))
        for q, t in [
            ({}, {}),
            ({'termQuery': {'perPage': 1, 'taxonomy': 'category', 'order': 'desc', 'orderBy': 'count', 'include': [], 'hideEmpty': True, 'showNested': False, 'inherit': False}}, {}),
            ({'termQuery': {'perPage': 10, 'taxonomy': 'post_tag', 'order': 'asc', 'orderBy': 'name', 'include': [], 'hideEmpty': False, 'showNested': False, 'inherit': False}}, {'className': 'custom'}),
            ({'termQuery': {'perPage': 10, 'taxonomy': 'category', 'order': 'asc', 'orderBy': 'name', 'include': [], 'hideEmpty': False, 'showNested': False, 'inherit': True}}, {}),
            ({'termQuery': {'perPage': 10, 'taxonomy': 'nonexistent', 'order': 'asc', 'orderBy': 'name', 'include': [], 'hideEmpty': True, 'showNested': False, 'inherit': False}}, {}),
            ({}, {'style': {'elements': {'link': {'color': {'text': '#ff0000'}}}}, 'align': 'wide'}),
        ]
    ] + [block('term-template')],
    'image': [
        IMAGE.format(id=12).replace('</figure>', '<figcaption class="wp-element-caption">Caption</figcaption></figure>'),
        IMAGE.format(id=12).replace('</figure>', '<figcaption class="wp-element-caption"><!-- c --><b>x</b></figcaption></figure>'),
    ],
    'post-featured-image': [
        block('post-featured-image', {'useFirstImageFromPost': True}),
        block('post-featured-image', {'useFirstImageFromPost': True, 'scale': ''}),
        block('post-featured-image', {
            'useFirstImageFromPost': True,
            'aspectRatio': '16/9',
            'width': '300px',
            'height': '200px',
            'scale': 'contain',
            'style': {'border': {'radius': '8px', 'width': '2px'}, 'shadow': 'var:preset|shadow|natural'},
            'borderColor': 'contrast',
        }),
        block('post-featured-image', {
            'useFirstImageFromPost': True,
            'isLink': True,
            'linkTarget': '_blank',
            'rel': 'noopener',
            'dimRatio': 50,
            'overlayColor': 'contrast',
        }),
        block('post-featured-image', {'useFirstImageFromPost': True, 'style': {'color': {'duotone': ['#000', '#fff']}}}),
        block('post-featured-image', {'useFirstImageFromPost': False}),
        block('post-featured-image', {'useFirstImageFromPost': 1}),
        block('post-featured-image', {'useFirstImageFromPost': 'false'}),
    ],
    'post-author': [
        block('post-author'),
        block('post-author', {'isLink': True}),
        block('post-author', {'isLink': True, 'linkTarget': '_blank'}),
        block('post-author', {'isLink': True, 'linkTarget': ''}),
        block('post-author', {'isLink': True, 'linkTarget': '0'}),
        block('post-author', {'isLink': True, 'linkTarget': None}),
        block('post-author', {'isLink': 'false'}),
        block('post-author', {'isLink': 1, 'linkTarget': 'a"b<c'}),
        block('post-author', {'byline': 'Written <strong>by</strong> <a href="https://example.com" onclick="evil()">team</a> <script>alert(1)</script> &amp; friends'}),
        block('post-author', {'byline': '<script>x</script>'}),
        block('post-author', {'byline': '0', 'showBio': True, 'showAvatar': False}),
        block('post-author', {'showAvatar': True, 'avatarSize': 0}),
        block('post-author', {'avatarSize': -24, 'itemsJustification': 'right', 'textAlign': 'center', 'style': {'elements': {'link': {'color': {'text': '#ff0000'}}}}}),
        block('post-author', {'avatarSize': 0.5, 'showAvatar': 'false', 'showBio': 'false'}),
        block('post-author', {'avatarSize': 'bad', 'byline': 123, 'textAlign': ''}),
        block('post-author-name', {'isLink': True, 'linkTarget': ''}),
        block('post-author-name', {'isLink': 'false', 'linkTarget': None, 'textAlign': 'right'}),
        block('post-author-biography', {'textAlign': 'left'}),
        block('post-author-biography', {'textAlign': ''}),
        block('post-author-biography', {'textAlign': '0'}),
    ],
    'page-list': [
        block('page-list'),
        block('page-list', {'parentPageID': 0}),
        block('page-list', {'parentPageID': 90301}),
        block('page-list', {'parentPageID': 90302}),
        block('page-list', {'parentPageID': 90303}),
        block('page-list', {'parentPageID': 90304}),
        block('page-list', {'parentPageID': 99999}),
        block('page-list', {'parentPageID': '90301'}),
        block('page-list', {'parentPageID': ' 90301 '}),
        block('page-list', {'parentPageID': '0'}),
        block('page-list', {'parentPageID': 'abc'}),
        block('page-list', {'parentPageID': 90301.0}),
        block('page-list', {'parentPageID': 90301.5}),
        block('page-list', {'parentPageID': 0.0}),
        block('page-list', {'parentPageID': False}),
        block('page-list', {'parentPageID': None}),
        block('page-list', {'parentPageID': []}),
        block('page-list', {'parentPageID': -1}),
        block('page-list', {'parentPageID': 90301, 'className': 'custom', 'anchor': 'sub-pages', 'fontSize': 'small', 'style': {'spacing': {'padding': {'top': '1rem'}}}}),
        # core/isInsideSubmenu via core/navigation-submenu (default true vs explicit false).
        '<!-- wp:navigation-submenu {"label":"Pages","url":"#"} --><!-- wp:page-list /--><!-- /wp:navigation-submenu -->',
        '<!-- wp:navigation-submenu {"label":"Subtree","url":"#"} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation-submenu -->',
        '<!-- wp:navigation-submenu {"label":"EmptySubtree","url":"#"} --><!-- wp:page-list {"parentPageID":90303} /--><!-- /wp:navigation-submenu -->',
        '<!-- wp:navigation-submenu {"label":"NotNested","url":"#","isParentSubmenu":false} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation-submenu -->',
        '<!-- wp:navigation-submenu {"label":"InvalidNested","url":"#","isParentSubmenu":null} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation-submenu -->',
        '<!-- wp:navigation-submenu {"label":"StringFalseNested","url":"#","isParentSubmenu":"false"} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation-submenu -->',
        '<!-- wp:navigation-submenu {"label":"StyledNested","url":"#"} --><!-- wp:page-list {"parentPageID":90301,"fontSize":"small","style":{"spacing":{"padding":{"top":"1rem"}}}} /--><!-- /wp:navigation-submenu -->',
        # Inside responsive and non-responsive core/navigation (with overlay colors, submenuVisibility, and navigation-submenu).
        '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:page-list /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:page-list {"parentPageID":90303} /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","submenuVisibility":"click"} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","submenuVisibility":"always","showSubmenuIcon":false} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","overlayTextColor":"contrast","overlayBackgroundColor":"base"} --><!-- wp:navigation-submenu {"label":"Sub","url":"#"} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayTextColor":"contrast","overlayBackgroundColor":"base","submenuVisibility":"click"} --><!-- wp:navigation-submenu {"label":"Sub","url":"#"} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","overlayTextColor":"contrast","overlayBackgroundColor":"base"} --><!-- wp:page-list {"parentPageID":90301} /--><!-- /wp:navigation -->',
    ],
    'read-more': [
        block('read-more'),
        block('read-more', {'content': 'Continue reading'}),
        block('read-more', {'content': 'Read <strong>more</strong> &amp; <em>enjoy</em> <script>alert(1)</script>'}),
        block('read-more', {'content': 'Keep <a href="https://example.com" onclick="evil()">going</a> & copy'}),
        block('read-more', {'content': '<script>alert(1)</script>'}),
        block('read-more', {'content': ''}),
        block('read-more', {'content': '0'}),
        block('read-more', {'content': '   '}),
        block('read-more', {'content': 123}),
        block('read-more', {'content': True}),
        block('read-more', {'content': None}),
        block('read-more', {'linkTarget': '_blank'}),
        block('read-more', {'linkTarget': ''}),
        block('read-more', {'linkTarget': '0'}),
        block('read-more', {'linkTarget': 'a"b<c'}),
        block('read-more', {'linkTarget': None}),
        block('read-more', {'linkTarget': 123}),
        block('read-more', {'linkTarget': False}),
        block('read-more', {'justifyContent': 'center'}),
        block('read-more', {'justifyContent': 'right', 'content': 'Go &rarr;'}),
        block('read-more', {'justifyContent': ''}),
        block('read-more', {'justifyContent': '0'}),
        block('read-more', {'justifyContent': 1}),
        block('read-more', {'justifyContent': True}),
        block('read-more', {'justifyContent': False}),
        block('read-more', {'justifyContent': 'a"b<c'}),
        block('read-more', {
            'content': 'Styled <b>link</b>',
            'linkTarget': '_blank',
            'justifyContent': 'left',
            'anchor': 'read-more-anchor',
            'className': 'extra-class',
            'fontSize': 'small',
            'textColor': 'contrast',
            'backgroundColor': 'base',
            'borderColor': 'contrast',
            'style': {
                'spacing': {'padding': {'top': '1rem', 'bottom': '1rem'}, 'margin': {'top': '0.5rem'}},
                'border': {'radius': '4px', 'width': '1px'},
                'typography': {'textDecoration': 'underline', 'fontWeight': '700'},
            },
        }),
    ],
    'post-excerpt-kses': [
        block('post-excerpt', {'moreText': '<strong>Continue</strong> &amp; <script>x</script>read & more'}),
        block('post-excerpt', {'moreText': '<a href="https://example.com" onclick="bad()">Link</a> &mdash; <em>go</em>', 'showMoreOnNewLine': False}),
        block('post-excerpt', {'moreText': '<script></script>'}),
        block('post-excerpt', {'moreText': '0'}),
        block('post-excerpt', {'moreText': 123}),
        block('post-excerpt', {'moreText': 'Line \\\\ back & <span>span</span>'}),
    ],
    'footnotes-kses': [
        block('footnotes'),
        block('footnotes', {'className': 'x'}),
    ],
    'breadcrumbs-kses': [
        block('breadcrumbs'),
        block('breadcrumbs', {'showHomeItem': False}),
    ],
    'search-kses': [
        block('search', {'label': '<strong>Find</strong> &amp; <script>x</script>search', 'buttonText': '<em>Go</em> &amp; <script>y</script>run'}),
        block('search', {'label': 'a & b < 3', 'buttonText': '<b>Submit</b> <style>h1{}</style>now', 'buttonPosition': 'button-inside'}),
        block('search', {'label': '<script></script>', 'buttonText': '<span>Icon</span> &amp; go', 'buttonUseIcon': True}),
        block('search', {'label': '0', 'buttonText': '0'}),
        block('search', {'label': 123, 'buttonText': 456}),
    ],
}
PATHS = {
    'breadcrumbs': ['/', '/?paged=2', '/?p=1', '/?p=5', '/?p=11', '/?page_id=2', '/?page_id=12', '/?cat=1', '/?cat=2',
                    '/?cat=1&paged=2', '/?tag=wprs-tag', '/?m=2024', '/?m=202402', '/?m=20240229',
                    '/?year=2024&monthnum=2&day=29', '/?year=2024&paged=2', '/?s=Harness',
                    '/?s=a+b+c+d+e+f+g+h+i+j+k+l', '/?s=zzznomatch&paged=2', '/?p=999', '/?author=1',
                    '/?p=1&page=2', '/?p=1&cpage=2'],
    'block': ['/', '/?p=1', '/?page_id=2'],
    'media-text': ['/', '/?p=1', '/?p=999'],
    'gallery': ['/', '/?p=1'],
    'layout-viewport': ['/'],
    'layout-child': ['/'],
    'states': ['/'],
    'navigation-states': ['/'],
    'video': ['/'],
    'image': ['/'],
    'navigation-overlay-close': ['/'],
    'icon': ['/'],
    'term-template': ['/', '/?cat=1', '/?tag=wprs-tag', '/?p=1'],
    'post-featured-image': ['/', '/?p=90201', '/?p=90202', '/?p=90203', '/?p=90204', '/?p=90205', '/?p=90206', '/?p=90207'],
    'post-author': ['/', '/?p=1', '/?page_id=2', '/?author=1', '/?p=999'],
    'page-list': ['/', '/?page_id=90301', '/?page_id=90302', '/?page_id=90303', '/?page_id=90305'],
    'read-more': ['/', '/?p=1', '/?page_id=2', '/?p=90401', '/?p=90402', '/?p=90403', '/?p=90404', '/?p=999'],
    'post-excerpt-kses': ['/', '/?p=1', '/?page_id=2', '/?p=999'],
    'footnotes-kses': ['/', '/?p=90501', '/?p=90502', '/?p=999'],
    'breadcrumbs-kses': ['/?p=90503', '/?page_id=90504'],
    'search-kses': ['/'],
}
# Unit-family paths (WPRS_FAMILY=unit): page and category hierarchies, a
# static front page pair and posts in nested categories.
UNIT_PATHS = {
    'breadcrumbs': ['/?page_id=1986', '/?page_id=1986&page=2', '/?page_id=172', '/?page_id=1813', '/?page_id=1991',
                    '/?cat=68', '/?cat=61', '/?cat=68&paged=2', '/?p=1152', '/?p=1151', '/?p=1152&cpage=2',
                    '/?tag=8bit', '/?author=6', '/?author=6&paged=2'],
    # Posts with featured images (image attachments, alt text) and without.
    'term-template': ['/?cat=39', '/?cat=64', '/?cat=68', '/?tag=8bit', '/'],
    'media-text': ['/?p=1983', '/?p=1839', '/?p=1011', '/?p=1163', '/?p=1152', '/', '/?cat=7'],
    'post-featured-image': ['/?p=1983', '/?p=1839', '/?p=1011', '/?p=1163', '/?p=1152', '/'],
    'post-author': ['/?p=1152', '/?page_id=172', '/?author=6', '/'],
    'page-list': ['/', '/?page_id=90301', '/?page_id=90302', '/?page_id=90303', '/?page_id=172', '/?page_id=173'],
    'read-more': ['/', '/?p=1152', '/?page_id=172', '/?p=90401', '/?p=90402', '/?p=90403', '/?p=90404'],
    'post-excerpt-kses': ['/', '/?p=1152', '/?page_id=172'],
    'footnotes-kses': ['/', '/?p=90501', '/?p=90502'],
    'breadcrumbs-kses': ['/?p=90503', '/?page_id=90504'],
    'search-kses': ['/'],
}
# Fixed-ID wp_block rows for the core/block probes. They are inserted into
# this instance's reference database only for the probe run (and copied to
# the target by the fixture transfer), then removed again.
PATTERNS = {
    90001: ('publish', '', '<!-- wp:paragraph --><p>Synced paragraph.</p><!-- /wp:paragraph -->\n<!-- wp:post-title /-->'),
    90002: ('draft', '', '<!-- wp:paragraph --><p>Draft pattern.</p><!-- /wp:paragraph -->'),
    90003: ('publish', 'secret', '<!-- wp:paragraph --><p>Protected pattern.</p><!-- /wp:paragraph -->'),
    90004: ('publish', '', '<!-- wp:paragraph --><p>Recursive.</p><!-- /wp:paragraph --><!-- wp:block {"ref":90004} /-->'),
    90005: ('publish', '', 'Classic pattern text\n\nwith two paragraphs.'),
    90006: ('publish', '', '<!-- wp:block {"ref":90001} /--><!-- wp:block {"ref":90004} /-->'),
    90007: ('publish', '', '<!-- wp:group {"layout":{"type":"constrained"}} --><div class="wp-block-group"><!-- wp:heading --><h2 class="wp-block-heading">Grouped</h2><!-- /wp:heading --><!-- wp:latest-posts {"postsToShow":2} /--></div><!-- /wp:group -->'),
}
SETUP = {'block': {id: ['wp_block', *row] for id, row in PATTERNS.items()}}
VIDEOS = {
    90101: ['attachment', 'inherit', '', '', {'_wp_attached_file': '2024/01/a.mp4', '_wp_attachment_metadata': {'width': 640, 'height': 360, 'mime_type': 'video/mp4'}}],
    90102: ['attachment', 'inherit', '', '', {'_wp_attachment_metadata': {'width': '640', 'height': 360}}],
    90103: ['attachment', 'inherit', '', '', {'_wp_attachment_metadata': {'width': 0, 'height': 360}}],
    90104: ['attachment', 'inherit', '', ''],
}
SETUP['video'] = VIDEOS
FEATURED_IMAGE_POSTS = {
    90201: ['post', 'publish', '', '<p>Intro</p><img SRC=\'http://127.0.0.1:8081/img.jpg?a=1&amp;b=2\' alt="Hello &hellip;" width=400 width=999 class=\'hero\' style="color:red;;" ismap><img src="http://127.0.0.1:8081/second.jpg" alt="Second">'],
    90202: ['post', 'publish', '', '<p><img src="http://127.0.0.1:8081/a.png" style="border:1px solid red; " data-x="1"></p>'],
    90203: ['post', 'publish', '', '<p><img style alt="bool-style"></p>'],
    90204: ['post', 'publish', '', '<!-- <img src="http://127.0.0.1:8081/comment.jpg"> --><img>'],
    90205: ['post', 'publish', '', '<p>No image here.</p>'],
    90206: ['post', 'publish', '', '<p><img src="http://127.0.0.1:8081/fallback.jpg" alt="Missing thumb"></p>', {'_thumbnail_id': '999999'}],
    90207: ['post', 'publish', '', '<p><img src="javascript:alert(1)" alt="Bad URI"></p>'],
}
SETUP['post-featured-image'] = FEATURED_IMAGE_POSTS
PAGE_LIST_PAGES = {
    90301: ['page', 'publish', '', '<p>Root</p>', {}, 0, 'Root <em>Page</em>'],
    90302: ['page', 'publish', '', '<p>Child</p>', {}, 90301, '<script>bad</script>Child <strong>Page</strong>'],
    90303: ['page', 'publish', '', '<p>Grandchild</p>', {}, 90302, ''],
    90304: ['page', 'draft', '', '<p>Draft parent</p>', {}, 0, 'Draft Parent'],
    90305: ['page', 'publish', '', '<p>Orphan child</p>', {}, 90304, 'Orphan Child'],
}
SETUP['page-list'] = PAGE_LIST_PAGES
READ_MORE_POSTS = {
    90401: ['post', 'publish', '', '<p>Untitled body</p>', {}, 0, ''],
    90402: ['post', 'publish', '', '<p>Zero body</p>', {}, 0, '0'],
    90403: ['post', 'publish', '', '<p>Special body</p>', {}, 0, 'Title & "Quotes" <em>Em</em>'],
    90404: ['post', 'publish', 'secret', '<p>Secret body</p>', {}, 0, 'Locked Post'],
}
SETUP['read-more'] = READ_MORE_POSTS
FOOTNOTES_KSES_POSTS = {
    90501: ['post', 'publish', '', '<p>With notes.</p>', {'footnotes': json.dumps([
        {'id': 'fn-1', 'content': 'See <a href="https://example.com" onclick="evil()">source</a> &amp; <em>note</em><script>x</script>'},
        {'id': 'fn-2', 'content': 'Plain &amp; entity &mdash; &#8212; back\\slash'},
    ])}, 0, 'Footnotes HTML'],
    90502: ['post', 'publish', 'secret', '<p>Locked notes.</p>', {'footnotes': json.dumps([
        {'id': 'fn-lock', 'content': '<strong>Hidden</strong>'},
    ])}, 0, 'Locked Footnotes'],
}
SETUP['footnotes-kses'] = FOOTNOTES_KSES_POSTS
BREADCRUMBS_KSES_POSTS = {
    90503: ['post', 'publish', '', '<p>Body</p>', {}, 0, 'Title <strong>Bold</strong> &amp; <script>x</script><em>Em</em> &mdash; a & b'],
    90504: ['page', 'publish', '', '<p>Page</p>', {}, 0, '<a href="javascript:alert(1)">Link</a> &copy; Page'],
}
SETUP['breadcrumbs-kses'] = BREADCRUMBS_KSES_POSTS


class Mismatch(Exception):
    pass


def probe(name, paths, inputs):
    count = 0
    for markup in BLOCKS[name]:
        # One request per invocation: wp_unique_id() counters persist
        # across the oracle's simulated requests.
        for path in paths.get(name, []):
            inputs.write_text(json.dumps([path]))
            expected = json.loads(runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/theme-blocks-check.php'), str(inputs), markup))
            actual = json.loads(subprocess.check_output([str(runner.BINARY), 'query-check', '--block', markup, '--config', str(runner.target_config()), str(inputs)], text=True))
            if expected != actual:
                print(markup, path)
                print('\n'.join(difflib.unified_diff(json.dumps(expected, indent=2, ensure_ascii=False).splitlines(), json.dumps(actual, indent=2, ensure_ascii=False).splitlines(), fromfile='reference', tofile='wprs'))[:12000])
                raise Mismatch(name)
            count += 1
    return count


def main(names):
    paths = UNIT_PATHS if instance.FAMILY == 'unit' else PATHS
    count = 0
    with tempfile.TemporaryDirectory(prefix='dynamic-block-probes-', dir=runner.LOCAL) as scratch:
        inputs = Path(scratch) / 'paths.json'
        for name in names:
            setup = SETUP.get(name)
            if setup:
                runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/probe-posts.php'), 'insert', json.dumps(setup))
                runner.transfer()
            try:
                count += probe(name, paths, inputs)
            except Mismatch:
                return 1
            finally:
                if setup:
                    runner.native.wp('eval-file', str(runner.ROOT / 'harness/php/probe-posts.php'), 'delete', json.dumps(setup))
                    runner.transfer()
    print(f'Dynamic block probes ({", ".join(names)}): {count}/{count} pass (exact markup, styles and generated CSS)')
    return 0


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:] or list(BLOCKS)))
