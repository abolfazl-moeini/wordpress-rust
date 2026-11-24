"""Live block-template resolution evidence against the pinned PHP oracle."""
import json
import os
import re
import subprocess

from template_tags_check import cases as template_tags_cases


def cases(native, root, local, binary, config, selected):
    suite = 'theme:templates'
    if selected is not None and selected != suite:
        return []
    corpus = json.loads((local / 'corpus.json').read_text())
    names = {'home', 'post-published', 'post-second', 'post-third', 'post-private',
             'post-draft', 'post-future', 'post-password', 'post-page', 'category',
             'tag', 'author', 'date', 'search', 'page-two', '404', 'canonical', 'malformed'}
    paths = [row['path'] for row in corpus['cases'] if row['id'].removeprefix('http:') in names]
    inputs = local / 'theme-inputs.json'
    inputs.write_text(json.dumps(paths))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-check.php'), str(inputs)))
    result = subprocess.run([str(binary), 'query-check', '--templates', '--config', str(config), str(inputs)],
                            text=True, capture_output=True, timeout=60)
    if result.returncode:
        raise RuntimeError('Theme probe failed: ' + result.stderr)
    actual = json.loads(result.stdout)
    differences = [{'reference': want, 'wprs': got} for want, got in zip(expected, actual) if want != got]
    return [{'id': suite, 'kind': 'theme',
             'passed': len(actual) == len(expected) == len(names) and not differences,
             'programs': len(expected), 'differences': differences}]


def block_cases(native, root, local, binary, config, selected):
    return (dynamic_block_cases(native, root, local, binary, config, selected) + widget_block_cases(native, root, local, binary, config, selected)
            + media_block_cases(native, root, local, binary, config, selected)
            + post_meta_block_cases(native, root, local, binary, config, selected)
            + navigation_color_cases(native, root, local, binary, config, selected)
            + navigation_link_cases(native, root, local, binary, config, selected)
            + gallery_dynamic_cases(native, root, local, binary, config, selected)
            + static_block_cases(native, root, local, binary, config, selected)
            + site_block_cases(native, root, local, binary, config, selected)
            + rss_block_cases(native, root, local, binary, config, selected)
            + custom_css_block_cases(native, root, local, binary, config, selected)
            + block_settings_cases(native, root, local, binary, config, selected)
            + block_supports_cases(native, root, local, binary, config, selected)
            + template_tags_cases(native, root, local, binary, config, selected))


# Widget-style dynamic blocks (archives, categories, calendar, tag cloud,
# latest comments, social links): render callbacks and their block supports.
WIDGET_BLOCK_PATHS = ['/', '/?p=5', '/?page_id=12', '/?cat=2', '/?tag=wprs-tag', '/?m=202402', '/?m=2024', '/?p=999999999']
WIDGET_BLOCKS = [
    '<!-- wp:archives /-->',
    '<!-- wp:archives {"showPostCounts":true,"type":"yearly"} /-->',
    '<!-- wp:archives {"type":"daily","showLabel":false} /-->',
    '<!-- wp:archives {"type":"weekly","showPostCounts":true} /-->',
    '<!-- wp:archives {"type":"postbypost"} /-->',
    '<!-- wp:archives {"displayAsDropdown":true} /-->',
    '<!-- wp:archives {"displayAsDropdown":true,"showLabel":false,"showPostCounts":true,"type":"yearly"} /-->',
    '<!-- wp:archives {"className":"custom","anchor":"arch","fontSize":"small","style":{"color":{"text":"#112233"},"spacing":{"padding":{"top":"1rem"}}}} /-->',
    '<!-- wp:categories /-->',
    '<!-- wp:categories {"showHierarchy":true,"showPostCounts":true} /-->',
    '<!-- wp:categories {"showOnlyTopLevel":true,"showEmpty":true} /-->',
    '<!-- wp:categories {"displayAsDropdown":true} /-->',
    '<!-- wp:categories {"displayAsDropdown":true,"showEmpty":true,"showLabel":false,"showPostCounts":true} /-->',
    '<!-- wp:categories {"taxonomy":"post_tag"} /-->',
    '<!-- wp:categories {"taxonomy":"post_tag","displayAsDropdown":true,"showEmpty":true} /-->',
    '<!-- wp:categories {"className":"custom","style":{"typography":{"fontWeight":"300"},"color":{"background":"#eeeeee"}}} /-->',
    '<!-- wp:calendar /-->',
    '<!-- wp:calendar {"month":2,"year":2024} /-->',
    '<!-- wp:calendar {"month":7,"year":2021} /-->',
    '<!-- wp:calendar {"className":"custom","backgroundColor":"base","textColor":"contrast","style":{"elements":{"link":{"color":{"text":"#ff0000"}}}}} /-->',
    '<!-- wp:calendar {"style":{"color":{"background":"#123456","text":"#fedcba"}}} /-->',
    '<!-- wp:tag-cloud /-->',
    '<!-- wp:tag-cloud {"numberOfTags":5,"showTagCounts":true} /-->',
    '<!-- wp:tag-cloud {"taxonomy":"category","smallestFontSize":"10px","largestFontSize":"20px"} /-->',
    '<!-- wp:tag-cloud {"smallestFontSize":"1em","largestFontSize":"3em","className":"is-style-outline"} /-->',
    '<!-- wp:tag-cloud {"taxonomy":"missing"} /-->',
    '<!-- wp:latest-comments /-->',
    '<!-- wp:latest-comments {"commentsToShow":3,"displayAvatar":false,"displayDate":false,"displayExcerpt":false} /-->',
    '<!-- wp:latest-comments {"commentsToShow":2,"displayContent":"full"} /-->',
    '<!-- wp:latest-comments {"displayContent":"none","className":"custom","style":{"spacing":{"margin":{"top":"2rem"}}}} /-->',
    '<!-- wp:social-links --><ul class="wp-block-social-links"><!-- wp:social-link {"url":"http://example.test/feed","service":"feed"} /--><!-- wp:social-link {"url":"mailto:a@example.test","service":"mail"} /--></ul><!-- /wp:social-links -->',
    '<!-- wp:social-links {"openInNewTab":true,"showLabels":true,"size":"has-large-icon-size","className":"is-style-logos-only"} --><ul class="wp-block-social-links has-large-icon-size has-visible-labels is-style-logos-only"><!-- wp:social-link {"url":"https://wordpress.org","service":"wordpress","label":"WP <em>site</em>"} /--><!-- wp:social-link {"url":"example.test/x","service":"x","rel":"me"} /--><!-- wp:social-link {"service":"github"} /--></ul><!-- /wp:social-links -->',
    '<!-- wp:social-links {"iconColor":"contrast","iconColorValue":"#111111","iconBackgroundColor":"base","iconBackgroundColorValue":"#ffffff","layout":{"type":"flex","justifyContent":"center"}} --><ul class="wp-block-social-links has-icon-color has-icon-background-color"><!-- wp:social-link {"url":"https://example.test","service":"chain"} /--><!-- wp:social-link {"url":"https://example.test/u","service":"unknownservice"} /--></ul><!-- /wp:social-links -->',
]


# Media blocks (cover featured-image backgrounds, media-text, gallery, image,
# video, file). The fixture's thumbnails sit on drafts, so the runs are logged
# in as the administrator, plus a logged-out pass where the drafts 404.
MEDIA_BLOCK_PATHS = ['/', '/?p=5', '/?name=wprs-thumb-unattached', '/?name=wprs-thumb-private', '/?name=wprs-thumb-missing', '/?name=wprs-thumb-post']
_COVER = ('<!-- wp:cover {attrs} --><div class="wp-block-cover"><span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span>'
          '<div class="wp-block-cover__inner-container"><!-- wp:paragraph --><p>Over the image</p><!-- /wp:paragraph --></div></div><!-- /wp:cover -->')
_MEDIA_TEXT = ('<!-- wp:media-text {attrs} --><div class="wp-block-media-text is-stacked-on-mobile"><figure class="wp-block-media-text__media"></figure>'
               '<div class="wp-block-media-text__content"><!-- wp:paragraph --><p>Beside the media.</p><!-- /wp:paragraph --></div></div><!-- /wp:media-text -->')
_IMAGE = ('<!-- wp:image {{"id":{id},"sizeSlug":"large","linkDestination":"none"}} --><figure class="wp-block-image size-large">'
          '<img src="http://127.0.0.1:8081/{id}.jpg" alt="" class="wp-image-{id}"/></figure><!-- /wp:image -->')


def _gallery(attrs, images=None, caption=''):
    return ('<!-- wp:gallery ' + json.dumps(attrs) + ' --><figure class="wp-block-gallery has-nested-images columns-default is-cropped">'
            + (images if images is not None else _IMAGE.format(id=12) + _IMAGE.format(id=13)) + caption + '</figure><!-- /wp:gallery -->')


MEDIA_BLOCKS = [
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"dimRatio":50}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"focalPoint":{"x":0.25,"y":0.755},"sizeSlug":"large"}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"focalPoint":{"x":-0.001,"y":1}}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"hasParallax":true}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"isRepeated":true,"focalPoint":{"x":0.1,"y":0.2}}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"hasParallax":true,"isRepeated":true,"sizeSlug":"thumbnail"}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"backgroundType":"video"}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":"yes"}'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true}').replace('wp-block-cover__inner-container', 'inner'),
    _COVER.replace('{attrs}', '{"useFeaturedImage":true,"className":"custom","style":{"spacing":{"padding":{"top":"2rem"}},"border":{"radius":"8px"}}}'),
    _MEDIA_TEXT.replace('{attrs}', '{"useFeaturedImage":true}'),
    _MEDIA_TEXT.replace('{attrs}', '{"useFeaturedImage":true,"mediaPosition":"right"}').replace(' is-stacked-on-mobile', ' has-media-on-the-right is-stacked-on-mobile'),
    _MEDIA_TEXT.replace('{attrs}', '{"useFeaturedImage":true,"imageFill":true,"focalPoint":{"x":0.25,"y":0.755}}').replace(' is-stacked-on-mobile', ' is-stacked-on-mobile is-image-fill'),
    _MEDIA_TEXT.replace('{attrs}', '{"useFeaturedImage":true,"mediaSizeSlug":"thumbnail"}'),
    _MEDIA_TEXT.replace('{attrs}', '{"mediaType":"image"}'),
    _gallery({'linkTo': 'none'}),
    _gallery({'columns': 2, 'linkTo': 'none'}),
    _gallery({'style': {'spacing': {'blockGap': '1rem'}}}),
    _gallery({'style': {'spacing': {'blockGap': {'left': 'var:preset|spacing|30', 'top': '2px'}}}}),
    _gallery({'align': 'wide', 'className': 'custom', 'imageCrop': False}, None, '<figcaption class="blocks-gallery-caption wp-element-caption">Gallery caption</figcaption>'),
    _gallery({'backgroundColor': 'base', 'style': {'border': {'width': '2px'}, 'spacing': {'padding': {'top': '1rem'}}}}),
    _gallery({}, ''),
    _IMAGE.format(id=12).replace('</figure>', '<figcaption class="wp-element-caption">Caption</figcaption></figure>'),
    _IMAGE.format(id=28).replace('"linkDestination":"none"', '"linkDestination":"none","style":{"border":{"radius":"4px"},"shadow":"var:preset|shadow|natural"}'),
    '<!-- wp:video {"id":999999} --><figure class="wp-block-video"><video controls src="http://127.0.0.1:8081/a.mp4"></video></figure><!-- /wp:video -->',
    '<!-- wp:video --><figure class="wp-block-video"><video controls src="http://127.0.0.1:8081/a.mp4"></video><figcaption class="wp-element-caption">Clip</figcaption></figure><!-- /wp:video -->',
    '<!-- wp:file {"id":28,"href":"http://127.0.0.1:8081/a.pdf"} --><div class="wp-block-file"><a id="wp-block-file--media-1" href="http://127.0.0.1:8081/a.pdf">a</a><a href="http://127.0.0.1:8081/a.pdf" class="wp-block-file__button wp-element-button" download aria-describedby="wp-block-file--media-1">Download</a></div><!-- /wp:file -->',
    '<!-- wp:audio --><figure class="wp-block-audio"><audio controls src="http://127.0.0.1:8081/a.mp3"></audio></figure><!-- /wp:audio -->',
]


# Post and term meta blocks (comment count and link, time to read, author
# biography, term name and count, query total, home link) with block supports,
# on their own and inside a query loop.
POST_META_PATHS = ['/', '/?p=5', '/?p=6', '/?page_id=12', '/?cat=2', '/?tag=wprs-tag', '/?paged=2', '/?p=999999999']
_LOOP = '<!-- wp:query {"queryId":9,"query":{"perPage":3,"postType":"post","inherit":false}} --><!-- wp:post-template -->{inner}<!-- /wp:post-template --><!-- /wp:query -->'
POST_META_BLOCKS = [
    '<!-- wp:post-comments-count /-->',
    '<!-- wp:post-comments-count {"textAlign":"center","className":"custom","fontSize":"small","style":{"color":{"text":"#112233","background":"#eeeeee"},"spacing":{"padding":{"top":"1rem"}}}} /-->',
    _LOOP.replace("{inner}", '<!-- wp:post-comments-count {"style":{"typography":{"fontWeight":"700"}}} /-->'),
    '<!-- wp:post-comments-link /-->',
    '<!-- wp:post-comments-link {"textAlign":"right","backgroundColor":"base","textColor":"contrast","style":{"typography":{"lineHeight":"2"},"border":{"width":"1px"}}} /-->',
    '<!-- wp:post-comments-link {"style":{"elements":{"link":{"color":{"text":"#ff0000"}}}}} /-->',
    _LOOP.replace("{inner}", '<!-- wp:post-comments-link {"fontSize":"large"} /-->'),
    '<!-- wp:post-time-to-read {"textAlign":"center","fontSize":"small","style":{"color":{"text":"#123456"},"spacing":{"margin":{"top":"1rem"}}}} /-->',
    _LOOP.replace("{inner}", '<!-- wp:post-time-to-read {"displayMode":"words","className":"custom","style":{"typography":{"letterSpacing":"1px"}}} /-->'),
    '<!-- wp:post-author-biography /-->',
    '<!-- wp:post-author-biography {"textAlign":"center","className":"custom","backgroundColor":"base","style":{"spacing":{"padding":{"left":"2rem"}},"typography":{"fontStyle":"italic"}}} /-->',
    _LOOP.replace("{inner}", '<!-- wp:post-author-biography {"fontSize":"small"} /-->'),
    '<!-- wp:term-name {"textColor":"contrast","fontSize":"large","style":{"spacing":{"padding":{"top":"1rem"}}}} /-->',
    '<!-- wp:term-name {"isLink":true,"level":3,"style":{"color":{"background":"#eeeeee"},"typography":{"fontWeight":"300"}}} /-->',
    '<!-- wp:term-count {"bracketType":"square","className":"custom","style":{"color":{"text":"#112233"},"typography":{"lineHeight":"1.5"}}} /-->',
    '<!-- wp:query {"queryId":3,"query":{"inherit":true}} --><!-- wp:query-total {"className":"custom","fontSize":"small","style":{"color":{"text":"#112233"}}} /--><!-- /wp:query -->',
    '<!-- wp:query {"queryId":4,"query":{"perPage":2,"postType":"post","inherit":false}} --><!-- wp:query-total {"displayType":"range-display","style":{"spacing":{"margin":{"top":"1rem"}}}} /--><!-- /wp:query -->',
    '<!-- wp:home-link {"label":"Start"} /-->',
    '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:home-link {"label":"Home","className":"custom"} /--><!-- wp:navigation-link {"label":"Blog","url":"#"} /--><!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","textColor":"contrast","backgroundColor":"base"} --><!-- wp:home-link /--><!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","style":{"color":{"text":"#123456","background":"#fedcba"}}} --><!-- wp:home-link {"label":"Start","fontSize":"small"} /--><!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","textColor":"contrast","style":{"color":{"background":"#fedcba"},"typography":{"fontWeight":"300"}}} --><!-- wp:home-link /--><!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","customTextColor":"#abcdef","customBackgroundColor":"#010203","fontSize":"small","layout":{"type":"flex","justifyContent":"center"}} --><!-- wp:home-link /--><!-- wp:navigation-link {"label":"Blog","url":"#"} /--><!-- /wp:navigation -->',
]


def post_meta_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:post-meta-blocks'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, POST_META_PATHS, [(0, block) for block in POST_META_BLOCKS])]


# Responsive navigation colours: block_core_navigation_build_css_colors text,
# background and overlay halves on the responsive (overlay) container.
NAVIGATION_COLOR_PATHS = ['/', '/?p=5', '/?page_id=12', '/?cat=2']
_NAV_ITEMS = '<!-- wp:home-link /--><!-- wp:navigation-link {"label":"Blog","url":"#"} /-->'
# A plain submenu, a coloured one with a nested coloured submenu, and a later
# coloured submenu without children: the first submenu with children turns on
# colour support for the rest of the request.
_SUBMENUS = ('<!-- wp:navigation-submenu {"label":"First","url":"#a","textColor":"contrast"} --><!-- wp:navigation-link {"label":"One","url":"#1"} /--><!-- /wp:navigation-submenu -->'
             '<!-- wp:navigation-submenu {"label":"Second","url":"#b","backgroundColor":"base","style":{"color":{"text":"#abcdef"}}} --><!-- wp:navigation-submenu {"label":"Nested","url":"#n","style":{"color":{"background":"#010203"}}} --><!-- wp:navigation-link {"label":"Two","url":"#2"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation-submenu -->'
             '<!-- wp:navigation-submenu {"label":"Third","url":"#c","textColor":"base","customClassName":"x"} /-->')
NAVIGATION_COLOR_BLOCKS = [
    '<!-- wp:navigation {"textColor":"contrast","backgroundColor":"base"} -->' + _NAV_ITEMS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"customTextColor":"#abcdef","customBackgroundColor":"#010203","fontSize":"small"} -->' + _NAV_ITEMS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"always","overlayTextColor":"contrast","overlayBackgroundColor":"base"} -->' + _NAV_ITEMS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"customOverlayTextColor":"#112233","customOverlayBackgroundColor":"#fefefe","layout":{"type":"flex","justifyContent":"right","orientation":"vertical"}} -->' + _NAV_ITEMS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayTextColor":"contrast","customOverlayBackgroundColor":"#fefefe","textColor":"base","customBackgroundColor":"#000000","hasIcon":false} -->' + _NAV_ITEMS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"customOverlayTextColor":"red; position: fixed","style":{"color":{"text":"#123456","background":"#fedcba"},"typography":{"fontWeight":"300"},"spacing":{"blockGap":"2rem"}}} -->' + _NAV_ITEMS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"isResponsive":true,"textColor":"contrast","overlayBackgroundColor":"base","className":"custom"} -->' + _NAV_ITEMS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayTextColor":"contrast","overlayBackgroundColor":"base"} -->' + _SUBMENUS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"customOverlayTextColor":"#112233","customOverlayBackgroundColor":"#fefefe","openSubmenusOnClick":true} -->' + _SUBMENUS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayTextColor":"contrast","customOverlayBackgroundColor":"#fefefe","textColor":"base"} -->' + _SUBMENUS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never"} -->' + _SUBMENUS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","customOverlayTextColor":"#112233","overlayBackgroundColor":"base","showSubmenuIcon":false} -->' + _SUBMENUS + '<!-- /wp:navigation -->',
]


def navigation_color_cases(native, root, local, binary, config, selected):
    suite = 'theme:navigation-colors'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, NAVIGATION_COLOR_PATHS, [(0, block) for block in NAVIGATION_COLOR_BLOCKS])]


# render_block_core_navigation_link: link attributes, the active item
# (id + kind against the queried object), URL decoding, descriptions,
# submenus of links and typography supports. Non-responsive navigations keep
# the markup free of wp_unique_id modal ids.
NAVIGATION_LINK_PATHS = ['/', '/?p=5', '/?page_id=12', '/?cat=2']
_LINKS = ('<!-- wp:navigation-link {"label":"Post","type":"post","id":5,"url":"/?p=5","kind":"post-type"} /-->'
          '<!-- wp:navigation-link {"label":"Page","type":"page","id":12,"url":"/?page_id=12"} /-->'
          '<!-- wp:navigation-link {"label":"Cat","type":"category","id":2,"url":"/?cat=2","kind":"taxonomy"} /-->'
          '<!-- wp:navigation-link {"label":"Wrong kind","id":2,"url":"/?cat=2","kind":"post-type"} /-->'
          '<!-- wp:navigation-link {"label":"Custom","id":5,"url":"https://example.com/","kind":"custom"} /-->'
          '<!-- wp:navigation-link {"label":"<strong>Bold</strong> <script>x</script>","url":"https://example.com/?q=caf%C3%A9&r=a b","opensInNewTab":true,"rel":"noopener \\"x\\"","title":"T <i>"} /-->'
          '<!-- wp:navigation-link {"label":"Nofollow","url":"https://example.com/plain?x=1","nofollow":true,"description":"About <em>us</em>"} /-->'
          '<!-- wp:navigation-link {"label":"","url":"#empty"} /-->'
          '<!-- wp:navigation-link {"label":"0","url":"#zero"} /-->'
          '<!-- wp:navigation-link {"label":"No URL","description":"0"} /-->')
_STYLED = ('<!-- wp:navigation-link {"label":"Styled","url":"#s","fontSize":"small","className":"one two","anchor":"nav-anchor","style":{"typography":{"lineHeight":"1.5","fontStyle":"italic","fontWeight":"700","textTransform":"uppercase","textDecoration":"underline","letterSpacing":"2px"}}} /-->'
           '<!-- wp:navigation-link {"label":"Sized","url":"#t","style":{"typography":{"fontSize":"19px"}},"fontFamily":"heading"} /-->')
_PARENT = ('<!-- wp:navigation-link {"label":"Parent","url":"#p","id":5,"kind":"post-type"} -->'
           '<!-- wp:navigation-link {"label":"Child","url":"#c"} /-->'
           '<!-- wp:navigation-link {"label":"Child two","url":"#c2","description":"Deep"} -->'
           '<!-- wp:navigation-link {"label":"Grandchild","url":"#g"} /-->'
           '<!-- /wp:navigation-link -->'
           '<!-- /wp:navigation-link -->'
           '<!-- wp:navigation-link {"label":"Empty parent","url":"#e"} --><!-- wp:navigation-link {"label":"","url":"#x"} /--><!-- /wp:navigation-link -->')
NAVIGATION_LINK_BLOCKS = [
    '<!-- wp:navigation {"overlayMenu":"never"} -->' + _LINKS + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","textColor":"contrast"} -->' + _STYLED + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never"} -->' + _PARENT + '<!-- /wp:navigation -->',
    '<!-- wp:navigation {"overlayMenu":"never","showSubmenuIcon":false,"openSubmenusOnClick":true} -->' + _PARENT + '<!-- /wp:navigation -->',
]


def navigation_link_cases(native, root, local, binary, config, selected):
    suite = 'theme:navigation-link'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, NAVIGATION_LINK_PATHS, [(0, block) for block in NAVIGATION_LINK_BLOCKS])]


# Dynamic galleries (dynamicContent, core/attached-media): the images attached
# to the current post rendered as core/image blocks. Post 16 (private, shown
# to the administrator) has an attached image; the other paths have none.
GALLERY_DYNAMIC_PATHS = ['/', '/?p=5', '/?p=16', '/?p=20']
_DYNAMIC = '<!-- wp:gallery {attrs} -->{content}<!-- /wp:gallery -->'
GALLERY_DYNAMIC_BLOCKS = [
    _DYNAMIC.format(attrs='{"dynamicContent":{"source":"core/attached-media"}}', content=''),
    _DYNAMIC.format(attrs='{"dynamicContent":{"source":"core/attached-media","args":{"orderBy":"title","order":"asc"}},"linkTo":"media","linkTarget":"_blank","columns":3}',
                    content='<figcaption class="blocks-gallery-caption wp-element-caption">Attached</figcaption>'),
    _DYNAMIC.format(attrs='{"dynamicContent":{"source":"core/attached-media","args":{"orderBy":"menu_order","order":"sideways"}},"linkTo":"attachment","sizeSlug":"thumbnail","imageCrop":false,"aspectRatio":"4/3"}', content=''),
    _DYNAMIC.format(attrs='{"dynamicContent":{"source":"core/attached-media"},"linkTo":"file","align":"wide","className":"custom","style":{"spacing":{"blockGap":"1rem"}},"backgroundColor":"base"}', content=''),
    _DYNAMIC.format(attrs='{"dynamicContent":{"source":"core/unknown"}}', content='<figcaption class="blocks-gallery-caption wp-element-caption">Dropped</figcaption>'),
    _DYNAMIC.format(attrs='{"dynamicContent":{"source":"core/attached-media"},"aspectRatio":"16/9;color:red"}', content=''),
]


def gallery_dynamic_cases(native, root, local, binary, config, selected):
    suite = 'theme:gallery-dynamic'
    if selected is not None and selected != suite:
        return []
    runs = [(1, block) for block in GALLERY_DYNAMIC_BLOCKS] + [(0, GALLERY_DYNAMIC_BLOCKS[0])]
    return [_probe_blocks(native, root, local, binary, config, suite, GALLERY_DYNAMIC_PATHS, runs)]


# Static blocks (no render callback): what reaches them on the front end is
# the render_block filters (block supports, custom CSS, visibility) plus the
# render_block_core/details fetchpriority filter and the shortcode callback.
STATIC_BLOCK_PATHS = ['/', '/?p=5']
_DETAILS_IMG = '<img src="http://127.0.0.1:8081/a.jpg" alt=""/><img src="http://127.0.0.1:8081/b.jpg" alt="" fetchpriority="high"/>'
STATIC_BLOCKS = [
    '<!-- wp:code --><pre class="wp-block-code"><code>let x = 1 &lt; 2;</code></pre><!-- /wp:code -->',
    '<!-- wp:code {"fontSize":"small","style":{"typography":{"lineHeight":"1.4","fontWeight":"700"},"border":{"width":"1px","radius":"4px"},"spacing":{"padding":{"top":"1rem"}}}} --><pre class="wp-block-code has-border-color has-small-font-size" style="border-width:1px;border-radius:4px;padding-top:1rem;font-weight:700;line-height:1.4"><code>x</code></pre><!-- /wp:code -->',
    '<!-- wp:preformatted {"backgroundColor":"base","textColor":"contrast"} --><pre class="wp-block-preformatted has-contrast-color has-base-background-color has-text-color has-background">Text\n  indented</pre><!-- /wp:preformatted -->',
    '<!-- wp:preformatted {"style":{"typography":{"fontSize":"19px"}}} --><pre class="wp-block-preformatted" style="font-size:19px">Fluid</pre><!-- /wp:preformatted -->',
    '<!-- wp:verse {"style":{"elements":{"link":{"color":{"text":"#ff0000"}}}}} --><pre class="wp-block-verse has-link-color">Line <a href="#">link</a></pre><!-- /wp:verse -->',
    '<!-- wp:pullquote --><figure class="wp-block-pullquote"><blockquote><p>Quote</p><cite>Who</cite></blockquote></figure><!-- /wp:pullquote -->',
    '<!-- wp:pullquote {"align":"wide","className":"is-style-plain","style":{"elements":{"link":{"color":{"text":"#00ff00"}}},"border":{"width":"2px"}}} --><figure class="wp-block-pullquote alignwide is-style-plain has-link-color" style="border-width:2px"><blockquote><p>Q <a href="#">l</a></p></blockquote></figure><!-- /wp:pullquote -->',
    '<!-- wp:spacer --><div style="height:100px" aria-hidden="true" class="wp-block-spacer"></div><!-- /wp:spacer -->',
    '<!-- wp:spacer {"height":"var:preset|spacing|50","style":{"spacing":{"margin":{"top":"0","bottom":"0"}}}} --><div style="margin-top:0;margin-bottom:0;height:var(--wp--preset--spacing--50)" aria-hidden="true" class="wp-block-spacer"></div><!-- /wp:spacer -->',
    '<!-- wp:table --><figure class="wp-block-table"><table class="has-fixed-layout"><tbody><tr><td>a</td><td>b</td></tr></tbody></table><figcaption class="wp-element-caption">Cap</figcaption></figure><!-- /wp:table -->',
    '<!-- wp:table {"className":"is-style-stripes","backgroundColor":"base","style":{"border":{"width":"1px"}}} --><figure class="wp-block-table is-style-stripes"><table class="has-base-background-color has-background" style="border-width:1px"><thead><tr><th>h</th></tr></thead><tbody><tr><td>c</td></tr></tbody></table></figure><!-- /wp:table -->',
    '<!-- wp:details --><details class="wp-block-details"><summary>More</summary><!-- wp:paragraph --><p>Hidden</p><!-- /wp:paragraph --></details><!-- /wp:details -->',
    '<!-- wp:details --><details class="wp-block-details"><summary>Pics</summary><!-- wp:html -->' + _DETAILS_IMG + '<!-- /wp:html --></details><!-- /wp:details -->',
    '<!-- wp:details {"showContent":true} --><details class="wp-block-details" open><summary>Open</summary><!-- wp:html -->' + _DETAILS_IMG + '<!-- /wp:html --></details><!-- /wp:details -->',
    '<!-- wp:details {"style":{"elements":{"link":{"color":{"text":"#0000ff"}}},"spacing":{"blockGap":"2rem"}},"layout":{"type":"flex","orientation":"vertical"}} --><details class="wp-block-details has-link-color"><summary>Flex</summary><!-- wp:paragraph --><p><a href="#">x</a></p><!-- /wp:paragraph --></details><!-- /wp:details -->',
    '<!-- wp:html --><div class="raw">5 < 6 &amp; <b>bold</b></div><!-- /wp:html -->',
    '<!-- wp:more --><!--more--><!-- /wp:more -->',
    '<!-- wp:more {"customText":"Keep reading","noTeaser":true} --><!--more Keep reading--><!--noteaser--><!-- /wp:more -->',
    '<!-- wp:nextpage --><!--nextpage--><!-- /wp:nextpage -->',
    '<!-- wp:shortcode -->[gallery ids="1"]\n\nSecond paragraph<!-- /wp:shortcode -->',
    '<!-- wp:freeform --><p>Classic <em>content</em></p><!-- /wp:freeform -->',
    '<p>Classic outside a block</p>\n\nSecond line',
    '<!-- wp:missing {"originalName":"acme/gone","originalContent":"<div>gone</div>"} --><div>gone</div><!-- /wp:missing -->',
    '<!-- wp:text-columns {"columns":2} --><div class="wp-block-text-columns alignundefined columns-2"><div class="wp-block-column"><p>A</p></div><div class="wp-block-column"><p>B</p></div></div><!-- /wp:text-columns -->',
]


def static_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:static-blocks'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, STATIC_BLOCK_PATHS, [(0, block) for block in STATIC_BLOCKS])]


# 7.x site blocks: breadcrumbs (render_block_core_breadcrumbs over the
# template hierarchy), icon, terms-query/term-template, and the static math
# block, on the paths their branches read.
SITE_BLOCK_PATHS = ['/', '/?paged=2', '/?p=1', '/?p=5', '/?p=11', '/?page_id=2', '/?page_id=12', '/?cat=1', '/?cat=2',
                    '/?cat=1&paged=2', '/?tag=wprs-tag', '/?m=2024', '/?m=202402', '/?m=20240229',
                    '/?year=2024&monthnum=2&day=29', '/?s=Harness', '/?s=zzznomatch&paged=2', '/?p=999',
                    '/?author=1', '/?p=1&page=2']


def _site_block(name, attrs=None):
    return f'<!-- wp:{name} ' + json.dumps(attrs) + ' /-->' if attrs else f'<!-- wp:{name} /-->'


def _terms_query(query, template):
    return ('<!-- wp:terms-query %s --><div class="wp-block-terms-query"><!-- wp:term-template %s --><!-- wp:term-name {"isLink":true} /-->'
            '<!-- wp:term-count /--><!-- /wp:term-template --></div><!-- /wp:terms-query -->') % (json.dumps(query), json.dumps(template))


def _term_query(taxonomy, order_by, per_page=10, hide_empty=False, inherit=False, order='asc'):
    return {'termQuery': {'perPage': per_page, 'taxonomy': taxonomy, 'order': order, 'orderBy': order_by, 'include': [],
                          'hideEmpty': hide_empty, 'showNested': False, 'inherit': inherit}}


SITE_BLOCKS = [
    _site_block('breadcrumbs'),
    _site_block('breadcrumbs', {'showOnHomePage': True}),
    _site_block('breadcrumbs', {'showHomeItem': False}),
    _site_block('breadcrumbs', {'showCurrentItem': False}),
    _site_block('breadcrumbs', {'showHomeItem': False, 'showCurrentItem': False, 'showOnHomePage': True}),
    _site_block('breadcrumbs', {'separator': '\\ "x" >'}),
    _site_block('breadcrumbs', {'separator': 5, 'prefersTaxonomy': True}),
    _site_block('breadcrumbs', {'align': 'wide', 'className': 'custom', 'anchor': 'crumbs'}),
    _site_block('breadcrumbs', {'fontSize': 'small', 'style': {'spacing': {'padding': {'top': '1rem'}}, 'color': {'text': '#112233'}}}),
    _site_block('icon'),
    _site_block('icon', {'icon': ''}),
    _site_block('icon', {'flipHorizontal': True}),
    _terms_query({}, {}),
    _terms_query(_term_query('category', 'count', per_page=1, hide_empty=True, order='desc'), {}),
    _terms_query(_term_query('post_tag', 'name'), {'className': 'custom'}),
    _terms_query(_term_query('category', 'name', inherit=True), {}),
    _terms_query(_term_query('nonexistent', 'name', hide_empty=True), {}),
    _terms_query({}, {'style': {'elements': {'link': {'color': {'text': '#ff0000'}}}}, 'align': 'wide'}),
    _site_block('term-template'),
    '<!-- wp:math {"latex":"x^2","mathML":"<semantics><msup><mi>x</mi><mn>2</mn></msup></semantics>"} --><div class="wp-block-math"><math display="block"><semantics><msup><mi>x</mi><mn>2</mn></msup></semantics></math></div><!-- /wp:math -->',
    '<!-- wp:math {"backgroundColor":"base","style":{"border":{"width":"1px"},"spacing":{"padding":{"top":"1rem"}}}} --><div class="wp-block-math has-base-background-color has-background" style="border-width:1px;padding-top:1rem"><math display="block"><mi>y</mi></math></div><!-- /wp:math -->',
]


def site_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:site-blocks'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, SITE_BLOCK_PATHS, [(0, block) for block in SITE_BLOCKS])]


# render_block_core_rss on the paths that need no feed data: an empty feed URL
# (fetch_feed('') has no items), other hosts while WP_HTTP_BLOCK_EXTERNAL
# blocks the fetch, and core/page-list-item (registered, no render callback).
RSS_BLOCK_PATHS = ['/', '/?p=5', '/?page_id=12']
RSS_BLOCKS = [
    _site_block('rss'),
    _site_block('rss', {'feedURL': ''}),
    _site_block('rss', {'feedURL': 'https://example.com/feed/'}),
    _site_block('rss', {'feedURL': 'https://example.com'}),
    _site_block('rss', {'feedURL': 'http://example.org/?feed=rss2&cat=3', 'blockLayout': 'grid', 'columns': 3,
                        'displayDate': True, 'displayAuthor': True, 'displayExcerpt': True}),
    _site_block('rss', {'feedURL': 'https://wordpress.org/news/feed/', 'itemsToShow': 2, 'openInNewTab': True,
                        'rel': 'nofollow', 'className': 'my-feed', 'align': 'wide'}),
    _site_block('page-list-item', {'id': 2, 'label': 'Sample Page', 'link': '/?page_id=2', 'title': 'Sample Page'}),
]


def rss_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:rss-blocks'
    if selected is not None and selected != suite:
        return []
    import instance
    base = instance.reference_base().rstrip('/')
    rss2 = f'{base}/?feed=rss2'
    atom = f'{base}/?feed=atom'
    blocks = list(RSS_BLOCKS) + [
        _site_block('rss', {'feedURL': base}),
        _site_block('rss', {'feedURL': f'{base}/'}),
        _site_block('rss', {'feedURL': rss2}),
        _site_block('rss', {'feedURL': rss2, 'itemsToShow': 2, 'displayDate': True,
                            'displayAuthor': True, 'displayExcerpt': True, 'excerptLength': 10}),
        _site_block('rss', {'feedURL': rss2, 'blockLayout': 'grid', 'columns': 3,
                            'openInNewTab': True, 'rel': 'noopener nofollow',
                            'className': 'custom-rss', 'align': 'wide', 'anchor': 'my-rss'}),
        _site_block('rss', {'feedURL': atom, 'itemsToShow': 3, 'displayDate': True,
                            'displayAuthor': True, 'displayExcerpt': True}),
        _site_block('rss', {'feedURL': 'http://127.0.0.1:9999/?feed=rss2'}),
    ]
    try:
        return [_probe_blocks(native, root, local, binary, config, suite, RSS_BLOCK_PATHS,
                              [(0, block) for block in blocks])]
    finally:
        # SimplePie caches fetched feeds in _site_transient_feed_* options on
        # the reference DB; clear them so subsequent suites see the pristine DB.
        native.wp('eval',
                  "global $wpdb; $wpdb->query(\"DELETE FROM {$wpdb->options} "
                  "WHERE option_name LIKE '_site_transient_feed_%' "
                  "OR option_name LIKE '_site_transient_timeout_feed_%'\");")


# block-supports/custom-css.php: the wp-custom-css-<hash> class (md5 of the
# filtered parsed block), the has-custom-css class on the first tag, and the
# scoped CSS added to the wp-block-custom-css handle (custom_css field).
CUSTOM_CSS_BLOCK_PATHS = ['/', '/?p=5']
CUSTOM_CSS_BLOCKS = [
    '<!-- wp:paragraph {"style":{"css":"color: red;"}} --><p>Red</p><!-- /wp:paragraph -->',
    '<!-- wp:paragraph {"className":"lead","style":{"css":"color:red; & a{color:blue} & strong { font-weight: 900 }"}} --><p class="lead">A <a href="#">b</a> <strong>c</strong></p><!-- /wp:paragraph -->',
    '<!-- wp:heading {"style":{"css":"&::before{content:\\"\\u00e9 / x\\"} & > em::after{content:\\"!\\"}"}} --><h2 class="wp-block-heading">Head <em>x</em></h2><!-- /wp:heading -->',
    '<!-- wp:paragraph {"style":{"css":"</style><script>x()</script>"}} --><p>Markup</p><!-- /wp:paragraph -->',
    '<!-- wp:paragraph {"style":{"css":" \\n\\t "}} --><p>Blank</p><!-- /wp:paragraph -->',
    '<!-- wp:paragraph {"style":{"css":"color:green"}} --><p>Same</p><!-- /wp:paragraph --><!-- wp:paragraph {"style":{"css":"color:green"}} --><p>Same</p><!-- /wp:paragraph -->',
    '<!-- wp:group {"layout":{"type":"constrained"}} --><div class="wp-block-group"><!-- wp:paragraph {"style":{"css":"margin:0","typography":{"fontSize":"2rem"}}} --><p style="font-size:2rem">Inner</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
    '<!-- wp:group {"style":{"css":"& .x{padding:1px}","elements":{"link":{"color":{"text":"#ff0000"}}}}} --><div class="wp-block-group"><p class="x"><a href="#">L</a></p></div><!-- /wp:group -->',
    '<!-- wp:post-title {"className":"t","style":{"css":"letter-spacing:1px","typography":{"fontWeight":"300"}}} /-->',
    '<!-- wp:site-title {"style":{"css":"&:hover{opacity:.5}"}} /-->',
    '<!-- wp:paragraph {"style":{"css":0}} --><p>Number</p><!-- /wp:paragraph -->',
]


def custom_css_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:custom-css-blocks'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, CUSTOM_CSS_BLOCK_PATHS,
                          [(0, block) for block in CUSTOM_CSS_BLOCKS], script='theme-custom-css-check.php')]


BLOCK_SETTINGS_PATHS = ['/', '/?p=5']
# Block-level presets (__experimentalSettings on core/group): origin-keyed
# presets survive remove_insecure_properties, bare lists and unsafe values do
# not; block nodes, nested groups and blocks without support.
BLOCK_SETTINGS_BLOCKS = [
    '<!-- wp:group {"settings":{"color":{"palette":{"theme":[{"slug":"brand","color":"#123456","name":"Brand"},{"slug":"accent","color":"rgb(1, 2, 3)","name":"Accent"}]}}}} --><div class="wp-block-group"><p>Palette</p></div><!-- /wp:group -->',
    '<!-- wp:group {"settings":{"color":{"palette":[{"slug":"bare","color":"#ff0000","name":"Bare"}]}}} --><div class="wp-block-group"><p>Bare list</p></div><!-- /wp:group -->',
    '<!-- wp:group {"settings":{"color":{"palette":{"custom":[{"slug":"ok","color":"red","name":"OK"},{"slug":"bad name","color":"blue","name":"Bad"},{"slug":"amp","color":"green","name":"A & B"},{"slug":"evil","color":"expression(alert(1))","name":"Evil"}]},"gradients":{"theme":[{"slug":"sunset","gradient":"linear-gradient(135deg,#ff0 0%,#f00 100%)","name":"Sunset"}]},"duotone":{"theme":[{"slug":"duo","colors":["#000","#fff"],"name":"Duo"}]}},"custom":{"line":"1.5"},"spacing":{"blockGap":"2rem"}}} --><div class="wp-block-group"><p>Mixed</p></div><!-- /wp:group -->',
    '<!-- wp:group {"settings":{"blocks":{"core/paragraph":{"color":{"palette":{"theme":[{"slug":"para","color":"#abcdef","name":"Para"}]}}},"core/button":{"color":{"palette":{"theme":[{"slug":"btn","color":"#fedcba","name":"Btn"}]}}}}}} --><div class="wp-block-group"><p>Blocks</p></div><!-- /wp:group -->',
    '<!-- wp:group {"settings":{"spacing":{"spacingSizes":{"theme":[{"slug":"s","size":"4px","name":"S"}]}},"shadow":{"presets":{"theme":[{"slug":"soft","shadow":"0 1px 2px #000","name":"Soft"}]}},"dimensions":{"aspectRatios":{"theme":[{"slug":"wide","ratio":"16/9","name":"Wide"}]}},"typography":{"fontFamilies":{"theme":[{"slug":"mono","fontFamily":"monospace","name":"Mono"}]}}}} --><div class="wp-block-group"><!-- wp:group {"settings":{"color":{"palette":{"theme":[{"slug":"inner","color":"#010101","name":"Inner"}]}}}} --><div class="wp-block-group"><p>Inner</p></div><!-- /wp:group --></div><!-- /wp:group -->',
    '<!-- wp:group {"settings":{}} --><div class="wp-block-group"><p>Empty</p></div><!-- /wp:group -->',
    '<!-- wp:group {"settings":{"color":{"custom":false}},"layout":{"type":"constrained"}} --><div class="wp-block-group"><p>No presets</p></div><!-- /wp:group -->',
    '<!-- wp:paragraph {"settings":{"color":{"palette":{"theme":[{"slug":"p","color":"#111111","name":"P"}]}}}} --><p>Unsupported</p><!-- /wp:paragraph -->',
    '<!-- wp:group {"tagName":"section","settings":{"color":{"palette":{"theme":[{"slug":"sec","color":"#222","name":"Sec"}]}}}} --><section class="wp-block-group"><p>Section</p></section><!-- /wp:group -->',
]


def block_settings_cases(native, root, local, binary, config, selected):
    suite = 'theme:block-settings'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, BLOCK_SETTINGS_PATHS,
                          [(0, block) for block in BLOCK_SETTINGS_BLOCKS], script='theme-block-settings-check.php')]


# Block supports through get_block_wrapper_attributes and the render_block
# filters: colors, typography (fluid sizes), border, spacing, dimensions,
# shadow, align/className/anchor/ariaLabel, elements, background, position,
# layout (flow, constrained, flex, grid, child layout), states and viewport
# visibility, with the block-supports stylesheet they add.
BLOCK_SUPPORTS_PATHS = ['/', '/?p=5']
_WRAPPER_SUPPORTS = [
    {'textColor': 'accent-3'},
    {'textColor': 'contrast', 'backgroundColor': 'accent-1'},
    {'gradient': 'vivid-cyan-blue-to-vivid-purple'},
    {'style': {'color': {'background': '#00ff00', 'text': '#111'}}},
    {'style': {'color': {'gradient': 'linear-gradient(135deg,rgb(6,147,227) 0%,rgb(155,81,224) 100%)'}}},
    {'textColor': 'accent-2', 'style': {'color': {'text': '#123456'}}},
    {'borderColor': 'accent-4', 'style': {'border': {'width': '2px'}}},
    {'style': {'border': {'color': '#abcdef', 'width': '3px', 'style': 'dashed', 'radius': '8px'}}},
    {'style': {'border': {'radius': 4, 'width': 1}}},
    {'style': {'border': {'radius': {'topLeft': '1px', 'bottomRight': '2em'}}}},
    {'style': {'border': {'top': {'color': 'var:preset|color|accent-5', 'width': '1px', 'style': 'solid'}, 'bottom': {'color': '#000'}}}},
    {'fontSize': 'small', 'fontFamily': 'fira-code', 'style': {'typography': {'fontStyle': 'italic', 'textAlign': 'center'}}},
    {'style': {'typography': {'fontSize': '2.5rem'}}},
    {'style': {'typography': {'fontSize': '12px', 'lineHeight': '1.5', 'letterSpacing': '2px', 'textTransform': 'uppercase'}}},
    {'style': {'typography': {'fontSize': 'clamp(1rem, 2vw, 3rem)', 'fontFamily': 'var:preset|font-family|manrope', 'fontWeight': '700', 'textDecoration': 'underline'}}},
    {'style': {'typography': {'fontSize': 32}}},
    {'style': {'spacing': {'padding': {'top': 'var:preset|spacing|30', 'left': '2px'}, 'margin': {'bottom': '1em'}}}},
    {'style': {'spacing': {'padding': '10px', 'margin': 'var:preset|spacing|20'}}},
    {'style': {'dimensions': {'minHeight': '100px'}, 'shadow': 'var:preset|shadow|natural'}},
    {'style': {'shadow': '6px 6px 9px rgba(0, 0, 0, 0.2)'}},
    {'align': 'wide', 'className': 'custom extra custom', 'anchor': 'the-id', 'ariaLabel': 'Label "x"'},
    {'align': 'full', 'className': ''},
    {'style': {'elements': {'link': {'color': {'text': '#ff00ff'}, ':hover': {'color': {'text': 'var:preset|color|contrast'}}}}}},
]
_SUPPORT_BLOCKS = ['core/post-title', 'core/site-tagline', 'core/post-date']


def _group(attrs, inner='<!-- wp:paragraph --><p>A</p><!-- /wp:paragraph -->', tag='div', style=''):
    opener = f'<{tag} class="wp-block-group"' + (f' style="{style}"' if style else '') + '>'
    return f'<!-- wp:group {json.dumps(attrs)} -->{opener}{inner}</{tag}><!-- /wp:group -->'


def _para(attrs, text='P'):
    return f'<!-- wp:paragraph {json.dumps(attrs)} --><p>{text}</p><!-- /wp:paragraph -->'


BLOCK_SUPPORTS_BLOCKS = [_site_block(name, attrs) for name in _SUPPORT_BLOCKS for attrs in _WRAPPER_SUPPORTS] + [
    # Elements.
    _group({'style': {'elements': {'heading': {'color': {'text': '#333', 'background': 'var:preset|color|base'}}, 'h2': {'color': {'text': 'red'}}}}}),
    _group({'style': {'elements': {'button': {'color': {'text': '#fff', 'background': '#000'}}, 'link': {'typography': {'textDecoration': 'none'}}}}}),
    '<!-- wp:paragraph {"style":{"elements":{"link":{"color":{"text":"#0000ff"}}}}} --><p class="has-link-color">A <a href="#">link</a></p><!-- /wp:paragraph -->',
    # Fluid typography on static blocks.
    '<!-- wp:paragraph {"style":{"typography":{"fontSize":"2.5rem"}}} --><p style="font-size:2.5rem">Fluid</p><!-- /wp:paragraph -->',
    '<!-- wp:heading {"level":3,"style":{"typography":{"fontSize":"48px"}}} --><h3 class="wp-block-heading" style="font-size:48px">H</h3><!-- /wp:heading -->',
    # Background and position.
    _group({'style': {'background': {'backgroundImage': {'url': 'http://127.0.0.1:8081/bg.png'}, 'backgroundSize': 'contain'}}}, style='padding-top:1rem'),
    _group({'style': {'background': {'backgroundImage': {'url': 'https://example.com/a b.png'}, 'backgroundSize': 'contain', 'backgroundPosition': '0% 100%', 'backgroundRepeat': 'no-repeat', 'backgroundAttachment': 'fixed'}}}),
    _group({'style': {'background': {'gradient': 'var:preset|gradient|vivid-cyan-blue-to-vivid-purple', 'backgroundImage': {'url': 'http://127.0.0.1:8081/x.png'}}}}),
    _group({'style': {'position': {'type': 'sticky', 'top': '0px'}}}),
    _group({'style': {'position': {'type': 'sticky', 'top': '20px'}}}),
    _group({'style': {'position': {'type': 'fixed', 'top': '1rem', 'left': '0'}}}),
    # Layout: flow, constrained, flex, grid, gaps and child layout.
    _group({'layout': {'type': 'default'}}),
    _group({'layout': {'type': 'constrained'}}),
    _group({'layout': {'type': 'constrained', 'contentSize': '600px', 'wideSize': '900px', 'justifyContent': 'left'}}),
    _group({'layout': {'type': 'flex', 'flexWrap': 'nowrap', 'justifyContent': 'space-between', 'verticalAlignment': 'center'}}),
    _group({'layout': {'type': 'flex', 'orientation': 'vertical', 'justifyContent': 'right'}, 'style': {'spacing': {'blockGap': '2rem'}}}),
    _group({'layout': {'type': 'grid', 'columnCount': 3, 'minimumColumnWidth': '12rem'}}),
    _group({'layout': {'type': 'grid', 'minimumColumnWidth': None}, 'style': {'spacing': {'blockGap': {'top': '1rem', 'left': 'var:preset|spacing|30'}}}}),
    _group({'layout': {'type': 'flex'}}, _para({'style': {'layout': {'selfStretch': 'fixed', 'flexSize': '200px'}}}) + _para({'style': {'layout': {'selfStretch': 'fill'}}})),
    _group({'layout': {'type': 'grid', 'columnCount': 4}}, _para({'style': {'layout': {'columnSpan': 2, 'rowSpan': 2}}}) + _para({'style': {'layout': {'columnStart': 2, 'rowStart': 1}}})),
    _group({'layout': {'type': 'constrained'}}, _group({'align': 'wide', 'layout': {'type': 'flex'}, 'style': {'spacing': {'blockGap': '0'}}})),
    # ariaLabel on a dynamic block that supports it.
    _site_block('icon', {'ariaLabel': 'Star "icon"', 'anchor': 'star'}),
    _site_block('icon', {'ariaLabel': ''}),
    # States and viewport visibility.
    '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button {"style":{":hover":{"color":{"text":"#ff0000","background":"#0000ff"}},":focus":{"border":{"color":"#000","width":"2px"}}}} --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons -->',
    _group({'metadata': {'blockVisibility': {'viewport': {'mobile': False}}}}),
    _group({'metadata': {'blockVisibility': {'viewport': {'mobile': False, 'tablet': False, 'desktop': True}}}}),
]


def block_supports_cases(native, root, local, binary, config, selected):
    suite = 'theme:block-supports'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, BLOCK_SUPPORTS_PATHS,
                          [(0, block) for block in BLOCK_SUPPORTS_BLOCKS])]


def media_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:media-blocks'
    if selected is not None and selected != suite:
        return []
    runs = [(1, block) for block in MEDIA_BLOCKS] + [(0, block) for block in MEDIA_BLOCKS[:4]]
    return [_probe_blocks(native, root, local, binary, config, suite, MEDIA_BLOCK_PATHS, runs)]


def widget_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:widget-blocks'
    if selected is not None and selected != suite:
        return []
    return [_probe_blocks(native, root, local, binary, config, suite, WIDGET_BLOCK_PATHS, [(0, block) for block in WIDGET_BLOCKS])]


def dynamic_block_cases(native, root, local, binary, config, selected):
    suite = 'theme:dynamic-blocks'
    if selected is not None and selected != suite:
        return []
    paths = ['/?p=5', '/?p=6', '/?p=11', '/?page_id=12', '/?p=999999999', '/', '/?paged=2', '/?s=zzznomatch', '/?s=Harness', '/?s=Harness&paged=2', '/?cat=2', '/?tag=wprs-tag', '/?author=1', '/?m=202402', '/?m=2024', '/?m=20240229', '/?query-3-page=2', '/?query-page=2', '/?paged=2&query-3-page=3', '/?s=Harness&query-3-page=2']
    blocks = [
        '<!-- wp:post-terms {"term":"category","style":{"typography":{"fontWeight":"300"}}} /-->',
        '<!-- wp:post-terms {"term":"post_tag","separator":"  ","prefix":"Tags: ","suffix":" done"} /-->',
        '<!-- wp:post-title {"style":{"typography":{"fontStyle":"italic","fontWeight":"300","lineHeight":"1.5","letterSpacing":"0.2em"},"spacing":{"margin":{"top":"0","bottom":"var:preset|spacing|30"}}}} /-->',
        '<!-- wp:page-list /-->',
        '<!-- wp:navigation {"overlayBackgroundColor":"base","overlayTextColor":"contrast","layout":{"type":"flex","justifyContent":"right","flexWrap":"wrap"}} /-->',
        '<!-- wp:navigation {"overlayMenu":"always","hasIcon":false} /-->',
        '<!-- wp:navigation {"icon":"menu","ariaLabel":"Main menu"} /-->',
        '<!-- wp:template-part {"slug":"header"} /-->',
        '<!-- wp:site-logo /-->',
        '<!-- wp:navigation-link {"label":"Blog","url":"#"} /-->',
        '<!-- wp:navigation-link {"label":"Home <em>page</em> <script>x()</script> &amp; AT&T","url":"#a"} /-->',
        '<!-- wp:navigation-link {"label":"A <a href=\\"javascript:evil()\\" onclick=\\"x()\\">b</a> &copy;","url":"#a","description":"Desc <strong>bold</strong> <iframe src=\\"x\\"></iframe> &lt;"} /-->',
        '<!-- wp:navigation-link {"label":"Plain","url":"#a","description":"5 < 6 & <i>it</i>"} /-->',
        '<!-- wp:read-more {"content":"More <em>here</em> <script>x()</script> &amp; AT&T"} /-->',
        '<!-- wp:read-more {"content":"Continue &raquo; <span style=\\"color:red\\" onclick=\\"x()\\">now</span>"} /-->',
        '<!-- wp:post-excerpt {"moreText":"Read <em>on</em> <script>x()</script> &amp; AT&T"} /-->',
        '<!-- wp:post-excerpt {"moreText":"Go &raquo; <b onclick=\\"x()\\">far</b>"} /-->',
        '<!-- wp:navigation-overlay-close {"displayMode":"text","text":"Shut <strong>now</strong> <script>x()</script> &amp; AT&T"} /-->',
        '<!-- wp:navigation-link {"label":"Encoded query","url":"/?s=a%20b&x=1"} /-->',
        '<!-- wp:navigation-link {"label":"Encoded path only","url":"/a%20b/?s=plain"} /-->',
        '<!-- wp:navigation-link {"label":"Encoded array","url":"/?x[]=a%2Fb&y=c"} /-->',
        '<!-- wp:navigation-link {"label":"Encoded fragment","url":"/?q=%C3%A9#a%20b","opensInNewTab":true} /-->',
        '<!-- wp:navigation {"overlayMenu":"never","layout":{"type":"flex","orientation":"vertical"}} --><!-- wp:navigation-link {"label":"Blog","url":"#"} /--><!-- wp:navigation-link {"label":"About","url":"#"} /--><!-- /wp:navigation -->',
        # Image lightbox settings that render no lightbox: disabled, or a linked image.
        '<!-- wp:image {"lightbox":{"enabled":false}} --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/wp-content/uploads/x.png" alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:image {"lightbox":{"enabled":true},"linkDestination":"media"} --><figure class="wp-block-image"><a href="http://127.0.0.1:8081/wp-content/uploads/x.png"><img src="http://127.0.0.1:8081/wp-content/uploads/x.png" alt=""/></a></figure><!-- /wp:image -->',
        # Submenu visibility: click (toggle buttons), always, and hover without icons.
        '<!-- wp:navigation {"overlayMenu":"never","submenuVisibility":"click"} --><!-- wp:navigation-submenu {"label":"More","url":"#","description":"Extra"} --><!-- wp:navigation-link {"label":"Child","url":"#"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","submenuVisibility":"always"} --><!-- wp:navigation-submenu {"label":"More","url":"#","description":"Extra"} --><!-- wp:navigation-link {"label":"Child","url":"#"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","showSubmenuIcon":false} --><!-- wp:navigation-submenu {"label":"More","url":"#","description":"Extra"} --><!-- wp:navigation-link {"label":"Child","url":"#"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"submenuVisibility":"click"} --><!-- wp:navigation-submenu {"label":"More","url":"#","description":"Extra"} --><!-- wp:navigation-link {"label":"Child","url":"#"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"submenuVisibility":"click"} --><!-- wp:page-list /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"submenuVisibility":"always","showSubmenuIcon":false} --><!-- wp:page-list /--><!-- /wp:navigation -->',
        # A submenu bound to a page: current-menu-item and aria-current on /?page_id=12.
        '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:navigation-submenu {"label":"Sub","type":"page","id":12,"kind":"post-type","url":"http://127.0.0.1:8081/?page_id=12"} --><!-- wp:navigation-link {"label":"Child","url":"#"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:template-part {"slug":"footer"} /-->',
        '<!-- wp:template-part {"slug":"footer","tagName":"article","align":"full"} /-->',
        '<!-- wp:template-part {"slug":"footer","tagName":"HEADER"} /-->',
        '<!-- wp:template-part {"slug":"missing"} /-->',
        '<!-- wp:template-part {"slug":"header","theme":"missing"} /-->',
        '<!-- wp:quote --><blockquote class="wp-block-quote"><!-- wp:paragraph --><p>A quote.</p><!-- /wp:paragraph --></blockquote><!-- /wp:quote -->',
        '<!-- wp:group {"layout":{"type":"constrained"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>Content</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex"}} --><div class="wp-block-group"><!-- wp:paragraph --><p>Content</p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex","justifyContent":"space-between","flexWrap":"nowrap"},"style":{"spacing":{"blockGap":"var:preset|spacing|30"}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex","orientation":"vertical","verticalAlignment":"space-between"}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained","justifyContent":"right"},"style":{"spacing":{"blockGap":"0.2em"}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"flex"},"style":{"spacing":{"blockGap":{"top":"10px","left":"20px"}}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"default"},"style":{"spacing":{"blockGap":"var:preset|spacing|40"}}} --><div class="wp-block-group"><p>One</p><p>Two</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained","contentSize":"600px","wideSize":"900px","justifyContent":"left"}} --><div class="wp-block-group"><p>One</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained","wideSize":"900px"}} --><div class="wp-block-group"><p>One</p></div><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained"}} --><section class="outer"><div class="sibling">Before</div><div class="inner"><!-- wp:paragraph --><p>Content</p><!-- /wp:paragraph --></div></section><!-- /wp:group -->',
        '<!-- wp:group {"layout":{"type":"constrained"},"style":{"spacing":{"padding":{"left":"var:preset|spacing|30","right":"0"}}}} --><div class="wp-block-group"><p>One</p></div><!-- /wp:group -->',
        '<!-- wp:post-title /-->',
        '<!-- wp:post-title {"fitText":true,"level":2} /-->',
        '<!-- wp:site-title {"fitText":true,"isLink":false} /-->',
        '<!-- wp:post-title {"fitText":true,"style":{"typography":{"fontSize":"2rem"}},"fontSize":"large"} /-->',
        '<!-- wp:site-tagline {"fitText":false,"style":{"typography":{"fontSize":"clamp(1.5rem, 2vw, 3rem)"}}} /-->',
        '<!-- wp:pattern {"slug":"twentytwentyfive/hidden-blog-heading"} /-->',
        '<!-- wp:post-date /-->',
        '<!-- wp:post-author-name /-->',
        '<!-- wp:post-author-name {"isLink":true,"textAlign":"right"} /-->',
        '<!-- wp:post-featured-image {"aspectRatio":"3/2"} /-->',
        '<!-- wp:post-date {"isLink":true,"textAlign":"right","fontSize":"small"} /-->',
        '<!-- wp:post-date {"displayType":"modified","format":"Y-m-d"} /-->',
        '<!-- wp:post-date {"datetime":"2024-02-29T04:00:00+00:00","format":"F j, Y H:i P"} /-->',
        '<!-- wp:post-date {"datetime":""} /-->',
        '<!-- wp:post-title {"level":1} /-->',
        '<!-- wp:post-title {"level":0,"isLink":true,"rel":"nofollow","linkTarget":"_blank"} /-->',
        '<!-- wp:post-title {"textAlign":"right","className":"custom custom","fontSize":"large","align":"wide","anchor":"post-heading"} /-->',
        '<!-- wp:post-content /-->',
        '<!-- wp:post-content {"tagName":"article","align":"full"} /-->',
        '<!-- wp:post-content {"tagName":"script"} /-->',
        '<!-- wp:site-title /-->',
        '<!-- wp:site-title {"level":0} /-->',
        '<!-- wp:site-title {"level":2,"isLink":false,"fontSize":"small"} /-->',
        '<!-- wp:site-tagline /-->',
        '<!-- wp:pattern {"slug":"twentytwentyfive/template-query-loop"} /-->',
        '<!-- wp:pattern {"slug":"twentytwentyfive/hidden-404"} /-->',
        '<!-- wp:query-title {"type":"archive","fontSize":"large"} /-->',
        '<!-- wp:term-description /-->',
        '<!-- wp:pattern {"slug":"twentytwentyfive/post-navigation"} /-->',
        '<!-- wp:post-navigation-link {"type":"previous","label":"Back","showTitle":true,"linkLabel":true,"textAlign":"right"} /-->',
        '<!-- wp:post-navigation-link {"label":"Onward","showTitle":true,"arrow":"chevron"} /-->',
        '<!-- wp:post-navigation-link {"showTitle":true,"linkLabel":true} /-->',
        '<!-- wp:query-title {"type":"archive","showPrefix":false,"textAlign":"center","level":0} /-->',
        '<!-- wp:query-title {"type":"search","align":"wide","fontSize":"x-large"} /-->',
        '<!-- wp:query-title {"type":"search","showSearchTerm":false} /-->',
        '<!-- wp:search {"label":"Search","showLabel":false,"placeholder":"Type here...","buttonText":"Search"} /-->',
        '<!-- wp:search {"label":"<strong>Find</strong> &amp; go","buttonText":"<em>Go</em> <script>x</script>now"} /-->',
        '<!-- wp:search {"buttonPosition":"button-inside","buttonUseIcon":true} /-->',
        '<!-- wp:search {"buttonPosition":"no-button","showLabel":true,"label":"Find"} /-->',
        '<!-- wp:search {"showLabel":true,"label":"Find <em>it</em> <script>x()</script> &amp; AT&T"} /-->',
        '<!-- wp:search {"buttonText":"Go <strong>now</strong> &amp; <script>x()</script> AT&T"} /-->',
        '<!-- wp:search {"buttonPosition":"button-inside","buttonText":"Seek <i onclick=\\"x()\\">far</i> &raquo;"} /-->',
        '<!-- wp:image {"sizeSlug":"full"} --><figure class="wp-block-image size-full"><img src="http://127.0.0.1:8081/a.png" alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:image --><figure class="wp-block-image"><img alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:query {"query":{"inherit":true}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-title /--><!-- wp:post-terms {"term":"category"} /--><!-- /wp:post-template --><!-- wp:query-no-results --><!-- wp:paragraph --><p>None.</p><!-- /wp:paragraph --><!-- /wp:query-no-results --></div><!-- /wp:query -->',
        '<!-- wp:query {"queryId":7,"query":{"inherit":true},"displayLayout":{"type":"flex","columns":3}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-date /--><!-- /wp:post-template --></div><!-- /wp:query -->',
        '<!-- wp:query {"queryId":3,"query":{"perPage":2,"pages":0,"offset":"1","postType":"post","order":"desc","orderBy":"date","author":"","search":"","exclude":[],"sticky":"ignore","inherit":false,"taxQuery":null,"parents":[]}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-title {"isLink":true} /--><!-- wp:post-date /--><!-- /wp:post-template --><!-- wp:query-pagination --><!-- wp:query-pagination-previous /--><!-- wp:query-pagination-numbers /--><!-- wp:query-pagination-next /--><!-- /wp:query-pagination --><!-- wp:query-no-results --><!-- wp:paragraph --><p>None.</p><!-- /wp:paragraph --><!-- /wp:query-no-results --></div><!-- /wp:query -->',
        '<!-- wp:query {"query":{"perPage":1,"pages":2,"offset":0,"postType":"post","order":"asc","orderBy":"title","author":"1","search":"","exclude":[1],"sticky":"","inherit":false,"excludeCurrent":true}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-title /--><!-- /wp:post-template --><!-- wp:query-pagination {"paginationArrow":"arrow","showLabel":false} --><!-- wp:query-pagination-previous {"label":"Back"} /--><!-- wp:query-pagination-numbers {"midSize":0} /--><!-- wp:query-pagination-next {"label":"On"} /--><!-- /wp:query-pagination --></div><!-- /wp:query -->',
        '<!-- wp:query {"queryId":4,"query":{"perPage":3,"offset":0,"postType":"page","order":"desc","orderBy":"date","search":"zzznomatch","sticky":"only","inherit":false}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-title /--><!-- /wp:post-template --><!-- wp:query-no-results --><!-- wp:paragraph --><p>Nothing.</p><!-- /wp:paragraph --><!-- /wp:query-no-results --></div><!-- /wp:query -->',
        '<!-- wp:query {"queryId":5,"query":{"perPage":"2","postType":"post","sticky":"exclude","author":1,"inherit":false}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-title /--><!-- /wp:post-template --><!-- wp:query-pagination --><!-- wp:query-pagination-numbers /--><!-- /wp:query-pagination --></div><!-- /wp:query -->',
        '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --><!-- wp:button {"style":{"dimensions":{"width":"50%"}}} --><div class="wp-block-button" style="color:red"><a class="wp-block-button__link wp-element-button" href="#">Half</a></div><!-- /wp:button --><!-- wp:button {"style":{"dimensions":{"width":"120px"}}} --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button"><!-- c --></a></div><!-- /wp:button --><!-- wp:button {"style":{"dimensions":{"width":"33.5%"}}} --><div class="wp-block-button"><button class="wp-block-button__link wp-element-button" type="button">B</button></div><!-- /wp:button --><!-- wp:button {"style":{"dimensions":{"width":"12rem"}}} --><div class="wp-block-button"><a class="wp-block-button__link">W</a></div><!-- /wp:button --></div><!-- /wp:buttons -->',
        '<!-- wp:cover {"dimRatio":50,"isDark":false} --><div class="wp-block-cover is-light"><span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span><div class="wp-block-cover__inner-container"><!-- wp:paragraph --><p>In cover</p><!-- /wp:paragraph --></div></div><!-- /wp:cover -->',
        '<!-- wp:cover {"isDark":false,"style":{"dimensions":{"aspectRatio":"16/9"}}} --><div class="wp-block-cover is-light" style="padding:1px"><span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span><div class="wp-block-cover__inner-container"><p>x</p></div></div><!-- /wp:cover -->',
        '<!-- wp:cover {"isDark":false,"minHeight":300,"style":{"dimensions":{"aspectRatio":"auto"}}} --><div class="wp-block-cover is-light"><span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span><div class="wp-block-cover__inner-container"><!-- wp:paragraph --><p>In cover</p><!-- /wp:paragraph --></div></div><!-- /wp:cover -->',
        '<!-- wp:cover {"isDark":false,"style":{"dimensions":{"aspectRatio":"1","minHeight":"50vh"}}} --><div class="wp-block-cover is-light"><span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span><div class="wp-block-cover__inner-container"><!-- wp:paragraph --><p>In cover</p><!-- /wp:paragraph --></div></div><!-- /wp:cover -->',
        '<!-- wp:list --><ul class="wp-block-list"><!-- wp:list-item --><li>One</li><!-- /wp:list-item --></ul><!-- /wp:list -->',
        '<!-- wp:list {"ordered":true} --><ol><!-- wp:list-item --><li>One</li><!-- /wp:list-item --></ol><!-- /wp:list -->',
        '<!-- wp:post-excerpt {"fontSize":"medium"} /-->',
        '<!-- wp:post-excerpt {"excerptLength":3,"textAlign":"center"} /-->',
        '<!-- wp:post-excerpt {"moreText":"<em>More</em> &amp; <script>x</script>go"} /-->',
        '<!-- wp:query {"query":{"inherit":true}} --><div class="wp-block-query"><!-- wp:post-template --><!-- wp:post-excerpt {"moreText":"","showMoreOnNewLine":false} /--><!-- /wp:post-template --></div><!-- /wp:query -->',
        '<!-- wp:navigation {"overlayMenu":"never","fontSize":"medium","layout":{"type":"flex","orientation":"vertical"},"ariaLabel":"Stories"} --><!-- wp:navigation-link {"label":"Blog","url":"#"} /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"fontSize":"small","layout":{"type":"flex","justifyContent":"right"}} /-->',
        '<!-- wp:group {"className":"is-style-section-1","layout":{"type":"constrained"}} --><div class="wp-block-group is-style-section-1"><!-- wp:separator --><hr class="wp-block-separator has-alpha-channel-opacity"/><!-- /wp:separator --><!-- wp:post-date /--><!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons --><!-- wp:paragraph --><p>Text <a href="#">link</a></p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"className":"is-style-section-2","layout":{"type":"constrained"}} --><div class="wp-block-group is-style-section-2"><!-- wp:separator --><hr class="wp-block-separator has-alpha-channel-opacity"/><!-- /wp:separator --><!-- wp:post-date /--><!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons --><!-- wp:paragraph --><p>Text <a href="#">link</a></p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"className":"is-style-section-3","layout":{"type":"constrained"}} --><div class="wp-block-group is-style-section-3"><!-- wp:separator --><hr class="wp-block-separator has-alpha-channel-opacity"/><!-- /wp:separator --><!-- wp:post-date /--><!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons --><!-- wp:paragraph --><p>Text <a href="#">link</a></p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"className":"is-style-section-4","layout":{"type":"constrained"}} --><div class="wp-block-group is-style-section-4"><!-- wp:separator --><hr class="wp-block-separator has-alpha-channel-opacity"/><!-- /wp:separator --><!-- wp:post-date /--><!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons --><!-- wp:paragraph --><p>Text <a href="#">link</a></p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:group {"className":"is-style-section-5","layout":{"type":"constrained"}} --><div class="wp-block-group is-style-section-5"><!-- wp:separator --><hr class="wp-block-separator has-alpha-channel-opacity"/><!-- /wp:separator --><!-- wp:post-date /--><!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button --><div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div><!-- /wp:button --></div><!-- /wp:buttons --><!-- wp:paragraph --><p>Text <a href="#">link</a></p><!-- /wp:paragraph --></div><!-- /wp:group -->',
        '<!-- wp:columns {"className":"is-style-section-3"} --><div class="wp-block-columns is-style-section-3"><!-- wp:column {"className":"is-style-section-4"} --><div class="wp-block-column is-style-section-4"><!-- wp:paragraph --><p>Col</p><!-- /wp:paragraph --></div><!-- /wp:column --></div><!-- /wp:columns -->',
        '<!-- wp:paragraph {"className":"is-style-text-annotation"} --><p class="is-style-text-annotation">Annotated</p><!-- /wp:paragraph --><!-- wp:heading {"className":"is-style-text-subtitle"} --><h2 class="wp-block-heading is-style-text-subtitle">Sub</h2><!-- /wp:heading -->',
        # WP_Duotone::render_duotone_support: custom hex pairs (3, 6 and 8
        # digits) and a CSS value; each takes the next wp_unique_id().
        '<!-- wp:image {"style":{"color":{"duotone":["#8c00b7","#fcff41"]}}} --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/a.jpg" alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:image {"style":{"color":{"duotone":["#000","#FFF"]}}} --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/a.jpg" alt=""/></figure><!-- /wp:image --><!-- wp:image {"style":{"color":{"duotone":["#11223380","#abcdefff"]}}} --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/b.jpg" alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:image {"style":{"color":{"duotone":"unset"}}} --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/a.jpg" alt=""/></figure><!-- /wp:image -->',
        '<!-- wp:cover {"url":"http://127.0.0.1:8081/c.jpg","dimRatio":50,"style":{"color":{"duotone":["#000097","#ff4747"]}}} --><div class="wp-block-cover"><span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span><img class="wp-block-cover__image-background" alt="" src="http://127.0.0.1:8081/c.jpg" data-object-fit="cover"/><div class="wp-block-cover__inner-container"><!-- wp:paragraph --><p>Cover</p><!-- /wp:paragraph --></div></div><!-- /wp:cover -->',
        # Empty widget, accordion, playlist and tabs blocks; tabs and playlist
        # each take a wp_unique_id().
        '<!-- wp:widget-group {"title":"News & <b>Views</b>"} /--><!-- wp:widget-group /-->',
        '<!-- wp:widget-group {"title":"News & <b>Views</b>"} --><!-- wp:paragraph --><p>Hello</p><!-- /wp:paragraph --><!-- /wp:widget-group -->',
        '<!-- wp:widget-group {"title":123} --><!-- wp:paragraph --><p>Num</p><!-- /wp:paragraph --><!-- /wp:widget-group --><!-- wp:widget-group {"title":"0"} --><!-- wp:paragraph --><p>Zero</p><!-- /wp:paragraph --><!-- /wp:widget-group -->',
        '<!-- wp:widget-group {"title":"Search Box"} --><!-- wp:search /--><!-- /wp:widget-group -->',
        '<!-- wp:widget-group {"title":"Styled"} --><!-- wp:group {"className":"is-style-section-5","layout":{"type":"constrained"}} --><div class="wp-block-group is-style-section-5"><!-- wp:paragraph --><p>Text <a href="#">link</a></p><!-- /wp:paragraph --></div><!-- /wp:group --><!-- /wp:widget-group -->',
        '<!-- wp:widget-group {"title":"Elems"} --><!-- wp:paragraph {"style":{"elements":{"link":{"color":{"text":"#ff0000"}}}}} --><p>Hi <a href="#">x</a></p><!-- /wp:paragraph --><!-- /wp:widget-group -->',
        '<!-- wp:widget-group {"title":"Tabs"} --><!-- wp:tabs {"anchor":"faq","activeTabIndex":1} --><div class="wp-block-tabs" id="faq"><!-- wp:tab-list {"ariaLabel":"  Questions "} --><div class="wp-block-tab-list" role="tablist"><button class="wp-block-tab-list__tab" role="tab">A</button><button class="wp-block-tab-list__tab" role="tab">B</button></div><!-- /wp:tab-list --><!-- wp:tab-panels --><div class="wp-block-tab-panels"><!-- wp:tab-panel --><div class="wp-block-tab-panel" role="tabpanel"><p>a</p></div><!-- /wp:tab-panel --><!-- wp:tab-panel --><div class="wp-block-tab-panel" role="tabpanel"><p>b</p></div><!-- /wp:tab-panel --></div><!-- /wp:tab-panels --></div><!-- /wp:tabs --><!-- /wp:widget-group -->',
        '<!-- wp:widget-group {"title":"Nested"} --><!-- wp:widget-group {"title":"Inner"} --><!-- wp:paragraph --><p>Deep</p><!-- /wp:paragraph --><!-- /wp:widget-group --><!-- /wp:widget-group -->',
        '<!-- wp:widget-group {"title":"WithLP"} --><!-- wp:latest-posts {"categories":"1","postsToShow":2} /--><!-- /wp:widget-group -->',
        '<!-- wp:legacy-widget /--><!-- wp:accordion /--><!-- wp:accordion-item /--><!-- wp:playlist-track /-->',
        '<!-- wp:playlist /--><!-- wp:tabs /--><!-- wp:tab-list /--><!-- wp:tab-panel /-->',
        # core/playlist & core/playlist-track: tracks, waveform options, showImages context, escaping, empty/missing fields, and data-wp-text.
        '<!-- wp:playlist {"waveformStyle":"mirror","showPlayButtonArtwork":true,"waveformColor":"#112233","waveformGradient":"linear-gradient(red,blue)","waveformBackgroundColor":"#eee","waveformBackgroundGradient":"linear-gradient(#fff,#000)"} --><figure class="wp-block-playlist"><ol class="wp-block-playlist__tracklist"><!-- wp:playlist-track {"id":10,"src":"http://127.0.0.1:8081/a.mp3","title":"Song & <b>One</b>","artist":"Art & Co","album":"Alb <em>1</em>","image":"http://127.0.0.1:8081/a.jpg","imageAlt":"Cover \\"1\\"","length":"3:45"} /--><!-- wp:playlist-track {"id":11,"src":"http://127.0.0.1:8081/b.mp3","title":"","artist":"Solo"} /--><!-- wp:playlist-track {"id":0,"src":"http://127.0.0.1:8081/skip.mp3","title":"Skipped"} /--></ol></figure><!-- /wp:playlist -->',
        '<!-- wp:playlist {"showImages":false} --><figure class="wp-block-playlist"><ol class="wp-block-playlist__tracklist"><!-- wp:playlist-track {"id":12,"src":"http://127.0.0.1:8081/c.mp3","title":"NoImg","image":"http://127.0.0.1:8081/c.jpg","imageAlt":"Hidden","length":"0:30"} /--></ol></figure><!-- /wp:playlist -->',
        '<!-- wp:playlist --><figure class="wp-block-playlist"><ol class="wp-block-playlist__tracklist"><!-- wp:playlist-track {"id":0,"title":"None"} /--></ol></figure><!-- /wp:playlist -->',
        '<!-- wp:playlist-track {"id":15,"title":"Standalone","artist":"Solo","image":"http://127.0.0.1:8081/s.jpg","imageAlt":"Alt","length":"1:00"} /-->',
        '<!-- wp:file {"displayPreview":true} --><div class="wp-block-file" data-wp-context=\'{"label":"A & <b>B</b>","count":42,"flag":true}\'><object data="x.pdf" type="application/pdf"></object><span data-wp-text="context.label">Old</span><span data-wp-text="context.count">0</span><span data-wp-text="context.flag">Clear</span><span data-wp-text="context.missing">Gone</span></div><!-- /wp:file -->',
        # Click and always-open submenus, and hidden submenu icons.
        '<!-- wp:navigation {"overlayMenu":"never","openSubmenusOnClick":true} --><!-- wp:navigation-submenu {"label":"More","url":"http://127.0.0.1:8081/more/","description":"Extra"} --><!-- wp:navigation-link {"label":"A","url":"http://127.0.0.1:8081/a/"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"openSubmenusOnClick":false,"submenuVisibility":"click"} --><!-- wp:navigation-submenu {"label":"More","url":"http://127.0.0.1:8081/more/","description":"Extra"} --><!-- wp:navigation-link {"label":"A","url":"http://127.0.0.1:8081/a/"} /--><!-- /wp:navigation-submenu --><!-- wp:page-list /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"submenuVisibility":"click","showSubmenuIcon":false} --><!-- wp:navigation-submenu {"label":"More","url":"http://127.0.0.1:8081/more/","description":"Extra"} --><!-- wp:navigation-link {"label":"A","url":"http://127.0.0.1:8081/a/"} /--><!-- /wp:navigation-submenu --><!-- wp:page-list /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"submenuVisibility":"always"} --><!-- wp:page-list /--><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","submenuVisibility":"click"} --><!-- wp:navigation-submenu {"label":"More","url":"http://127.0.0.1:8081/more/","description":"Extra"} --><!-- wp:navigation-link {"label":"A","url":"http://127.0.0.1:8081/a/"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","submenuVisibility":"always"} --><!-- wp:navigation-submenu {"label":"More","url":"http://127.0.0.1:8081/more/","description":"Extra"} --><!-- wp:navigation-link {"label":"A","url":"http://127.0.0.1:8081/a/"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","showSubmenuIcon":false} --><!-- wp:navigation-submenu {"label":"More","url":"http://127.0.0.1:8081/more/","description":"Extra"} --><!-- wp:navigation-link {"label":"A","url":"http://127.0.0.1:8081/a/"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"submenuVisibility":"click"} --><!-- wp:navigation-submenu {"label":"Top"} --><!-- wp:navigation-submenu {"label":"Nested","url":"#n"} --><!-- wp:navigation-link {"label":"Deep","url":"#d"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        # Accordion and tabs with directives, state and view modules.
        '<!-- wp:accordion {"autoclose":true} --><div role="group" class="wp-block-accordion"><!-- wp:accordion-item {"openByDefault":true} --><div class="wp-block-accordion-item"><!-- wp:accordion-heading --><h3 class="wp-block-accordion-heading"><button class="wp-block-accordion-heading__toggle"><span class="wp-block-accordion-heading__toggle-title">Open</span></button></h3><!-- /wp:accordion-heading --><!-- wp:accordion-panel --><div role="region" class="wp-block-accordion-panel"><!-- wp:paragraph --><p>Shown <img src="http://127.0.0.1:8081/x.png" alt=""/></p><!-- /wp:paragraph --></div><!-- /wp:accordion-panel --></div><!-- /wp:accordion-item --><!-- wp:accordion-item --><div class="wp-block-accordion-item"><!-- wp:accordion-heading --><h3 class="wp-block-accordion-heading"><button class="wp-block-accordion-heading__toggle"><span class="wp-block-accordion-heading__toggle-title">Closed</span></button></h3><!-- /wp:accordion-heading --><!-- wp:accordion-panel --><div role="region" class="wp-block-accordion-panel"><!-- wp:image --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/y.png" alt=""/></figure><!-- /wp:image --></div><!-- /wp:accordion-panel --></div><!-- /wp:accordion-item --></div><!-- /wp:accordion -->',
        '<!-- wp:tabs {"anchor":"faq","activeTabIndex":1} --><div class="wp-block-tabs" id="faq"><!-- wp:tab-list {"ariaLabel":"  Questions "} --><div class="wp-block-tab-list" role="tablist"><button class="wp-block-tab-list__tab" role="tab">A</button><button class="wp-block-tab-list__tab" role="tab">B</button><button class="wp-block-tab-list__tab" role="tab">C</button></div><!-- /wp:tab-list --><!-- wp:tab-panels --><div class="wp-block-tab-panels"><!-- wp:tab-panel --><div class="wp-block-tab-panel" role="tabpanel"><p>a</p></div><!-- /wp:tab-panel --><!-- wp:tab-panel --><div class="wp-block-tab-panel" role="tabpanel"><p>b</p></div><!-- /wp:tab-panel --></div><!-- /wp:tab-panels --></div><!-- /wp:tabs -->',
        # WP_Block::process_block_bindings: core/post-data and core/term-data read the navigation item's id.
        '<!-- wp:navigation-link {"label":"Post","type":"post","id":5,"url":"/stale","kind":"post-type","metadata":{"bindings":{"url":{"source":"core/post-data","args":{"field":"link"}}}}} /-->',
        '<!-- wp:navigation-link {"label":"Page","type":"page","id":12,"kind":"post-type","metadata":{"bindings":{"url":{"source":"core/post-data","args":{"key":"link"}}}}} /-->',
        '<!-- wp:navigation-link {"label":"Missing","type":"page","id":999999999,"url":"/gone","kind":"post-type","metadata":{"bindings":{"url":{"source":"core/post-data","args":{"field":"link"}}}}} /-->',
        '<!-- wp:navigation-link {"label":"Category","type":"category","id":2,"url":"/stale","kind":"taxonomy","metadata":{"bindings":{"url":{"source":"core/term-data","args":{"field":"link"}}}}} /-->',
        '<!-- wp:navigation-link {"label":"Slug","type":"category","id":2,"url":"/stale","kind":"taxonomy","metadata":{"bindings":{"url":{"source":"core/term-data","args":{"field":"slug"}}}}} /-->',
        '<!-- wp:navigation-link {"label":"Tag","type":"tag","id":2,"url":"/stale","kind":"taxonomy","metadata":{"bindings":{"url":{"source":"core/term-data","args":{"field":"link"}}}}} /-->',
        '<!-- wp:navigation-link {"label":"Ignored","url":"/kept","kind":"custom","metadata":{"bindings":{"label":{"source":"core/post-data","args":{"field":"link"}},"url":{"source":"plugin/unknown"}}}} /-->',
        '<!-- wp:navigation-link {"label":"No field","type":"post","id":5,"url":"/kept","kind":"post-type","metadata":{"bindings":{"url":{"source":"core/post-data"}}}} /-->',
        '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:navigation-submenu {"label":"Bound","type":"page","id":12,"kind":"post-type","metadata":{"bindings":{"url":{"source":"core/post-data","args":{"field":"link"}}}}} --><!-- wp:navigation-link {"label":"Child","url":"#"} /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
    ]
    blocks.extend([
        '<!-- wp:file {"displayPreview":true} --><div class="wp-block-file"><object data="report.pdf" type="application/pdf" aria-label="Quarterly &amp; annual.pdf"></object><a href="report.pdf">Report</a></div><!-- /wp:file -->',
        '<!-- wp:file {"displayPreview":true} --><div class="wp-block-file" data-wp-context=\'{"description":"Report"}\'><object data="report.pdf" type="application/pdf" data-wp-bind--data="context.description" data-wp-bind--data-description="context.description"></object></div><!-- /wp:file -->',
        '<!-- wp:file {"displayPreview":true} --><div class="wp-block-file"><a href="report.pdf">Report</a></div><!-- /wp:file -->',
        '<!-- wp:file {"displayPreview":false} --><div class="wp-block-file"><object data="report.pdf" type="application/pdf" aria-label="report.pdf"></object></div><!-- /wp:file -->',
    ])
    full_latest_posts = '<!-- wp:latest-posts {"displayPostContent":true,"displayPostContentRadio":"full_post","postsToShow":-1} /-->'
    blocks.extend([
        full_latest_posts,
        full_latest_posts * 2,
        '<!-- wp:latest-posts {"displayPostContent":true,"displayPostContentRadio":"full_post","categories":[{"id":999}]} /-->',
        # core/loginout: anonymous default, redirectToCurrent, login form, supports and bool edge cases.
        '<!-- wp:loginout /-->',
        '<!-- wp:loginout {"redirectToCurrent":false} /-->',
        '<!-- wp:loginout {"displayLoginAsForm":true} /-->',
        '<!-- wp:loginout {"displayLoginAsForm":true,"redirectToCurrent":false,"className":"custom","anchor":"auth-box","fontSize":"small"} /-->',
        '<!-- wp:loginout {"redirectToCurrent":null,"displayLoginAsForm":"false"} /-->',
        '<!-- wp:loginout {"redirectToCurrent":0,"displayLoginAsForm":1} /-->',
        # core/post-featured-image: first-image fallback with style/link/overlay options.
        '<!-- wp:post-featured-image {"useFirstImageFromPost":true,"aspectRatio":"3/2"} /-->',
        '<!-- wp:post-featured-image {"useFirstImageFromPost":true,"isLink":true,"dimRatio":50,"overlayColor":"contrast"} /-->',
        # core/post-author: linked name, empty linkTarget, and post-KSES byline.
        '<!-- wp:post-author {"isLink":true,"linkTarget":"_blank","byline":"Written <strong>by</strong> <script>x</script>"} /-->',
        '<!-- wp:post-author {"isLink":true,"linkTarget":"","showBio":true,"avatarSize":0} /-->',
        # core/page-list: parentPageID, core/isInsideSubmenu via navigation-submenu, and non-responsive navigation.
        '<!-- wp:page-list {"parentPageID":12} /-->',
        '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:navigation-submenu {"label":"Pages","url":"#"} --><!-- wp:page-list /--><!-- /wp:navigation-submenu --><!-- /wp:navigation -->',
        '<!-- wp:navigation {"overlayMenu":"never","overlayTextColor":"contrast","overlayBackgroundColor":"base"} --><!-- wp:page-list /--><!-- /wp:navigation -->',
        # core/read-more: content KSES, empty-after-KSES, linkTarget and justifyContent edge cases.
        '<!-- wp:read-more {"content":"Read <strong>more</strong> <script>x</script> &amp; go","linkTarget":"_blank","justifyContent":"center"} /-->',
        '<!-- wp:read-more {"content":"<script>x</script>","linkTarget":""} /-->',
    ])
    # (user_id, block) pairs: anonymous blocks plus logged-in core/loginout probes.
    block_runs = [(0, block) for block in blocks] + [
        (1, '<!-- wp:loginout /-->'),
        (1, '<!-- wp:loginout {"redirectToCurrent":false} /-->'),
        (1, '<!-- wp:loginout {"displayLoginAsForm":true} /-->'),
        (1, '<!-- wp:loginout {"displayLoginAsForm":true,"redirectToCurrent":false,"className":"custom","anchor":"auth-box","fontSize":"small"} /-->'),
    ]
    return [_probe_blocks(native, root, local, binary, config, suite, paths, block_runs)]


def _probe_blocks(native, root, local, binary, config, suite, paths, block_runs, script='theme-blocks-check.php'):
    # Every reference call is an independent read-only WP-CLI process, so they
    # run in parallel. Each call gets its own input file (per process and per
    # call: concurrent harness runs share harness/.local). Results keep order.
    from concurrent.futures import ThreadPoolExecutor
    workers = max(1, int(os.environ.get('WPRS_ORACLE_WORKERS', '8')))
    counter = iter(range(10**9))

    def reference(user_id, block, block_paths):
        inputs = local / f'theme-block-inputs-{os.getpid()}-{next(counter)}.json'
        inputs.write_text(json.dumps(block_paths))
        try:
            args = [str(root / 'harness/php' / script), str(inputs), block]
            if user_id:
                args.append(str(user_id))
            return json.loads(native.wp('eval-file', *args))
        finally:
            inputs.unlink(missing_ok=True)

    def expected_for(user_id, block):
        fresh_request = (re.search(r'wp:navigation[ /]', block) is not None and '"overlayMenu":"never"' not in block) or '"slug":"header"' in block or 'wp:search' in block or 'hidden-404' in block or 'is-style-' in block or 'wp:pattern' in block or '"duotone"' in block or 'wp:accordion' in block or 'wp:tabs' in block or 'wp:playlist' in block or '"elements"' in block or '"displayAsDropdown"' in block or 'wp:gallery' in block or 'wp:media-text' in block or '"type": "sticky"' in block
        groups = [[path] for path in paths] if fresh_request else [paths]
        return [(user_id, block, group) for group in groups]

    inputs = local / f'theme-block-inputs-{os.getpid()}.json'
    inputs.write_text(json.dumps(paths))

    def actual_for(run):
        user_id, block = run
        cmd = [str(binary), 'query-check', '--block', block, '--config', str(config)]
        if user_id:
            cmd.extend(['--user', str(user_id)])
        cmd.append(str(inputs))
        result = subprocess.run(cmd, text=True, capture_output=True, timeout=60)
        if result.returncode:
            raise RuntimeError('Dynamic block probe failed: ' + result.stderr)
        return json.loads(result.stdout)

    tasks = [task for user_id, block in block_runs for task in expected_for(user_id, block)]
    with ThreadPoolExecutor(workers) as pool:
        outputs = list(pool.map(lambda task: reference(*task), tasks))
        actuals = list(pool.map(actual_for, block_runs))
    expected_by_run = {}
    for (user_id, block, _), output in zip(tasks, outputs):
        expected_by_run.setdefault((user_id, block), []).extend(output)
    differences = []
    for (user_id, block), actual in zip(block_runs, actuals):
        expected = expected_by_run.get((user_id, block), [])
        if len(actual) != len(expected):
            differences.append({'user': user_id, 'block': block, 'count': [len(expected), len(actual)]})
        differences.extend({'user': user_id, 'block': block, 'reference': want, 'wprs': got}
                           for want, got in zip(expected, actual) if want != got)
    inputs.unlink(missing_ok=True)
    return {'id': suite, 'kind': 'theme', 'passed': not differences,
            'programs': len(paths) * len(block_runs), 'differences': differences}


def pattern_cases(native, root, local, binary, selected):
    suite = 'theme:patterns'
    if selected is not None and selected != suite:
        return []
    slugs = ['twentytwentyfive/' + name for name in
             ['header', 'hidden-written-by', 'post-navigation', 'hidden-blog-heading', 'hidden-search',
              'comments', 'more-posts', 'template-query-loop', 'footer']]
    inputs = local / 'theme-pattern-inputs.json'
    inputs.write_text(json.dumps(slugs))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-patterns-check.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'theme-pattern'],
                            input=''.join(json.dumps(slug) + '\n' for slug in slugs),
                            text=True, capture_output=True, timeout=60)
    if result.returncode:
        raise RuntimeError('Pattern probe failed: ' + result.stderr)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'slug': slug, 'reference': want, 'wprs': got}
                   for slug, want, got in zip(slugs, expected, actual) if want != got]
    return [{'id': suite, 'kind': 'theme', 'passed': len(actual) == len(slugs) and not differences,
             'programs': len(slugs), 'differences': differences}]


def json_cases(native, root, local, binary, selected):
    suite = 'theme:json-data'
    if selected is not None and selected not in {suite, 'theme:json-constants', 'theme:css-variables', 'theme:css-presets', 'theme:css-root-layout', 'theme:css-body', 'theme:css-styles', 'theme:css-front', 'theme:remove-insecure-properties', 'theme:global-helpers', 'theme:style-engine', 'theme:theme-json-resolver', 'theme:theme-json-methods', 'theme:duotone-methods', 'theme:block-template-api'}:
        return []
    if selected == 'theme:remove-insecure-properties':
        return [_remove_insecure_properties_case(native, root, local, binary)]
    if selected == 'theme:global-helpers':
        return [_global_helpers_case(native, root, local, binary)]
    if selected == 'theme:style-engine':
        return [_style_engine_case(native, root, local, binary)]
    if selected == 'theme:theme-json-resolver':
        return [_theme_json_resolver_case(native, root, local, binary)]
    if selected == 'theme:theme-json-methods':
        return [_theme_json_methods_case(native, root, local, binary)]
    if selected == 'theme:duotone-methods':
        return [_duotone_methods_case(native, root, local, binary)]
    if selected == 'theme:block-template-api':
        return [_block_template_api_case(native, root, local, binary)]
    if selected == 'theme:json-constants':
        expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-json-constants.php')))
        result = subprocess.run([str(binary), 'vectors', 'theme-json-constants'], input='null\n',
                                text=True, capture_output=True, timeout=60, check=True)
        return [{'id': selected, 'kind': 'theme', 'passed': json.loads(result.stdout) == expected}]
    documents = [None,
        {'version': 3, 'settings': {'appearanceTools': True, 'spacing': {'blockGap': None}}},
        {'version': 3, 'settings': {'color': {'palette': [{'slug': 'mine', 'name': 'Mine', 'color': '#123456'}]},
                                  'blocks': {'core/paragraph': {'color': {'palette': []}}}},
         'styles': {'elements': {'link': {':hover': {'color': {'text': 'var:preset|color|mine'}}}}}},
        {'version': 3, 'settings': {'spacing': {'units': ['px'], 'spacingScale': {'steps': 4, 'mediumStep': 16, 'unit': 'px', 'operator': '+', 'increment': 2}}}},
        {'version': 3, 'settings': {'spacing': {'spacingScale': {'increment': 2},
                                              'spacingSizes': [{'slug': '50', 'name': 'Middle', 'size': '42px'}]}}},
        {'version': 3, 'settings': {'lightbox': {'enabled': 'invalid', 'allowEditing': False}, 'unknown': True},
         'styles': {'blocks': {'unknown/block': {'color': {'text': 'red'}},
                               'core/button': {'variations': {'outline': {'border': {'width': '4px'}}, 'unknown': {'color': {'text': 'red'}}}}}}},
        {'version': 3, 'settings': {'typography': {'fontFamilies': [{'slug': 'demo', 'name': 'Demo', 'fontFamily': 'Demo',
                                        'unrecognized': True, 'fontFace': [{'fontFamily': 'Demo', 'src': ['demo.woff2'], 'unrecognized': True}]}]}}},
        {'version': 3, 'styles': {'background': {'backgroundImage': {'url': 'custom.png'}}}},
        {'version': 3, 'styles': {'variations': {'text-display': {'color': {'text': 'red'}}},
                                'blocks': {'core/heading': {'variations': {'text-display': {'color': {'text': 'blue'}}}}}}},
        {'version': 3, 'settings': {'blocks': {'core/button': {'typography': {'fontFamilies': [{'slug': 'demo', 'fontFamily': 'Demo'}]},
                                                            'dimensions': {'dimensionSizes': [{'slug': 'cardWidth', 'size': '12rem'}]}}},
                                  'custom': {'lineHeight': {'tight': 1.1}, 'HTTPServer': 'yes'}}},
        {'version': 3, 'settings': {'typography': {'fluid': {'minViewportWidth': '400px', 'maxViewportWidth': '1400px'},
                                  'fontSizes': [{'slug': 'tiny', 'size': '10px'}, {'slug': 'hero', 'size': '64px'},
                                                {'slug': 'fixed', 'size': '2rem', 'fluid': False},
                                                {'slug': 'manual', 'size': '4rem', 'fluid': {'min': '20px', 'max': '4rem'}}]}}},
        {'version': 3, 'settings': {'useRootPaddingAwareAlignments': False,
                                  'layout': {'contentSize': None, 'wideSize': None}}},
        {'version': 3, 'settings': {'layout': {'contentSize': None, 'wideSize': '1000px'}},
         'styles': {'spacing': {'blockGap': '12px'}}},
        {'version': 3, 'settings': {'layout': {'contentSize': '40rem', 'wideSize': None}},
         'styles': {'spacing': {'blockGap': '0'}}},
        {'version': 3, 'styles': {'blocks': {
            'core/group': {'css': 'color: red; & p{margin: 0} & .x{padding: 1px}'},
            'core/separator': {'color': {'background': '#ff0000'}},
            'core/quote': {'elements': {'link': {'color': {'text': 'green'}, ':hover': {'color': {'text': 'blue'}}},
                                        'h2': {'typography': {'fontSize': '3rem'}}}},
            'core/paragraph': {'typography': {'textIndent': '1em', 'lineHeight': '1.2'}},
            'core/image': {'border': {'radius': '4px'}, 'dimensions': {'aspectRatio': '4/3'}}}},
         'settings': {'typography': {'textIndent': 'all'}}},
        {'version': 3, 'styles': {'spacing': {'blockGap': {'top': '1rem', 'left': '2rem'}},
                                 'blocks': {'core/columns': {'spacing': {'blockGap': {'top': '3px', 'left': '3px'}}},
                                            'core/buttons': {'spacing': {'blockGap': '7px'}},
                                            'core/post-title': {'typography': {'fontSize': 'var:preset|font-size|large'},
                                                                'color': {'text': {'ref': 'styles.color.text'}}}}}},
        None,  # Verify that the preceding custom layers never leak to the next request.
        {'version': 3, 'styles': {'background': {'backgroundImage': {'url': 'root.png'},
                                                 'gradient': 'linear-gradient(red,blue)'},
                                 'blocks': {
            'core/group': {'background': {'backgroundImage': {'url': 'https://example.com/a.png', 'id': 5},
                                          'backgroundSize': 'contain',
                                          'gradient': 'linear-gradient(90deg,red,blue)'}},
            'core/quote': {'background': {'gradient': 'var(--wp--preset--gradient--vivid)'}},
            'core/columns': {'background': {'backgroundImage': "url('plain.png')", 'backgroundRepeat': 'no-repeat'}},
            'core/cover': {'background': {'backgroundImage': {'id': 7}}},
            'core/paragraph': {'background': {'backgroundImage': {'url': 'p.png', 'id': 9}, 'backgroundSize': 'auto'}},
            'core/image': {'background': {'backgroundImage': {'ref': 'styles.background.backgroundImage'}}}}}},
        {'version': 3, 'styles': {'background': {'gradient': 'linear-gradient(red,blue)'},
                                 'elements': {'button': {'background': {'backgroundImage': {'url': "o'q.png"}}}}}},
        {'version': 3, 'styles': {'blocks': {
            'core/group': {'css': 'color: red; &::before{content: "a"} & ::after{content: "b"} & > ::marker{color: blue}'
                                  ' & .x::first-line{color: green} &:hover::before{color: teal}'},
            'core/quote': {'css': '& .a ::before ::before{margin: 0} &::-webkit-scrollbar{display: none}'
                                  ' & p::before, & p::after{padding: 1px} &::{color: red}'},
            'core/heading': {'css': '&\t~::backdrop{opacity: 0}'},
            'core/button': {'variations': {'outline': {'css': '&::after{content: "c"} & span ::before{color: red}'}}}}}},
    ]
    inputs = local / 'theme-json-inputs.json'
    inputs.write_text(json.dumps(documents))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-json-data.php'), str(inputs)))
    variables = [row.pop('variables') for row in expected]
    presets = [row.pop('presets') for row in expected]
    root_layouts = [row.pop('root_layout') for row in expected]
    bodies = [row.pop('body') for row in expected]
    styles = [row.pop('styles') for row in expected]
    fronts = [row.pop('front') for row in expected]
    result = subprocess.run([str(binary), 'vectors', 'theme-json'],
                            input=''.join(json.dumps(doc) + '\n' for doc in documents),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'document': doc, 'reference': want, 'wprs': got}
                   for doc, want, got in zip(documents, expected, actual) if want != got]
    css_result = subprocess.run([str(binary), 'vectors', 'theme-css-variables'],
                                input=''.join(json.dumps(doc) + '\n' for doc in documents),
                                text=True, capture_output=True, timeout=60, check=True)
    actual_css = [json.loads(line) for line in css_result.stdout.splitlines()]
    css_differences = [{'document': doc, 'reference': want, 'wprs': got}
                       for doc, want, got in zip(documents, variables, actual_css) if want != got]
    presets_result = subprocess.run([str(binary), 'vectors', 'theme-css-presets'],
                                    input=''.join(json.dumps(doc) + '\n' for doc in documents),
                                    text=True, capture_output=True, timeout=60, check=True)
    actual_presets = [json.loads(line) for line in presets_result.stdout.splitlines()]
    preset_differences = [{'document': doc, 'reference': want, 'wprs': got}
                         for doc, want, got in zip(documents, presets, actual_presets) if want != got]
    layout_result = subprocess.run([str(binary), 'vectors', 'theme-css-root-layout'],
                                  input=''.join(json.dumps(doc) + '\n' for doc in documents),
                                  text=True, capture_output=True, timeout=60, check=True)
    actual_layouts = [json.loads(line) for line in layout_result.stdout.splitlines()]
    layout_differences = [{'document': doc, 'reference': want, 'wprs': got}
                          for doc, want, got in zip(documents, root_layouts, actual_layouts) if want != got]
    body_result = subprocess.run([str(binary), 'vectors', 'theme-css-body'],
                                input=''.join(json.dumps(doc) + '\n' for doc in documents),
                                text=True, capture_output=True, timeout=60, check=True)
    actual_bodies = [json.loads(line) for line in body_result.stdout.splitlines()]
    body_differences = [{'document': doc, 'reference': want, 'wprs': got}
                        for doc, want, got in zip(documents, bodies, actual_bodies) if want != got]
    styles_result = subprocess.run([str(binary), 'vectors', 'theme-css-styles'],
                                   input=''.join(json.dumps(doc) + '\n' for doc in documents),
                                   text=True, capture_output=True, timeout=60, check=True)
    actual_styles = [json.loads(line) for line in styles_result.stdout.splitlines()]
    styles_differences = [{'document': doc, 'reference': want, 'wprs': got}
                          for doc, want, got in zip(documents, styles, actual_styles) if want != got]
    front_result = subprocess.run([str(binary), 'vectors', 'theme-css-front'],
                                  input=''.join(json.dumps(doc) + '\n' for doc in documents),
                                  text=True, capture_output=True, timeout=60, check=True)
    actual_fronts = [json.loads(line) for line in front_result.stdout.splitlines()]
    front_differences = [{'document': doc, 'reference': want, 'wprs': got}
                         for doc, want, got in zip(documents, fronts, actual_fronts) if want != got]
    constants = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-json-constants.php')))
    return [{'id': suite, 'kind': 'theme', 'passed': len(actual) == len(documents) and not differences,
             'programs': len(documents), 'differences': differences},
            {'id': 'theme:css-variables', 'kind': 'theme', 'passed': len(actual_css) == len(documents) and not css_differences,
             'programs': len(documents), 'differences': css_differences},
            {'id': 'theme:css-presets', 'kind': 'theme', 'passed': len(actual_presets) == len(documents) and not preset_differences,
             'programs': len(documents), 'differences': preset_differences},
            {'id': 'theme:css-root-layout', 'kind': 'theme', 'passed': len(actual_layouts) == len(documents) and not layout_differences,
             'programs': len(documents), 'differences': layout_differences},
            {'id': 'theme:css-front', 'kind': 'theme', 'passed': len(actual_fronts) == len(documents) and not front_differences,
             'programs': len(documents), 'differences': front_differences},
            {'id': 'theme:css-styles', 'kind': 'theme', 'passed': len(actual_styles) == len(documents) and not styles_differences,
             'programs': len(documents), 'differences': styles_differences},
            {'id': 'theme:css-body', 'kind': 'theme', 'passed': len(actual_bodies) == len(documents) and not body_differences,
             'programs': len(documents), 'differences': body_differences},
            {'id': 'theme:json-constants', 'kind': 'theme',
             'passed': constants == json.loads((root / 'wp-includes/wprs-theme/data/theme-json-constants.json').read_text())},
            _remove_insecure_properties_case(native, root, local, binary),
            _global_helpers_case(native, root, local, binary),
            _style_engine_case(native, root, local, binary),
            _theme_json_resolver_case(native, root, local, binary),
            _theme_json_methods_case(native, root, local, binary),
            _duotone_methods_case(native, root, local, binary),
            _block_template_api_case(native, root, local, binary)]


def _remove_insecure_properties_case(native, root, local, binary):
    cases = [
        # Empty user document.
        {'doc': {'version': 3}, 'origin': 'custom', 'edit_css': False},
        # Safe and unsafe root styles, indirect properties, and custom CSS stripped without edit_css.
        {'doc': {'version': 3, 'styles': {
            'color': {'text': '#112233', 'background': 'expression(alert(1))'},
            'spacing': {'blockGap': '1.5rem'},
            'background': {
                'backgroundImage': {'url': 'https://example.com/bg.png'},
                'gradient': 'linear-gradient(red, blue)',
            },
            'css': 'body { color: red; }',
        }}, 'origin': 'custom', 'edit_css': False},
        # Same with edit_css = true preserves css (and raw input on nodes with css).
        {'doc': {'version': 3, 'styles': {
            'color': {'text': '#112233'},
            'css': 'body { color: red; }',
        }}, 'origin': 'custom', 'edit_css': True},
        # Unsafe indirect properties (backgroundImage.url with javascript:, unsafe blockGap).
        {'doc': {'version': 3, 'styles': {
            'spacing': {'blockGap': {'top': '1rem', 'left': 'expression(1)'}},
            'background': {
                'backgroundImage': {'url': 'javascript:alert(1)'},
                'gradient': 'url(javascript:alert(1))',
            },
        }}, 'origin': 'custom', 'edit_css': False},
        # Element styles and pseudo selectors (safe + unsafe).
        {'doc': {'version': 3, 'styles': {
            'elements': {
                'link': {
                    'color': {'text': '#0055aa'},
                    ':hover': {'color': {'text': '#003377', 'background': 'expression(1)'}},
                    ':focus': {'color': {'text': 'expression(2)'}},
                },
                'button': {
                    'border': {'radius': '4px'},
                    ':hover': {'color': {'background': '#222'}},
                },
            },
        }}, 'origin': 'custom', 'edit_css': False},
        # Block styles, inner elements, block pseudo-selectors, variations (with nested blocks & elements).
        {'doc': {'version': 3, 'styles': {
            'blocks': {
                'core/group': {
                    'color': {'text': '#111', 'background': 'url(javascript:x)'},
                    'css': '& p { color: red; }',
                    'elements': {
                        'link': {'color': {'text': 'green'}, ':hover': {'color': {'text': 'blue'}}},
                    },
                    'variations': {
                        'section-1': {
                            'color': {'background': '#eee', 'text': 'expression(1)'},
                            'elements': {
                                'link': {'color': {'text': '#333'}, ':hover': {'color': {'text': '#666'}}},
                            },
                            'blocks': {
                                'core/paragraph': {
                                    'color': {'text': '#444'},
                                    'elements': {'link': {'color': {'text': '#555'}}},
                                },
                            },
                        },
                    },
                },
                'core/button': {
                    'color': {'text': '#fff'},
                    ':hover': {'color': {'background': '#000'}},
                    'variations': {
                        'outline': {'border': {'width': '2px', 'color': 'expression(1)'}},
                    },
                },
            },
        }}, 'origin': 'custom', 'edit_css': False},
        # Responsive @mobile/@tablet styles with custom settings.viewport.
        {'doc': {'version': 3,
                 'settings': {'viewport': {'mobile': '480px', 'tablet': '900px'}},
                 'styles': {
                     'color': {'text': '#111'},
                     '@mobile': {
                         'color': {'text': '#222', 'background': 'expression(1)'},
                         'elements': {'link': {'color': {'text': '#333'}}},
                     },
                     'blocks': {
                         'core/group': {
                             'color': {'text': '#444'},
                             '@tablet': {
                                 'color': {'text': '#555'},
                                 'css': '& { color: red; }',
                                 'elements': {'link': {'color': {'text': '#666'}}},
                             },
                         },
                     },
                 }}, 'origin': 'custom', 'edit_css': False},
        # Settings: presets (valid, unsafe name, unsafe slug, unsafe CSS value, duotone, fontSizes),
        # indirect properties (contentSize/wideSize), typed booleans, and block settings.
        {'doc': {'version': 3, 'settings': {
            'color': {
                'custom': True,
                'palette': {
                    'custom': [
                        {'slug': 'brand', 'name': 'Brand', 'color': '#123456'},
                        {'slug': 'bad<slug', 'name': 'Bad Slug', 'color': '#123456'},
                        {'slug': 'bad-name', 'name': '<b>Evil</b>', 'color': '#123456'},
                        {'slug': 'bad-css', 'name': 'Bad CSS', 'color': 'expression(alert(1))'},
                    ],
                },
                'gradients': {
                    'custom': [
                        {'slug': 'nice', 'name': 'Nice', 'gradient': 'linear-gradient(red,blue)'},
                        {'slug': 'evil', 'name': 'Evil', 'gradient': 'expression(1)'},
                    ],
                },
                'duotone': {
                    'custom': [
                        {'slug': 'duo', 'name': 'Duo', 'colors': ['#000', '#fff']},
                    ],
                },
            },
            'typography': {
                'lineHeight': True,
                'fontSizes': {
                    'custom': [
                        {'slug': 'big', 'name': 'Big', 'size': '2rem'},
                        {'slug': 'bad-size', 'name': 'Bad', 'size': 'expression(1)'},
                    ],
                },
            },
            'layout': {
                'contentSize': '645px',
                'wideSize': 'expression(alert(1))',
            },
            'lightbox': {
                'enabled': True,
                'allowEditing': False,
            },
            'blocks': {
                'core/paragraph': {
                    'color': {
                        'custom': False,
                        'palette': {
                            'custom': [{'slug': 'p-col', 'name': 'Para', 'color': '#abcdef'}],
                        },
                    },
                },
            },
        }}, 'origin': 'custom', 'edit_css': False},
    ]
    inputs = local / 'theme-json-insecure-inputs.json'
    inputs.write_text(json.dumps(cases))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-json-insecure.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'theme-remove-insecure-properties'],
                            input=''.join(json.dumps(c) + '\n' for c in cases),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'case': c, 'reference': want, 'wprs': got}
                   for c, want, got in zip(cases, expected, actual) if want != got]
    return {'id': 'theme:remove-insecure-properties', 'kind': 'theme',
            'passed': len(actual) == len(cases) and not differences,
            'programs': len(cases), 'differences': differences}


def _global_helpers_case(native, root, local, binary):
    cases = [
        # wp_get_global_settings: root, nested path, block context, missing path
        {'op': 'wp_get_global_settings', 'path': [], 'context': {}},
        {'op': 'wp_get_global_settings', 'path': ['color', 'palette'], 'context': {}},
        {'op': 'wp_get_global_settings', 'path': ['layout', 'contentSize'], 'context': {}},
        {'op': 'wp_get_global_settings', 'path': ['typography', 'fontSizes'], 'context': {'block_name': 'core/paragraph'}},
        {'op': 'wp_get_global_settings', 'path': ['color', 'custom'], 'context': {'block_name': 'core/button'}},
        {'op': 'wp_get_global_settings', 'path': ['nonexistent', 'key'], 'context': {}},
        # wp_get_global_styles: root, path, block context, resolve-variables transform
        {'op': 'wp_get_global_styles', 'path': [], 'context': {}},
        {'op': 'wp_get_global_styles', 'path': ['color', 'background'], 'context': {}},
        {'op': 'wp_get_global_styles', 'path': ['color', 'background'], 'context': {'transforms': ['resolve-variables']}},
        {'op': 'wp_get_global_styles', 'path': ['elements', 'link'], 'context': {}},
        {'op': 'wp_get_global_styles', 'path': ['color'], 'context': {'block_name': 'core/button', 'transforms': ['resolve-variables']}},
        {'op': 'wp_get_global_styles', 'path': [], 'context': {'block_name': 'core/heading'}},
        {'op': 'wp_get_global_styles', 'path': ['missing'], 'context': {}},
        # WP_Theme_JSON::resolve_variables
        {'op': 'resolve_variables', 'origin': 'theme', 'doc': {
            'version': 3,
            'settings': {
                'color': {'palette': [{'slug': 'brand', 'name': 'Brand', 'color': '#123456'}]},
                'typography': {'fontSizes': [{'slug': 'large', 'name': 'Large', 'size': '2rem'}]},
                'custom': {'spacing': {'small': '0.5rem'}},
            },
            'styles': {
                'color': {'text': 'var:preset|color|brand', 'background': 'var(--wp--preset--color--brand)'},
                'typography': {'fontSize': 'var:preset|font-size|large'},
                'spacing': {'blockGap': 'var:custom|spacing|small'},
                'blocks': {
                    'core/paragraph': {
                        'color': {'text': 'var:preset|color|brand'},
                    },
                },
            },
        }},
        # wp_get_block_css_selector: registered blocks + custom block types + fallback
        {'op': 'wp_get_block_css_selector', 'block_name': 'core/paragraph', 'target': 'root', 'fallback': False},
        {'op': 'wp_get_block_css_selector', 'block_name': 'core/paragraph', 'target': 'root', 'fallback': True},
        {'op': 'wp_get_block_css_selector', 'block_name': 'core/image', 'target': 'border', 'fallback': False},
        {'op': 'wp_get_block_css_selector', 'block_name': 'core/image', 'target': ['border', 'radius'], 'fallback': True},
        {'op': 'wp_get_block_css_selector', 'block_name': 'core/button', 'target': 'root', 'fallback': False},
        {'op': 'wp_get_block_css_selector', 'block_name': 'core/button', 'target': 'typography.fontSize', 'fallback': True},
        {'op': 'wp_get_block_css_selector', 'block_type': {
            'name': 'test/custom',
            'selectors': {
                'root': '.wp-block-test-custom',
                'color': {'root': '.wp-block-test-custom__inner', 'text': '.wp-block-test-custom__text'},
                'border': '.wp-block-test-custom__border',
            },
            'supports': {},
        }, 'target': 'color.text', 'fallback': False},
        {'op': 'wp_get_block_css_selector', 'block_type': {
            'name': 'test/custom',
            'selectors': {
                'root': '.wp-block-test-custom',
                'color': {'root': '.wp-block-test-custom__inner'},
            },
            'supports': {},
        }, 'target': 'color.background', 'fallback': True},
        {'op': 'wp_get_block_css_selector', 'block_type': {
            'name': 'test/legacy',
            'selectors': {},
            'supports': {
                '__experimentalSelector': '.legacy-root',
                'color': {'__experimentalSelector': '.legacy-color'},
            },
        }, 'target': 'color.text', 'fallback': True},
        {'op': 'wp_get_block_css_selector', 'block_type': {
            'name': 'test/empty',
            'selectors': {},
            'supports': {},
        }, 'target': 'border.color', 'fallback': False},
        # wp_theme_has_theme_json and theme data helpers
        {'op': 'wp_theme_has_theme_json'},
        {'op': 'wp_get_theme_data_custom_templates'},
        {'op': 'wp_get_theme_data_template_parts'},
        {'op': 'wp_get_theme_directory_pattern_slugs'},
        # WP_Theme_JSON accessors: get_settings, get_raw_data, get_data, get_custom_css
        {'op': 'get_settings', 'origin': 'theme', 'doc': {
            'version': 3,
            'settings': {
                'color': {'palette': [{'slug': 'a', 'name': 'A', 'color': '#111'}]},
                'blocks': {'core/paragraph': {'color': {'custom': False}}},
            },
        }},
        {'op': 'get_raw_data', 'origin': 'theme', 'doc': {
            'version': 3,
            'settings': {'color': {'custom': True}},
            'styles': {'color': {'text': '#222'}},
        }},
        {'op': 'get_data', 'origin': 'theme', 'doc': {
            'version': 3,
            'settings': {'color': {'custom': True}},
            'styles': {'color': {'text': '#222'}},
        }},
        {'op': 'get_custom_css', 'origin': 'custom', 'doc': {
            'version': 3,
            'styles': {'css': 'body { color: red; }'},
        }},
        {'op': 'get_custom_css', 'origin': 'theme', 'doc': {'version': 3}},
        # get_custom_templates, get_template_parts, get_patterns
        {'op': 'get_custom_templates', 'doc': {
            'version': 3,
            'customTemplates': [
                {'name': 'blank', 'title': 'Blank', 'postTypes': ['page', 'post']},
                {'name': 'no-title', 'title': 'No Title'},
            ],
        }},
        {'op': 'get_template_parts', 'doc': {
            'version': 3,
            'templateParts': [
                {'name': 'header', 'title': 'Header', 'area': 'header'},
                {'name': 'footer', 'area': 'footer'},
            ],
        }},
        {'op': 'get_patterns', 'doc': {
            'version': 3,
            'patterns': ['twentytwentyfive/hero', 'core/query-grid-posts'],
        }},
        # get_element_class_name
        {'op': 'get_element_class_name', 'element': 'button'},
        {'op': 'get_element_class_name', 'element': 'caption'},
        {'op': 'get_element_class_name', 'element': 'link'},
        {'op': 'get_element_class_name', 'element': 'unknown'},
        # get_from_editor_settings
        {'op': 'get_from_editor_settings', 'settings': {
            'disableCustomColors': True,
            'disableCustomFontSizes': True,
            'disableCustomGradients': False,
            'enableCustomLineHeight': True,
            'enableCustomUnits': ['px', 'em'],
            'enableCustomSpacing': True,
            'colors': [{'slug': 'red', 'name': 'Red', 'color': '#f00'}],
            'fontSizes': [{'slug': 'sm', 'name': 'Small', 'size': 12}],
            'gradients': [{'slug': 'g', 'name': 'G', 'gradient': 'linear-gradient(#000,#fff)'}],
        }},
    ]
    inputs = local / 'theme-global-helpers-inputs.json'
    inputs.write_text(json.dumps(cases))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-global-helpers.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'theme-global-helpers'],
                            input=''.join(json.dumps(c) + '\n' for c in cases),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'case': c, 'reference': want, 'wprs': got}
                   for c, want, got in zip(cases, expected, actual) if want != got]
    return {'id': 'theme:global-helpers', 'kind': 'theme',
            'passed': len(actual) == len(cases) and not differences,
            'programs': len(cases), 'differences': differences}


def _style_engine_case(native, root, local, binary):
    cases = [
        # WP_Style_Engine_CSS_Declarations: add, add_many, remove, remove_many, sanitize_property, important, prettify
        {'op': 'declarations',
         'init': {'Color': '  #112233  ', 'margin-top': '10px', 'bad!prop': '1em', 'empty': '   ', 'num': 42},
         'ops': [
             {'action': 'add', 'property': 'padding', 'value': '1rem', 'options': {'important': True}},
             {'action': 'add', 'property': 'border-color', 'value': '<b>red</b>', 'options': {'important': True}},
             {'action': 'add_many', 'declarations': {'background-color': 'blue', 'line-height': '1.5'}},
             {'action': 'remove', 'property': 'margin-top'},
             {'action': 'remove_many', 'properties': ['line-height', 'missing']},
         ],
         'prettify': False, 'indent': 0},
        {'op': 'declarations',
         'init': {'color': 'red', 'padding': '2rem'},
         'ops': [
             {'action': 'add', 'property': 'color', 'value': 'green', 'options': {'important': True}},
             {'action': 'add', 'property': 'color', 'value': 'blue', 'options': {'important': False}},
             {'action': 'add', 'property': 'margin', 'value': '0', 'options': {'important': True}},
             {'action': 'add', 'property': 'background', 'value': 'expression(alert(1))', 'options': {'important': True}},
         ],
         'prettify': True, 'indent': 0},
        {'op': 'declarations',
         'init': {'color': '#fff', 'padding-left': '12px'},
         'ops': [{'action': 'add', 'property': 'margin-top', 'value': '4px', 'options': {'important': True}}],
         'prettify': True, 'indent': 2},
        # WP_Style_Engine_CSS_Rule: raw, object with important, set_selector, set_rules_group, multi-selector prettify
        {'op': 'css_rule', 'selector': '.a,  .b , .c', 'declarations': {'color': 'red', 'margin': '0'}, 'prettify': False},
        {'op': 'css_rule', 'selector': '.a,  .b , .c', 'declarations': {'color': 'red', 'margin': '0'}, 'prettify': True, 'indent': 0},
        {'op': 'css_rule', 'selector': '.box', 'rules_group': '@media (min-width: 80rem)',
         'declarations_object': {'init': {'color': 'navy'}, 'ops': [
             {'action': 'add', 'property': 'padding', 'value': '1rem', 'options': {'important': True}},
         ]},
         'extra_declarations': {'margin': '2rem'},
         'extra_declarations_object': {'init': {}, 'ops': [
             {'action': 'add', 'property': 'display', 'value': 'flex', 'options': {'important': True}},
         ]},
         'prettify': True, 'indent': 1},
        {'op': 'css_rule', 'selector': '.old', 'set_selector': '.new', 'set_rules_group': '@layer base',
         'declarations': {'font-size': '16px'}, 'prettify': False},
        {'op': 'css_rule', 'selector': '.empty', 'declarations': {'color': ''}, 'prettify': False},
        # WP_Style_Engine_CSS_Rules_Store: get_store, get_stores, set_name, get_name, add_rule, get_all_rules, remove_rule
        {'op': 'store', 'store_name': ''},
        {'op': 'store', 'store_name': 'block-supports', 'rename': 'renamed-store',
         'rules': [
             {'selector': '  .one  ', 'declarations': {'color': 'red'}},
             {'selector': '.one', 'declarations': {'background-color': 'white'}},
             {'selector': '.two', 'rules_group': '@media (max-width: 600px)', 'declarations': {'padding': '10px'}},
             {'selector': '   ', 'declarations': {'color': 'blue'}},
             {'selector': '.drop-me', 'declarations': {'margin': '1px'}},
         ],
         'remove': ['.drop-me']},
        # WP_Style_Engine_Processor: add_store, add_rules, get_css, combine_rules_selectors (optimize + important distinction)
        {'op': 'processor',
         'stores': [{
             'name': 'ctx-a',
             'rules': [
                 {'selector': '.alpha', 'declarations': {'color': 'red', 'margin': '0'}},
                 {'selector': '.beta', 'declarations': {'margin': '0', 'color': 'red'}},
                 {'selector': '.gamma', 'declarations_object': {'init': {'margin': '0'}, 'ops': [
                     {'action': 'add', 'property': 'color', 'value': 'red', 'options': {'important': True}},
                 ]}},
                 {'selector': '.delta', 'declarations': {'padding': '4px'}, 'rules_group': '@media (min-width: 40rem)'},
             ],
         }],
         'rules': [
             {'selector': '.alpha', 'declarations': {'color': 'red'}},
             {'selector': '.delta', 'declarations': {'margin': '2px'}, 'rules_group': '@media (min-width: 40rem)'},
         ],
         'options': {'optimize': True, 'prettify': False}},
        {'op': 'processor',
         'rules': [
             {'selector': '.one', 'declarations': {'color': '#111', 'padding': '1rem'}},
             {'selector': '.two', 'declarations': {'padding': '1rem', 'color': '#111'}},
         ],
         'options': {'optimize': True, 'prettify': True}},
        # wp_style_engine_get_styles: full metadata coverage (color, border sides, spacing, typography, dimensions, shadow, background)
        {'op': 'get_styles',
         'block_styles': {
             'color': {'text': 'var:preset|color|vividCyanBlue', 'background': '#fefefe'},
             'spacing': {'padding': {'top': 'var:preset|spacing|50', 'bottom': '0'}, 'margin': '1rem'},
             'border': {
                 'radius': {'topLeft': '4px', 'bottomRight': 'var:preset|border-radius|large'},
                 'top': {'color': 'var:preset|color|contrast', 'width': '2px', 'style': 'solid'},
             },
             'typography': {
                 'fontSize': 'var:preset|font-size|large',
                 'fontFamily': 'var:preset|font-family|body',
                 'fontWeight': '700', 'lineHeight': '1.5', 'textColumns': '2',
                 'textIndent': '1em', 'writingMode': 'vertical-rl',
             },
             'dimensions': {'aspectRatio': '16/9', 'minHeight': 'var:preset|dimension|small'},
             'shadow': 'var:preset|shadow|natural',
             'background': {
                 'backgroundImage': {'url': 'https://example.com/a.jpg'},
                 'gradient': 'var:preset|gradient|vivid',
                 'backgroundPosition': '50% 50%',
                 'backgroundRepeat': 'no-repeat',
                 'backgroundSize': 'cover',
                 'backgroundAttachment': 'fixed',
             },
         },
         'options': {'selector': '.wp-block-group', 'context': 'block-supports', 'convert_vars_to_classnames': False}},
        {'op': 'get_styles',
         'block_styles': {
             'color': {'text': 'var:preset|color|primary', 'gradient': 'var:preset|gradient|cool'},
             'typography': {'fontSize': 'var:preset|font-size|small'},
         },
         'options': {'convert_vars_to_classnames': True}},
        {'op': 'get_styles',
         'block_styles': {'background': {'backgroundImage': 'linear-gradient(red, blue)'}},
         'options': {}},
        {'op': 'get_styles', 'block_styles': {}, 'options': {}},
        # wp_style_engine_get_stylesheet_from_css_rules + wp_style_engine_get_stylesheet_from_context
        {'op': 'stylesheet_from_rules',
         'css_rules': [
             {'selector': '.a', 'declarations': {'color': 'red', 'width': '3em'}},
             {'selector': '.b', 'declarations': {'width': '3em', 'color': 'red'}},
             {'selector': '.c', 'rules_group': '@layer test',
              'declarations_object': {'init': {'padding': '0'}, 'ops': [
                  {'action': 'add', 'property': 'color', 'value': 'blue', 'options': {'important': True}},
              ]}},
             {'selector': '', 'declarations': {'color': 'green'}},
             {'selector': '.no-decls', 'declarations': {}},
         ],
         'options': {'context': 'my-context', 'optimize': True, 'prettify': False},
         'context_options': {'optimize': False, 'prettify': True}},
        {'op': 'stylesheet_from_rules', 'css_rules': [], 'options': {}},
        # WP_Style_Engine::compile_css
        {'op': 'compile_css', 'declarations': {'color': 'red', 'padding': '10px'}, 'selector': '.btn'},
        {'op': 'compile_css', 'declarations': {'color': 'red', 'padding': '10px'}, 'selector': ''},
        {'op': 'compile_css', 'declarations': {}, 'selector': '.btn'},
    ]
    inputs = local / 'theme-style-engine-inputs.json'
    inputs.write_text(json.dumps(cases))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-style-engine.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'theme-style-engine'],
                            input=''.join(json.dumps(c) + '\n' for c in cases),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'case': c, 'reference': want, 'wprs': got}
                   for c, want, got in zip(cases, expected, actual) if want != got]
    return {'id': 'theme:style-engine', 'kind': 'theme',
            'passed': len(actual) == len(cases) and not differences,
            'programs': len(cases), 'differences': differences}


def _theme_json_resolver_case(native, root, local, binary):
    theme_uri_base = native.wp('eval', 'echo get_stylesheet_directory_uri();').strip()
    cases = [
        # WP_Theme_JSON_Data lifecycle (__construct, update_with, get_data, get_theme_json)
        {'op': 'theme_json_data_lifecycle', 'origin': 'theme',
         'initial': {'version': 3, 'settings': {'color': {'palette': [{'slug': 'a', 'name': 'A', 'color': '#111'}]}},
                     'styles': {'color': {'text': '#111'}}},
         'updates': [
             {'version': 3, 'styles': {'color': {'background': '#fff'}}},
             {'version': 3, 'settings': {'color': {'palette': [{'slug': 'b', 'name': 'B', 'color': '#222'}]}},
              'styles': {'color': {'text': '#333'}}},
         ]},
        {'op': 'theme_json_data_lifecycle', 'origin': 'custom',
         'initial': {'version': 3},
         'updates': [{'version': 3, 'styles': {'blocks': {'core/paragraph': {'color': {'text': '#abc'}}}}}]},
        # WP_Theme_JSON_Schema::migrate (v1->v2->v3, v2->v3, custom origin, rename_paths/rename_settings/unset_setting_by_path)
        {'op': 'schema_migrate', 'origin': 'theme', 'doc': {
            'version': 1,
            'settings': {
                'border': {'customRadius': True, 'color': True},
                'spacing': {'customMargin': False, 'customPadding': True, 'spacingSizes': [{'slug': '10', 'size': '1rem'}], 'spacingScale': {'steps': 3}},
                'typography': {'customLineHeight': True, 'fontSizes': [{'slug': 'sm', 'size': '12px'}]},
                'blocks': {'core/group': {'border': {'customRadius': False}, 'spacing': {'customPadding': True}}},
            },
        }},
        {'op': 'schema_migrate', 'origin': 'custom', 'doc': {
            'version': 2,
            'settings': {
                'typography': {'fontSizes': [{'slug': 'sm', 'size': '12px'}]},
                'spacing': {'spacingSizes': [{'slug': '10', 'size': '1rem'}], 'spacingScale': {'steps': 3}},
            },
        }},
        {'op': 'schema_migrate', 'origin': 'theme', 'doc': {
            'version': 2,
            'settings': {'spacing': {'spacingScale': {'steps': 3}}},
        }},
        # WP_Theme_JSON_Resolver origin getters & get_merged_data
        {'op': 'resolver_get_core_data'},
        {'op': 'resolver_get_block_data'},
        {'op': 'resolver_get_theme_data', 'with_supports': True},
        {'op': 'resolver_get_theme_data', 'with_supports': False},
        {'op': 'resolver_get_user_data'},
        {'op': 'resolver_get_merged_data', 'origin': 'default'},
        {'op': 'resolver_get_merged_data', 'origin': 'blocks'},
        {'op': 'resolver_get_merged_data', 'origin': 'theme'},
        {'op': 'resolver_get_merged_data', 'origin': 'custom'},
        # WP_Theme_JSON_Resolver::get_resolved_theme_uris & resolve_theme_file_uris
        {'op': 'resolver_get_resolved_theme_uris', 'theme_uri_base': theme_uri_base, 'doc': {
            'version': 3,
            'styles': {
                'background': {'backgroundImage': {'url': 'file:./assets/images/bg.png'}},
                'blocks': {
                    'core/group': {'background': {'backgroundImage': {'url': 'file:./assets/images/hero.webp'}}},
                    'core/cover': {'background': {'backgroundImage': {'url': 'https://example.com/remote.jpg'}}},
                    'core/quote': {'background': {'backgroundImage': {'url': 'file:./assets/unknown.xyz'}}},
                },
            },
        }},
        {'op': 'resolver_resolve_theme_file_uris', 'theme_uri_base': theme_uri_base, 'doc': {
            'version': 3,
            'styles': {
                'background': {'backgroundImage': {'url': 'file:./assets/images/bg.png'}},
                'blocks': {
                    'core/group': {'background': {'backgroundImage': {'url': 'file:./assets/images/hero.jpg'}}},
                },
            },
        }},
        {'op': 'resolver_resolve_theme_file_uris', 'theme_uri_base': theme_uri_base, 'doc': {
            'version': 3,
            'styles': {'color': {'text': '#000'}},
        }},
        # WP_Theme_JSON_Resolver::remove_json_comments
        {'op': 'resolver_remove_json_comments', 'input': {
            '//': 'top comment',
            'color': {'//': 'nested comment', 'text': 'red'},
            'list': [{'//': 'in list', 'a': 1}],
        }},
        # WP_Theme_JSON_Resolver::style_variation_has_scope
        {'op': 'resolver_style_variation_has_scope', 'variation': {'blockTypes': ['core/group']}, 'scope': 'block'},
        {'op': 'resolver_style_variation_has_scope', 'variation': {'blockTypes': ['core/group']}, 'scope': 'theme'},
        {'op': 'resolver_style_variation_has_scope', 'variation': {'title': 'Dark'}, 'scope': 'theme'},
        {'op': 'resolver_style_variation_has_scope', 'variation': {'title': 'Dark'}, 'scope': 'block'},
        {'op': 'resolver_style_variation_has_scope', 'variation': {'title': 'Dark'}, 'scope': 'other'},
        # WP_Theme_JSON_Resolver::inject_variations_from_block_style_variation_files
        {'op': 'resolver_inject_variation_files',
         'data': {
             'version': 3,
             'styles': {
                 'variations': {'my-section': {'color': {'text': 'blue'}}},
                 'blocks': {'core/group': {'variations': {'my-section': {'border': {'width': '2px'}}}}},
             },
         },
         'variations': [
             {'slug': 'my-section', 'title': 'My Section', 'blockTypes': ['core/group', 'core/columns'],
              'styles': {'color': {'background': 'white', 'text': 'black'}}},
             {'title': 'No Slug Style', 'blockTypes': ['core/quote'],
              'styles': {'color': {'text': 'green'}}},
             {'slug': 'empty-styles', 'blockTypes': ['core/group'], 'styles': {}},
         ]},
        # WP_Theme_JSON_Resolver::inject_variations_from_block_styles_registry
        {'op': 'resolver_inject_styles_registry',
         'data': {
             'version': 3,
             'styles': {
                 'variations': {'reg-style': {'color': {'text': 'purple'}}},
                 'blocks': {'core/quote': {'variations': {'reg-style': {'border': {'width': '1px'}}}}},
             },
         },
         'register': [
             {'block': 'core/quote', 'props': {'name': 'reg-style', 'label': 'Reg Style',
                                               'style_data': {'color': {'background': 'yellow', 'text': 'black'}}}},
             {'block': 'core/paragraph', 'props': {'name': 'no-data', 'label': 'No Data'}},
         ]},
        # WP_Theme_JSON_Resolver::get_fields_to_translate & get_style_variations
        {'op': 'resolver_get_fields_to_translate'},
        {'op': 'resolver_get_style_variations', 'scope': 'theme'},
        {'op': 'resolver_get_style_variations', 'scope': 'block'},
        # wp_register_block_style_variations_from_theme_json_partials
        {'op': 'register_partials',
         'blocks': ['core/paragraph', 'core/heading'],
         'already_registered': [],
         'variations': [
             {'slug': 'wprs-partial-one', 'title': 'Partial One', 'blockTypes': ['core/paragraph', 'core/heading'],
              'styles': {'color': {'text': 'red'}}},
             {'title': 'Partial Two Title', 'blockTypes': ['core/paragraph'],
              'styles': {'color': {'background': 'blue'}}},
             {'slug': 'wprs-partial-empty', 'blockTypes': ['core/paragraph'], 'styles': {}},
         ]},
    ]
    inputs = local / 'theme-json-resolver-inputs.json'
    inputs.write_text(json.dumps(cases))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-json-resolver.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'theme-json-resolver'],
                            input=''.join(json.dumps(c) + '\n' for c in cases),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'case': c, 'reference': want, 'wprs': got}
                   for c, want, got in zip(cases, expected, actual) if want != got]
    return {'id': 'theme:theme-json-resolver', 'kind': 'theme',
            'passed': len(actual) == len(cases) and not differences,
            'programs': len(cases), 'differences': differences}


def _theme_json_methods_case(native, root, local, binary):
    cases = [
        # convert_custom_properties
        {'op': 'convert_custom_properties', 'input': 'var:preset|color|primary'},
        {'op': 'convert_custom_properties', 'input': 'var:custom|spacing|small'},
        {'op': 'convert_custom_properties', 'input': '#123456'},
        # resolve_custom_css_format
        {'op': 'resolve_custom_css_format', 'tree': {
            'color': {'text': 'var:preset|color|contrast', 'background': '#fff'},
            'nested': ['var:preset|spacing|40', 12],
        }},
        # maybe_opt_in_into_settings + do_opt_in_into_settings
        {'op': 'maybe_opt_in_into_settings', 'theme_json': {
            'version': 3,
            'settings': {
                'appearanceTools': True,
                'border': {'color': False},
                'blocks': {
                    'core/group': {'appearanceTools': True},
                    'core/paragraph': {'appearanceTools': False},
                },
            },
        }},
        # unwrap_shared_block_style_variations
        {'op': 'unwrap_shared_block_style_variations',
         'theme_json': {
             'version': 3,
             'styles': {
                 'variations': {
                     'section-1': {'color': {'text': '#111', 'background': '#eee'}},
                 },
                 'blocks': {
                     'core/group': {
                         'variations': {
                             'section-1': {'color': {'text': '#222'}},
                         },
                     },
                 },
             },
         },
         'valid_variations': {'core/group': ['section-1'], 'core/columns': ['section-1']}},
        # get_metadata_boolean
        {'op': 'get_metadata_boolean', 'data': {}, 'path': True, 'default': False},
        {'op': 'get_metadata_boolean', 'data': {'a': {'b': True}}, 'path': ['a', 'b'], 'default': False},
        {'op': 'get_metadata_boolean', 'data': {'a': {}}, 'path': ['a', 'b'], 'default': True},
        # should_override_preset
        {'op': 'should_override_preset', 'theme_json': {}, 'path': ['settings'], 'override': True},
        {'op': 'should_override_preset',
         'theme_json': {'settings': {'color': {'defaultPalette': False}}},
         'path': ['settings', 'blocks', 'core/paragraph'],
         'override': ['color', 'defaultPalette']},
        {'op': 'should_override_preset',
         'theme_json': {'settings': {'color': {'defaultPalette': True}, 'blocks': {'core/paragraph': {'color': {'defaultPalette': False}}}}},
         'path': ['settings', 'blocks', 'core/paragraph'],
         'override': ['color', 'defaultPalette']},
        {'op': 'should_override_preset', 'theme_json': {}, 'path': ['settings'], 'override': ['color', 'defaultPalette']},
        # get_default_slugs
        {'op': 'get_default_slugs',
         'data': {'settings': {'color': {'palette': {'default': [{'slug': 'black', 'color': '#000'}, {'slug': 'white', 'color': '#fff'}]}}}},
         'node_path': ['settings']},
        # get_name_from_defaults
        {'op': 'get_name_from_defaults',
         'doc': {'version': 3, 'settings': {'color': {'palette': [{'slug': 'black', 'name': 'Black', 'color': '#000'}]}}},
         'slug': 'black', 'base_path': ['settings', 'color', 'palette']},
        {'op': 'get_name_from_defaults',
         'doc': {'version': 3, 'settings': {'color': {'palette': [{'slug': 'black', 'name': 'Black', 'color': '#000'}]}}},
         'slug': 'missing', 'base_path': ['settings', 'color', 'palette']},
        # filter_slugs
        {'op': 'filter_slugs',
         'node': [{'slug': 'black', 'color': '#000'}, {'slug': 'brand', 'color': '#123'}],
         'slugs': ['black']},
        {'op': 'filter_slugs',
         'node': [{'slug': 'brand', 'color': '#123'}],
         'slugs': []},
        # merge
        {'op': 'merge',
         'base': {
             'version': 3,
             'settings': {
                 'color': {'defaultPalette': True, 'palette': [{'slug': 'black', 'name': 'Black', 'color': '#000'}]},
                 'spacing': {'units': ['px', 'em']},
             },
             'styles': {'color': {'text': '#111'}},
         },
         'base_origin': 'default',
         'incoming': {
             'version': 3,
             'settings': {
                 'color': {'palette': [{'slug': 'black', 'color': '#010101'}, {'slug': 'brand', 'name': 'Brand', 'color': '#123456'}]},
                 'spacing': {'units': ['rem']},
             },
             'styles': {'color': {'background': '#fff'}},
         },
         'incoming_origin': 'theme'},
        # replace_slug_in_string
        {'op': 'replace_slug_in_string', 'input': '--wp--preset--color--$slug', 'slug': 'primary'},
        # flatten_tree
        {'op': 'flatten_tree', 'tree': {'some/property': 'value', 'nestedProperty': {'sub-property': 'v2'}}, 'prefix': '--wp--', 'token': '--'},
        {'op': 'flatten_tree', 'tree': {}, 'prefix': '', 'token': '--'},
        # get_settings_values_by_slug & get_settings_slugs
        {'op': 'get_settings_values_by_slug',
         'settings': {'color': {'palette': {'default': [{'slug': 'black', 'color': '#000'}], 'theme': [{'slug': 'brandColor', 'color': '#123'}]}}},
         'preset_metadata': {'path': ['color', 'palette'], 'value_key': 'color'},
         'origins': ['default', 'theme']},
        {'op': 'get_settings_slugs',
         'settings': {'color': {'palette': {'default': [{'slug': 'black', 'color': '#000'}], 'theme': [{'slug': 'brandColor', 'color': '#123'}]}}},
         'preset_metadata': {'path': ['color', 'palette']},
         'origins': ['default', 'theme']},
        # compute_preset_vars & compute_theme_vars
        {'op': 'compute_preset_vars',
         'settings': {
             'color': {'palette': {'theme': [{'slug': 'brand', 'name': 'Brand', 'color': '#123456'}]}},
             'typography': {'fontSizes': {'theme': [{'slug': 'large', 'name': 'Large', 'size': '2rem'}]}},
         },
         'origins': ['theme']},
        {'op': 'compute_theme_vars',
         'settings': {'custom': {'lineHeight': {'body': 1.5, 'heading': 1.2}}}},
        # get_setting_nodes
        {'op': 'get_setting_nodes',
         'theme_json': {'settings': {'color': {}, 'blocks': {'core/paragraph': {'color': {}}}}},
         'selectors': {'core/paragraph': {'selector': 'p', 'selectors': {'root': 'p'}}}},
        {'op': 'get_setting_nodes', 'theme_json': {}, 'selectors': {}},
        # get_blocks_metadata
        {'op': 'get_blocks_metadata',
         'blocks': ['core/paragraph', 'core/button', 'core/image', 'core/group', 'core/heading']},
        # get_valid_block_style_variations
        {'op': 'get_valid_block_style_variations',
         'blocks': ['core/group', 'core/button', 'core/image']},
        {'op': 'get_valid_block_style_variations',
         'blocks_metadata': {'core/group': {'styleVariations': {'s1': '.a', 's2': '.b'}}, 'core/paragraph': {}}},
        # get_block_nodes
        {'op': 'get_block_nodes',
         'theme_json': {
             'styles': {
                 'blocks': {
                     'core/group': {
                         'color': {'text': '#111'},
                         '@mobile': {'color': {'text': '#222'}},
                         'variations': {'section-1': {'color': {'background': '#eee'}}},
                     },
                     'core/button': {
                         'color': {'text': '#fff'},
                         ':hover': {'color': {'background': '#000'}},
                     },
                 },
             },
         },
         'options': {'include_node_paths_only': True, 'include_block_style_variations': True}},
        {'op': 'get_block_nodes',
         'theme_json': {
             'styles': {
                 'blocks': {
                     'core/group': {
                         'color': {'text': '#111'},
                         '@mobile': {'color': {'text': '#222'}},
                     },
                     'core/button': {
                         'color': {'text': '#fff'},
                         ':hover': {'color': {'background': '#000'}},
                     },
                 },
             },
         },
         'options': {'include_node_paths_only': False, 'include_block_style_variations': False}},
        # get_svg_filters
        {'op': 'get_svg_filters',
         'origin': 'theme',
         'doc': {
             'version': 3,
             'settings': {
                 'color': {
                     'duotone': [
                         {'slug': 'midnight', 'name': 'Midnight', 'colors': ['#000000', '#ffffff']},
                     ],
                 },
             },
         },
         'origins': ['theme']},
        # wp_filter_global_styles_post
        {'op': 'wp_filter_global_styles_post',
         'data': json.dumps({
             'version': 3,
             'isGlobalStylesUserThemeJSON': True,
             'styles': {
                 'color': {'text': '#112233', 'background': 'expression(alert(1))'},
                 'css': 'body { color: red; }',
             },
         }).replace('"', '\\"')},
        {'op': 'wp_filter_global_styles_post', 'data': 'not json at all'},
        {'op': 'wp_filter_global_styles_post', 'data': json.dumps({'version': 3, 'styles': {'color': {'text': '#111'}}})},
        # wp_enqueue_global_styles_css_custom_properties
        {'op': 'wp_enqueue_global_styles_css_custom_properties'},
    ]
    inputs = local / 'theme-json-methods-inputs.json'
    inputs.write_text(json.dumps(cases))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-json-methods.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'theme-json-methods'],
                            input=''.join(json.dumps(c) + '\n' for c in cases),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'case': c, 'reference': want, 'wprs': got}
                   for c, want, got in zip(cases, expected, actual) if want != got]
    return {'id': 'theme:theme-json-methods', 'kind': 'theme',
            'passed': len(actual) == len(cases) and not differences,
            'programs': len(cases), 'differences': differences}


def _duotone_methods_case(native, root, local, binary):
    cases = [
        # colord_clamp
        {'op': 'colord_clamp', 'number': 0.5, 'min': 0, 'max': 1},
        {'op': 'colord_clamp', 'number': -5, 'min': 0, 'max': 255},
        {'op': 'colord_clamp', 'number': 300, 'min': 0, 'max': 255},
        # colord_clamp_hue
        {'op': 'colord_clamp_hue', 'degrees': 0},
        {'op': 'colord_clamp_hue', 'degrees': 120},
        {'op': 'colord_clamp_hue', 'degrees': 450},
        {'op': 'colord_clamp_hue', 'degrees': -30},
        # colord_parse_hue
        {'op': 'colord_parse_hue', 'value': 180, 'unit': 'deg'},
        {'op': 'colord_parse_hue', 'value': 200, 'unit': 'grad'},
        {'op': 'colord_parse_hue', 'value': 0.5, 'unit': 'turn'},
        {'op': 'colord_parse_hue', 'value': 3.141592653589793, 'unit': 'rad'},
        # colord_parse_hex
        {'op': 'colord_parse_hex', 'hex': '#000'},
        {'op': 'colord_parse_hex', 'hex': '#f0a8'},
        {'op': 'colord_parse_hex', 'hex': '#123456'},
        {'op': 'colord_parse_hex', 'hex': '#12345680'},
        {'op': 'colord_parse_hex', 'hex': '#12345'},
        {'op': 'colord_parse_hex', 'hex': 'not-a-hex'},
        # colord_clamp_rgba
        {'op': 'colord_clamp_rgba', 'rgba': {'r': -10, 'g': 128, 'b': 300, 'a': 1.5}},
        # colord_parse_rgba_string
        {'op': 'colord_parse_rgba_string', 'input': 'rgb(255, 128, 0)'},
        {'op': 'colord_parse_rgba_string', 'input': 'rgba(255, 0, 128, 0.5)'},
        {'op': 'colord_parse_rgba_string', 'input': 'rgb(100%, 50%, 0%)'},
        {'op': 'colord_parse_rgba_string', 'input': 'rgb(10 20 30 / 50%)'},
        {'op': 'colord_parse_rgba_string', 'input': 'rgb(100%, 50, 0)'},
        {'op': 'colord_parse_rgba_string', 'input': 'invalid'},
        # colord_clamp_hsla
        {'op': 'colord_clamp_hsla', 'hsla': {'h': -60, 's': 150, 'l': -10, 'a': 2}},
        # colord_hsla_to_hsva / colord_hsva_to_rgba / colord_hsla_to_rgba
        {'op': 'colord_hsla_to_hsva', 'hsla': {'h': 120, 's': 100, 'l': 50, 'a': 1}},
        {'op': 'colord_hsla_to_hsva', 'hsla': {'h': 240, 's': 0, 'l': 0, 'a': 0.5}},
        {'op': 'colord_hsva_to_rgba', 'hsva': {'h': 120, 's': 100, 'v': 100, 'a': 1}},
        {'op': 'colord_hsva_to_rgba', 'hsva': {'h': 210, 's': 50, 'v': 80, 'a': 0.5}},
        {'op': 'colord_hsla_to_rgba', 'hsla': {'h': 30, 's': 80, 'l': 40, 'a': 0.75}},
        # colord_parse_hsla_string
        {'op': 'colord_parse_hsla_string', 'input': 'hsl(120, 100%, 50%)'},
        {'op': 'colord_parse_hsla_string', 'input': 'hsla(240deg, 50%, 50%, 0.5)'},
        {'op': 'colord_parse_hsla_string', 'input': 'hsl(0.5turn 100% 50% / 50%)'},
        {'op': 'colord_parse_hsla_string', 'input': 'hsl(200grad, 50%, 25%)'},
        {'op': 'colord_parse_hsla_string', 'input': 'bad'},
        # colord_parse
        {'op': 'colord_parse', 'input': '#ff0088'},
        {'op': 'colord_parse', 'input': 'rgb(10, 20, 30)'},
        {'op': 'colord_parse', 'input': 'hsl(180, 50%, 50%)'},
        {'op': 'colord_parse', 'input': 'unset'},
        # get_slug_from_attribute / is_preset
        {'op': 'get_slug_from_attribute', 'attr': 'var:preset|duotone|dark-grayscale'},
        {'op': 'get_slug_from_attribute', 'attr': 'var(--wp--preset--duotone--midnight)'},
        {'op': 'get_slug_from_attribute', 'attr': 'unset'},
        {'op': 'get_slug_from_attribute', 'attr': ['#000', '#fff']},
        {'op': 'is_preset', 'attr': 'var:preset|duotone|dark-grayscale'},
        {'op': 'is_preset', 'attr': 'var:preset|duotone|nonexistent'},
        {'op': 'is_preset', 'attr': ['#000', '#fff']},
        # string helpers
        {'op': 'get_css_custom_property_name', 'slug': 'blue-orange'},
        {'op': 'get_filter_id', 'slug': 'blue-orange'},
        {'op': 'get_css_var', 'slug': 'blue-orange'},
        {'op': 'get_filter_url', 'filter_id': 'wp-duotone-blue-orange'},
        # get_filter_svg (hex, rgb, hsl, invalid)
        {'op': 'get_filter_svg', 'filter_id': 'wp-duotone-test',
         'colors': ['#000000', '#ffffff']},
        {'op': 'get_filter_svg', 'filter_id': 'wp-duotone-rgb-hsl',
         'colors': ['rgb(255, 0, 0)', 'hsl(120, 100%, 50%)']},
        # get_filter_css_property_value_from_preset
        {'op': 'get_filter_css_property_value_from_preset',
         'preset': {'slug': 'blue-orange', 'colors': ['#00f', '#f80']}},
        {'op': 'get_filter_css_property_value_from_preset',
         'preset': {'slug': 'unset', 'colors': 'unset'}},
        # get_svg_definitions / get_global_styles_presets
        {'op': 'get_svg_definitions', 'sources': {
            'wp-duotone-a': {'slug': 'a', 'colors': ['#000', '#fff']},
            'wp-duotone-b': {'slug': 'b', 'colors': ['rgb(0, 128, 255)', '#ff0']},
        }},
        {'op': 'get_global_styles_presets', 'sources': {
            'wp-duotone-a': {'slug': 'a', 'colors': ['#000', '#fff']},
            'wp-duotone-u': {'slug': 'u', 'colors': 'unset'},
        }},
        # get_all_global_styles_presets / get_all_global_style_block_names
        {'op': 'get_all_global_styles_presets'},
        {'op': 'get_all_global_style_block_names'},
        # register_duotone_support
        {'op': 'register_duotone_support', 'block_type': {
            'name': 'test/duotone',
            'supports': {'filter': {'duotone': True}},
        }},
        {'op': 'register_duotone_support', 'block_type': {
            'name': 'test/no-duotone',
            'supports': {'filter': {'duotone': False}},
        }},
        # migrate_experimental_duotone_support_flag
        {'op': 'migrate_experimental_duotone_support_flag',
         'settings': {'supports': {}},
         'metadata': {'supports': {'color': {'__experimentalDuotone': '> .wp-block-image img'}}}},
        {'op': 'migrate_experimental_duotone_support_flag',
         'settings': {'supports': {'filter': {'duotone': False}}},
         'metadata': {'supports': {'color': {'__experimentalDuotone': True}}}},
        # get_selector
        {'op': 'get_selector', 'block_type': {
            'name': 'core/image',
            'supports': {'filter': {'duotone': True}},
            'selectors': {'filter': {'duotone': '.wp-block-image img, .wp-block-image .components-placeholder'}},
        }},
        {'op': 'get_selector', 'block_type': {
            'name': 'test/exp',
            'supports': {'filter': {'duotone': True}, 'color': {'__experimentalDuotone': '> img'}},
        }},
        {'op': 'get_selector', 'block_type': {
            'name': 'test/fallback',
            'supports': {'filter': {'duotone': True}},
        }},
        {'op': 'get_selector', 'block_type': {
            'name': 'test/none',
            'supports': {},
        }},
        {'op': 'get_selector', 'block_type': 'not-a-block-type'},
        # restore_image_outer_container
        {'op': 'restore_image_outer_container',
         'has_theme_json': True,
         'content': '<div class="wp-block-image"><figure class="wp-duotone-dark-grayscale"><img src="a.jpg"/></figure></div>'},
        {'op': 'restore_image_outer_container',
         'has_theme_json': False,
         'content': '<div class="wp-block-image"><figure class="aligncenter wp-duotone-dark-grayscale"><img src="a.jpg"/></figure></div>'},
        {'op': 'restore_image_outer_container',
         'has_theme_json': False,
         'content': '<figure class="wp-block-image wp-duotone-dark-grayscale"><img src="a.jpg"/></figure>'},
        # add_editor_settings
        {'op': 'add_editor_settings', 'settings': {'styles': [{'css': 'body{}'}]}},
        # enqueue_block_css / enqueue_custom_filter / enqueue_global_styles_preset /
        # output_block_styles / output_global_styles / output_footer_assets
        {'op': 'enqueue_and_output', 'steps': [
            {'kind': 'block_css', 'filter_id': 'wp-duotone-unset-1',
             'selector': '.wp-block-image img, .wp-block-image .placeholder', 'value': 'unset'},
            {'kind': 'custom', 'filter_id': 'wp-duotone-custom-2',
             'selector': '.wp-block-image img', 'value': 'url(#wp-duotone-custom-2)',
             'filter_data': {'slug': 'custom-2', 'colors': ['#000000', 'rgb(255, 128, 0)']}},
            {'kind': 'preset', 'filter_id': 'wp-duotone-dark-grayscale',
             'selector': '.wp-block-image img', 'value': 'var(--wp--preset--duotone--dark-grayscale)'},
            {'kind': 'preset', 'filter_id': 'wp-duotone-nonexistent',
             'selector': '.wp-block-image img', 'value': 'var(--wp--preset--duotone--nonexistent)'},
        ]},
    ]
    inputs = local / 'duotone-methods-inputs.json'
    inputs.write_text(json.dumps(cases))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/duotone-methods.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'duotone-methods'],
                            input=''.join(json.dumps(c) + '\n' for c in cases),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'case': c, 'reference': want, 'wprs': got}
                   for c, want, got in zip(cases, expected, actual) if want != got]
    return {'id': 'theme:duotone-methods', 'kind': 'theme',
            'passed': len(actual) == len(cases) and not differences,
            'programs': len(cases), 'differences': differences}


def _block_template_api_case(native, root, local, binary):
    # Query TT5's template slugs from PHP so resolve_block_template / locate_block_template
    # test against the exact active theme's templates.
    tt5_templates = [
        {'id': 'twentytwentyfive//index', 'theme': 'twentytwentyfive', 'slug': 'index',
         'type': 'wp_template', 'source': 'theme', 'content': '<!-- wp:paragraph --><p>Index</p><!-- /wp:paragraph -->',
         'has_theme_file': True},
        {'id': 'twentytwentyfive//single', 'theme': 'twentytwentyfive', 'slug': 'single',
         'type': 'wp_template', 'source': 'theme', 'content': '<!-- wp:paragraph --><p>Single</p><!-- /wp:paragraph -->',
         'has_theme_file': True},
        {'id': 'twentytwentyfive//page', 'theme': 'twentytwentyfive', 'slug': 'page',
         'type': 'wp_template', 'source': 'theme', 'content': '<!-- wp:paragraph --><p>Page</p><!-- /wp:paragraph -->',
         'has_theme_file': True},
        {'id': 'twentytwentyfive//home', 'theme': 'twentytwentyfive', 'slug': 'home',
         'type': 'wp_template', 'source': 'theme', 'content': '<!-- wp:paragraph --><p>Home</p><!-- /wp:paragraph -->',
         'has_theme_file': True},
        {'id': 'twentytwentyfive//404', 'theme': 'twentytwentyfive', 'slug': '404',
         'type': 'wp_template', 'source': 'theme', 'content': '<!-- wp:paragraph --><p>404</p><!-- /wp:paragraph -->',
         'has_theme_file': True},
    ]
    cases = [
        # WP_Block_Template default property values
        {'op': 'default_template'},
        # WP_Block_Templates_Registry full lifecycle + error cases + register/unregister_block_template
        {'op': 'registry_scenario', 'theme': 'twentytwentyfive', 'steps': [
            {'action': 'is_registered', 'name': None},
            {'action': 'is_registered', 'name': 'my-plugin//custom-a'},
            {'action': 'get_all_registered'},
            {'action': 'get_by_slug', 'slug': 'custom-a'},
            {'action': 'get_by_query', 'query': {}},
            # Validation errors
            {'action': 'register', 'name': None, 'args': {}},
            {'action': 'register', 'name': 'MyPlugin//custom', 'args': {}},
            {'action': 'register', 'name': 'no-prefix', 'args': {}},
            {'action': 'register', 'name': 'bad//ns//slug', 'args': {}},
            {'action': 'register', 'name': 'bad!//slug', 'args': {}},
            # Valid registrations
            {'action': 'register', 'name': 'my-plugin//custom-a', 'args': {
                'title': 'Custom A', 'description': 'Desc A',
                'content': '<!-- wp:paragraph --><p>A</p><!-- /wp:paragraph -->',
                'post_types': ['post', 'page'],
            }},
            {'action': 'register', 'name': 'my-plugin//custom-a', 'args': {}},  # duplicate
            {'action': 'register', 'name': 'other-plugin//custom-b', 'args': {
                'post_types': ['page'],
            }},
            {'action': 'register', 'name': 'third_plugin//custom_c', 'args': {}},
            # Lookups
            {'action': 'is_registered', 'name': 'my-plugin//custom-a'},
            {'action': 'get_registered', 'name': 'my-plugin//custom-a'},
            {'action': 'get_registered', 'name': 'missing//tpl'},
            {'action': 'get_by_slug', 'slug': 'custom-b'},
            {'action': 'get_by_slug', 'slug': 'nope'},
            {'action': 'get_all_registered'},
            # Queries
            {'action': 'get_by_query', 'query': {'slug__in': ['custom-a', 'custom_c']}},
            {'action': 'get_by_query', 'query': {'slug__not_in': ['custom-b']}},
            {'action': 'get_by_query', 'query': {'post_type': 'page'}},
            {'action': 'get_by_query', 'query': {'post_type': 'post'}},
            {'action': 'get_by_query', 'query': {'slug__in': ['custom-a', 'custom-b'], 'post_type': 'page'}},
            # Unregister
            {'action': 'unregister', 'name': 'missing//tpl'},
            {'action': 'unregister', 'name': 'my-plugin//custom-a'},
            {'action': 'is_registered', 'name': 'my-plugin//custom-a'},
            {'action': 'get_all_registered'},
        ]},
        # _strip_template_file_suffix
        {'op': 'strip_suffix', 'file': 'single-post.php'},
        {'op': 'strip_suffix', 'file': 'archive.html'},
        {'op': 'strip_suffix', 'file': 'index'},
        {'op': 'strip_suffix', 'file': 'page.php.html'},
        {'op': 'strip_suffix', 'file': 'SINGLE.PHP'},
        # _block_template_viewport_meta_tag
        {'op': 'viewport_meta_tag'},
        # _block_template_render_title_tag
        {'op': 'render_title_tag', 'title': 'My Site &#8211; Just another WordPress site'},
        {'op': 'render_title_tag', 'title': 'Hello World &#8211; Blog'},
        # wp_render_empty_block_template_warning
        {'op': 'empty_warning', 'title': 'Single Posts', 'edit_link': 'http://example.com/wp-admin/site-editor.php?p=1'},
        {'op': 'empty_warning', 'title': 'A <B> & "C"', 'edit_link': ''},
        # _add_template_loader_filters
        {'op': 'add_loader_filters', 'has_find_template': False, 'supports_block_templates': True},
        {'op': 'add_loader_filters', 'has_find_template': True, 'supports_block_templates': False},
        {'op': 'add_loader_filters', 'has_find_template': True, 'supports_block_templates': True},
        # _resolve_template_for_new_post
        {'op': 'resolve_new_post', 'is_main_query': False, 'p': 1, 'post_status': 'auto-draft', 'can_edit_post': True},
        {'op': 'resolve_new_post', 'is_main_query': True, 'p': 1, 'post_status': 'auto-draft', 'can_edit_post': False},
        {'op': 'resolve_new_post', 'is_main_query': True, 'p': 1, 'post_status': 'publish', 'can_edit_post': True},
        {'op': 'resolve_new_post', 'is_main_query': True, 'p': 1, 'post_status': 'auto-draft', 'can_edit_post': True},
        {'op': 'resolve_new_post', 'is_main_query': True, 'page_id': 1, 'post_status': 'auto-draft', 'can_edit_post': True},
        # resolve_block_template
        {'op': 'resolve_block_template', 'template_type': '', 'template_hierarchy': ['index.php'], 'fallback_template': '', 'candidates': tt5_templates},
        {'op': 'resolve_block_template', 'template_type': 'single', 'template_hierarchy': ['single-post-hello.php', 'single-post.php', 'single.php', 'singular.php', 'index.php'], 'fallback_template': '', 'candidates': tt5_templates},
        {'op': 'resolve_block_template', 'template_type': 'page', 'template_hierarchy': ['page-nonexistent.php', 'page.php', 'index.php'], 'fallback_template': '', 'candidates': tt5_templates},
        {'op': 'resolve_block_template', 'template_type': 'home', 'template_hierarchy': [], 'fallback_template': '', 'candidates': tt5_templates},
        {'op': 'resolve_block_template', 'template_type': 'archive', 'template_hierarchy': ['nonexistent-only.php'], 'fallback_template': '', 'candidates': tt5_templates},
        # locate_block_template
        {'op': 'locate_block_template', 'template': '/fallback/index.php', 'type': 'index', 'templates': ['index.php'],
         'supports_block_templates': False, 'is_user_logged_in': False, 'candidates': tt5_templates},
        {'op': 'locate_block_template', 'template': '', 'type': '404', 'templates': ['nonexistent.php'],
         'supports_block_templates': True, 'is_user_logged_in': False, 'candidates': tt5_templates},
        {'op': 'locate_block_template', 'template': '/fallback/404.php', 'type': '404', 'templates': ['nonexistent.php'],
         'supports_block_templates': True, 'is_user_logged_in': False, 'candidates': tt5_templates},
        # _block_template_add_skip_link (and anonymous@352::insert_before)
        {'op': 'add_skip_link', 'html': '<div class="wp-site-blocks"><header>H</header><main><p>Body</p></main></div>'},
        {'op': 'add_skip_link', 'html': '<div class="wp-site-blocks"><main id="custom-main"><p>Body</p></main></div>'},
        {'op': 'add_skip_link', 'html': '<div class="wp-site-blocks"><main id=""><p>Body</p></main></div>'},
        {'op': 'add_skip_link', 'html': '<div class="wp-site-blocks"><div>No main here</div></div>'},
        {'op': 'add_skip_link', 'html': '<div class="other"><main><p>No site blocks</p></main></div>'},
        {'op': 'add_skip_link', 'html': '<!-- lead --><div class="wp-site-blocks"><main><p>Lead</p></main></div>'},
    ]
    inputs = local / 'block-template-api-inputs.json'
    inputs.write_text(json.dumps(cases))
    expected = json.loads(native.wp('eval-file', str(root / 'harness/php/block-template-api.php'), str(inputs)))
    result = subprocess.run([str(binary), 'vectors', 'block-template-api'],
                            input=''.join(json.dumps(c) + '\n' for c in cases),
                            text=True, capture_output=True, timeout=60, check=True)
    actual = [json.loads(line) for line in result.stdout.splitlines()]
    differences = [{'case': c, 'reference': want, 'wprs': got}
                   for c, want, got in zip(cases, expected, actual) if want != got]
    return {'id': 'theme:block-template-api', 'kind': 'theme',
            'passed': len(actual) == len(cases) and not differences,
            'programs': len(cases), 'differences': differences}


def canvas_cases(native, root, local, binary, config, selected):
    """get_the_block_template_html for front-end requests, one process per path."""
    suite = 'theme:canvas-body'
    if selected is not None and selected != suite:
        return []
    corpus = json.loads((local / 'corpus.json').read_text())
    names = ['home', 'post-published', 'post-second', 'post-third', 'post-password', 'post-page',
             'category', 'tag', 'author', 'date', 'search', 'page-two', '404']
    by_id = {row['id'].removeprefix('http:'): row['path'] for row in corpus['cases']}
    paths = [by_id[name] for name in names if name in by_id]
    inputs = local / 'theme-canvas-inputs.json'
    differences = []
    passed = 0
    for path in paths:
        inputs.write_text(json.dumps([path]))
        want = json.loads(native.wp('eval-file', str(root / 'harness/php/theme-canvas-check.php'), str(inputs)))[0]
        result = subprocess.run([str(binary), 'query-check', '--canvas', '--config', str(config), str(inputs)],
                                text=True, capture_output=True, timeout=60)
        if result.returncode:
            raise RuntimeError('Canvas probe failed: ' + result.stderr)
        got = json.loads(result.stdout)[0]
        if want == got:
            passed += 1
        else:
            differences.append({'path': path, 'reference': want, 'wprs': got})
    return [{'id': suite, 'kind': 'theme', 'passed': not differences, 'programs': len(paths),
             'matched': passed, 'differences': differences}]
