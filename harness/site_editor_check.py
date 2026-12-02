"""Site editor flow: the screens and REST requests the site editor
(wp-admin/site-editor.php) and the post editor make in database states the
default fixture does not have (a fresh install without a user global
styles post or wp_theme term, no stored template parts, a customised
header part), compared PHP-vs-Rust response by response and by database
state.

Each case optionally applies a named state to the reference
(harness/php/site-editor-check.php), transfers it to the target, runs the
request on both sides and restores the checkpoint.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

import fixed_clock
import instance
from compare import differences, normalized
from editor_check import align_edit_locks, align_post_lock, fetch_as

PREFIX = 'site-editor:'


def requests(data):
    """(case name, role, method, path, JSON body or None, state or None)."""
    out = []
    roles = ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']
    # The block and site editors' pattern inserter (docs/DEVIATIONS.md: no
    # Pattern Directory patterns on either side).
    for role in roles:
        out.append((f'{role}:block-patterns', role, 'GET',
                    '/?rest_route=/wp/v2/block-patterns/patterns&_locale=user', None, None))
    out.append(('administrator:block-patterns-fields', 'administrator', 'GET',
                '/?rest_route=/wp/v2/block-patterns/patterns&_fields=name,title,categories', None, None))
    out.append(('administrator:block-patterns-embed', 'administrator', 'GET',
                '/?rest_route=/wp/v2/block-patterns/patterns&context=embed', None, None))
    out.append(('administrator:block-patterns-edit', 'administrator', 'GET',
                '/?rest_route=/wp/v2/block-patterns/patterns&context=edit', None, None))
    for state in ['no-global-styles', 'fresh-theme']:
        for role in ['administrator', 'author', 'contributor']:
            out.append((f'{role}:{state}:post-new', role, 'GET', '/wp-admin/post-new.php', None, state))
        out.append((f'administrator:{state}:themes-active', 'administrator', 'GET',
                    '/?rest_route=/wp/v2/themes&context=edit&status=active', None, state))
        out.append((f'administrator:{state}:themes-all', 'administrator', 'GET',
                    '/?rest_route=/wp/v2/themes', None, state))
    for state in ['no-template-parts', 'custom-header']:
        out.append((f'administrator:{state}:post-new', 'administrator', 'GET', '/wp-admin/post-new.php', None, state))
        out.append((f'author:{state}:post-new', 'author', 'GET', '/wp-admin/post-new.php', None, state))
    out.extend(application_password_requests(roles))
    out.extend(site_editor_requests())
    return out


APP_PASSWORDS = '/?rest_route=/wp/v2/users/{user}/application-passwords'
APP_PASSWORD_UUID = '3c1e2d6a-1b0f-4f7e-9a53-7d0f1c2b4e88'


def application_password_requests(roles):
    """WP_REST_Application_Passwords_Controller. The harness serves plain HTTP
    in a production environment, so wp_is_application_passwords_available()
    is false and get_user() answers every permission check with a 501 for
    every role; only argument validation (which runs first) differs."""
    out = []
    reads = [
        ('list-me', 'me', ''),
        ('list-id', '1', ''),
        ('list-missing-user', '999999', ''),
        ('list-edit', 'me', '&context=edit'),
        ('list-embed', 'me', '&context=embed'),
        ('list-bad-context', 'me', '&context=bogus'),
        ('item', 'me', '/' + APP_PASSWORD_UUID),
        ('item-id', '1', '/' + APP_PASSWORD_UUID),
        ('item-edit', 'me', '/' + APP_PASSWORD_UUID + '&context=edit'),
        ('introspect', 'me', '/introspect'),
        ('introspect-id', '1', '/introspect'),
    ]
    for role in roles:
        for name, user, suffix in reads:
            out.append((f'{role}:app-passwords:{name}', role, 'GET',
                        APP_PASSWORDS.format(user=user) + suffix, None, None))
        out.append((f'{role}:app-passwords:create', role, 'POST',
                    APP_PASSWORDS.format(user='me'), {'name': 'Test app'}, None))
    writes = [
        ('create-id', 'POST', '1', '', {'name': 'Test app'}),
        ('create-app-id', 'POST', 'me', '', {'name': 'Test app', 'app_id': APP_PASSWORD_UUID}),
        ('create-empty-app-id', 'POST', 'me', '', {'name': 'Test app', 'app_id': ''}),
        ('create-missing-name', 'POST', 'me', '', {}),
        ('create-empty-name', 'POST', 'me', '', {'name': ''}),
        ('create-blank-name', 'POST', 'me', '', {'name': ' \t '}),
        ('create-int-name', 'POST', 'me', '', {'name': 5}),
        ('create-array-name', 'POST', 'me', '', {'name': ['a']}),
        ('update', 'PUT', 'me', '/' + APP_PASSWORD_UUID, {'name': 'Renamed'}),
        ('update-post', 'POST', 'me', '/' + APP_PASSWORD_UUID, {'name': 'Renamed'}),
        ('update-patch-blank', 'PATCH', 'me', '/' + APP_PASSWORD_UUID, {'name': '  '}),
        ('update-empty-body', 'PUT', 'me', '/' + APP_PASSWORD_UUID, {}),
        ('delete-item', 'DELETE', 'me', '/' + APP_PASSWORD_UUID, None),
        ('delete-all', 'DELETE', 'me', '', None),
        ('delete-all-id', 'DELETE', '1', '', None),
    ]
    for role in ['administrator', 'anonymous']:
        for name, method, user, suffix, body in writes:
            out.append((f'{role}:app-passwords:{name}', role, method,
                        APP_PASSWORDS.format(user=user) + suffix, body, None))
    return out


# The requests a browser session in the reference site editor made
# (recorded with headless Chrome): the screen for each sidebar section and
# canvas, the REST reads each one sends after load, and the saves. `{gs}`
# is the active theme's user global styles post.
SCREENS = [
    ('root', ''),
    ('styles', '?p=%2Fstyles'),
    ('navigation', '?p=%2Fnavigation'),
    ('pages', '?p=%2Fpage'),
    ('templates', '?p=%2Ftemplate'),
    ('patterns', '?p=%2Fpattern'),
    ('template-parts', '?p=%2Fpattern&postType=wp_template_part'),
    ('template-home', '?p=%2Fwp_template%2Ftwentytwentyfive%2F%2Fhome&canvas=edit'),
    ('part-header', '?p=%2Fwp_template_part%2Ftwentytwentyfive%2F%2Fheader&canvas=edit'),
    ('page-2', '?p=%2Fpage%2F2&canvas=edit'),
    ('legacy-styles', '?path=%2Fwp_global_styles'),
    ('legacy-navigation', '?postType=wp_navigation'),
    ('legacy-template', '?postType=wp_template&postId=twentytwentyfive%2F%2Fhome'),
]
READS = [
    ('templates', '/wp/v2/templates&context=edit&per_page=-1'),
    ('template-parts', '/wp/v2/template-parts&context=edit&per_page=-1'),
    ('template-parts-100', '/wp/v2/template-parts&context=edit&per_page=100'),
    ('template-parts-author-text', '/wp/v2/template-parts&context=edit&per_page=100&_fields=id%2Cauthor_text'),
    ('template-parts-header-area', '/wp/v2/template-parts&area=header'),
    ('template-home', '/wp/v2/templates/twentytwentyfive//home&context=edit'),
    ('template-home-theme', '/wp/v2/templates/twentytwentyfive//home&context=edit&source=theme'),
    ('template-custom', '/wp/v2/templates/twentytwentyfive//wprs-cap-template&context=edit'),
    ('template-missing', '/wp/v2/templates/twentytwentyfive//nothing&context=edit'),
    ('template-view', '/wp/v2/templates/twentytwentyfive//page'),
    ('part-header', '/wp/v2/template-parts/twentytwentyfive//header&context=edit'),
    ('part-footer', '/wp/v2/template-parts/twentytwentyfive//footer&context=edit'),
    ('part-draft', '/wp/v2/template-parts/twentytwentyfive//wprs-cap-template-part&context=edit'),
    ('lookup-home', '/wp/v2/templates/lookup&slug=home'),
    ('lookup-front-page', '/wp/v2/templates/lookup&slug=front-page'),
    ('lookup-page-sample', '/wp/v2/templates/lookup&slug=page-sample-page'),
    ('types-wp-template', '/wp/v2/types/wp_template&context=edit'),
    ('types-wp-template-part', '/wp/v2/types/wp_template_part&context=edit'),
    ('types-wp-block', '/wp/v2/types/wp_block&context=edit'),
    ('types-page', '/wp/v2/types/page&context=edit'),
    ('global-styles', '/wp/v2/global-styles/{gs}&context=edit'),
    ('global-styles-revisions', '/wp/v2/global-styles/{gs}/revisions&per_page=100&page=1'),
    ('global-styles-theme', '/wp/v2/global-styles/themes/twentytwentyfive&context=view'),
    ('global-styles-variations', '/wp/v2/global-styles/themes/twentytwentyfive/variations&context=view'),
    ('navigation', '/wp/v2/navigation&context=edit'),
    ('navigation-preload', '/wp/v2/navigation&context=edit&per_page=100&order=desc&orderby=date&status%5B0%5D=publish&status%5B1%5D=draft'),
    ('navigation-4', '/wp/v2/navigation/4&context=edit'),
    ('navigation-fallback', '/wp-block-editor/v1/navigation-fallback&_embed=true'),
    ('view-config-page', '/wp/v2/view-config&kind=postType&name=page'),
    ('view-config-template', '/wp/v2/view-config&kind=postType&name=wp_template&_fields=default_layouts%2Cdefault_view%2Cview_list'),
    ('view-config-part', '/wp/v2/view-config&kind=postType&name=wp_template_part&_fields=view_list'),
    ('view-config-block', '/wp/v2/view-config&kind=postType&name=wp_block&_fields=default_layouts%2Cdefault_view'),
    ('view-config-post', '/wp/v2/view-config&kind=postType&name=post'),
    ('view-config-category', '/wp/v2/view-config&kind=taxonomy&name=category'),
    ('view-config-root', '/wp/v2/view-config&kind=root&name=site'),
    ('view-config-unknown-type', '/wp/v2/view-config&kind=postType&name=nothing'),
    ('view-config-missing', '/wp/v2/view-config&kind=postType'),
    ('post-taxonomies', '/wp/v2/taxonomies&context=edit&type=post&per_page=100'),
    ('page-taxonomies', '/wp/v2/taxonomies&type=page'),
    ('theme-editors', '/wp/v2/users&context=view&per_page=100&_fields=id%2Cname%2Cavatar_urls&capabilities%5B0%5D=edit_theme_options'),
    ('pages-notes', '/wp/v2/comments&context=edit&post%5B0%5D=28&post%5B1%5D=2&type=note&status=all&per_page=100&_fields=id%2Cpost'),
    ('blocks', '/wp/v2/blocks&context=edit&per_page=100'),
    ('pattern-categories', '/wp/v2/wp_pattern_category&context=view&per_page=100&_fields=id%2Cname%2Cdescription%2Cslug'),
    ('pages-menu-order', '/wp/v2/pages&context=edit&per_page=100&_fields=id%2Clink%2Cmenu_order%2Cparent%2Ctitle%2Ctype&orderby=menu_order&order=asc'),
    ('page-notes', '/wp/v2/comments&context=edit&post=2&type=note&status=all&per_page=100'),
    ('latest-posts', '/wp/v2/posts&context=edit&offset=0&order=desc&orderby=date&per_page=3&ignore_sticky=false'),
    ('page-2-autosaves', '/wp/v2/pages/2/autosaves&context=edit'),
    ('settings', '/wp/v2/settings'),
]
# The site editor's navigation sidebar lists classic menus (recorded on
# every site editor load). `{menu}` is the fixture's classic menu term ID.
MENU_READS = [
    ('menus', '/wp/v2/menus&context=view&per_page=100&_locale=user'),
    ('menus-edit', '/wp/v2/menus&context=edit'),
    ('menus-embed', '/wp/v2/menus&context=embed'),
    ('menus-fields', '/wp/v2/menus&_fields=id%2Clocations%2Cauto_add'),
    ('menus-slug', '/wp/v2/menus&slug=wprs-cap-menu&orderby=slug&order=desc'),
    ('menu', '/wp/v2/menus/{menu}'),
    ('menu-edit', '/wp/v2/menus/{menu}&context=edit'),
    ('menu-embed', '/wp/v2/menus/{menu}&context=embed'),
    ('menu-missing', '/wp/v2/menus/999999'),
]
# The Typography styles' font library (Manage fonts): `{font}`/`{font2}`
# are the fonts state's font families, `{face}` the first face of `{font}`.
FONT_READS = [
    ('font-library', '/wp/v2/font-families&context=edit&_embed=true&_locale=user'),
    ('font-families', '/wp/v2/font-families'),
    ('font-families-embed', '/wp/v2/font-families&context=embed'),
    ('font-families-slug', '/wp/v2/font-families&slug=wprs-sans&per_page=1&_embed=true'),
    ('font-families-page-2', '/wp/v2/font-families&per_page=1&page=2&order=asc'),
    ('font-families-page-9', '/wp/v2/font-families&page=9'),
    ('font-families-orderby-include', '/wp/v2/font-families&orderby=include'),
    ('font-families-include', '/wp/v2/font-families&include%5B0%5D={font2}&include%5B1%5D={font}&orderby=include'),
    ('font-families-fields', '/wp/v2/font-families&_fields=id%2Cfont_faces'),
    ('font-family', '/wp/v2/font-families/{font}&context=edit'),
    ('font-family-missing', '/wp/v2/font-families/999999'),
    ('font-family-not-font', '/wp/v2/font-families/1'),
    ('font-faces', '/wp/v2/font-families/{font}/font-faces&context=edit'),
    ('font-faces-bad-parent', '/wp/v2/font-families/999999/font-faces'),
    ('font-face', '/wp/v2/font-families/{font}/font-faces/{face}'),
    ('font-face-mismatch', '/wp/v2/font-families/{font2}/font-faces/{face}'),
    ('font-collections', '/wp/v2/font-collections&_fields=slug%2Cname%2Cdescription&_locale=user'),
    ('font-collections-edit', '/wp/v2/font-collections&context=edit&page=2'),
    ('font-collection', '/wp/v2/font-collections/google-fonts&_locale=user'),
    ('font-face-fields', '/wp/v2/font-families/{font}/font-faces/{face}&_fields=parent%2Cfont_face_settings'),
]
OPTIONS = [
    ('templates', '/wp/v2/templates'),
    ('template-item', '/wp/v2/templates/twentytwentyfive//home'),
    ('template-autosaves', '/wp/v2/templates/twentytwentyfive//home/autosaves'),
    ('template-parts', '/wp/v2/template-parts'),
    ('template-part-item', '/wp/v2/template-parts/twentytwentyfive//header'),
    ('template-part-autosaves', '/wp/v2/template-parts/twentytwentyfive//header/autosaves'),
    ('block-directory-search', '/wp/v2/block-directory/search'),
    ('navigation', '/wp/v2/navigation'),
    ('navigation-4', '/wp/v2/navigation/4'),
    ('global-styles', '/wp/v2/global-styles/{gs}'),
    ('settings', '/wp/v2/settings'),
    ('blocks', '/wp/v2/blocks'),
    ('menus', '/wp/v2/menus'),
    ('menu', '/wp/v2/menus/{menu}'),
    ('font-families', '/wp/v2/font-families'),
    ('font-family', '/wp/v2/font-families/{font}'),
    ('font-faces', '/wp/v2/font-families/{font}/font-faces'),
]
HEADER = ('<!-- wp:group {"layout":{"type":"constrained"}} -->\n<div class="wp-block-group">'
          '<!-- wp:site-title /-->\n\n<!-- wp:paragraph -->\n<p>Edited header</p>\n<!-- /wp:paragraph --></div>\n'
          '<!-- /wp:group -->')
NAV_ITEMS = ('<!-- wp:navigation-link {"label":"Home","url":"http://127.0.0.1:8081/","kind":"custom","isTopLevelLink":true} /-->\n\n'
             '<!-- wp:navigation-link {"label":"Sample Page","type":"page","id":2,"url":"http://127.0.0.1:8081/?page_id=2","kind":"post-type","isTopLevelLink":true} /-->\n\n'
             '<!-- wp:navigation-submenu {"label":"More","url":"http://127.0.0.1:8081/?cat=1","kind":"custom"} -->'
             '<!-- wp:navigation-link {"label":"Elsewhere","url":"https://example.org/","kind":"custom","opensInNewTab":true} /-->'
             '<!-- /wp:navigation-submenu -->')
HEADER_WITH_NAV = ('<!-- wp:group {"align":"full","layout":{"type":"default"}} -->\n<div class="wp-block-group alignfull">'
                   '<!-- wp:site-title {"level":0} /-->\n'
                   '<!-- wp:navigation {"ref":4,"overlayBackgroundColor":"base","overlayTextColor":"contrast","layout":{"type":"flex","justifyContent":"right","flexWrap":"wrap"}} /-->'
                   '</div>\n<!-- /wp:group -->')
NAV_NEVER_CONTENT = ('<!-- wp:navigation {"ref":4,"overlayMenu":"never"} /-->\n'
                     '<!-- wp:navigation {"ref":4,"overlayMenu":"never","ariaLabel":"Custom"} /-->\n'
                     '<!-- wp:navigation {"ref":999,"overlayMenu":"never"} /-->\n'
                     '<!-- wp:navigation {"overlayMenu":"never","layout":{"type":"flex","orientation":"vertical"}} /-->\n'
                     '<!-- wp:navigation {"ref":4} /-->')
NAV_LEGACY_CHILDREN_CONTENT = (
    # Legacy navigationMenuId ref (renders post 4, does not set aria-label),
    # deprecated rgbTextColor/rgbBackgroundColor -> custom colors, customFontSize,
    # styles, __unstableLocation (core no-op), and typographic preset migration
    # with textDecoration class.
    '<!-- wp:navigation {"navigationMenuId":4,"overlayMenu":"never",'
    '"rgbTextColor":"#123456","rgbBackgroundColor":"#eeeeee","customFontSize":18,'
    '"styles":"letter-spacing: 2px;","__unstableLocation":"primary",'
    '"style":{"typography":{"fontStyle":"var:preset|font-style|italic",'
    '"fontWeight":"var:preset|font-weight|700",'
    '"textDecoration":"var:preset|text-decoration|strikethrough",'
    '"textTransform":"var:preset|text-transform|uppercase"}}} /-->\n'
    # Named textColor/fontSize win over rgbTextColor/customFontSize.
    '<!-- wp:navigation {"overlayMenu":"never","textColor":"contrast","rgbTextColor":"#990000",'
    '"fontSize":"small","customFontSize":24} -->'
    '<!-- wp:navigation-link {"label":"First","url":"http://127.0.0.1:8081/"} /-->'
    '<!-- wp:site-title {"level":0} /-->'
    '<!-- wp:site-logo /-->'
    '<!-- wp:social-links --><ul class="wp-block-social-links">'
    '<!-- wp:social-link {"url":"https://example.org/","service":"wordpress"} /-->'
    '</ul><!-- /wp:social-links -->'
    '<!-- wp:search {"label":"Find","buttonText":"Go"} /-->'
    '<!-- wp:navigation-link {"label":"After","url":"http://127.0.0.1:8081/?p=1"} /-->'
    '<!-- /wp:navigation -->\n'
    # Responsive navigation with mixed listable (site-title, social-links) and
    # non-listable (spacer) children.
    '<!-- wp:navigation {"rgbTextColor":"#224466","customFontSize":16} -->'
    '<!-- wp:site-title {"level":0} /-->'
    '<!-- wp:spacer {"width":"20px"} --><div style="height:100px;width:20px" aria-hidden="true" class="wp-block-spacer"></div><!-- /wp:spacer -->'
    '<!-- wp:navigation-link {"label":"End","url":"http://127.0.0.1:8081/"} /-->'
    '<!-- /wp:navigation -->\n'
    # _isWithinOverlayTemplatePart renders a div wrapper without incrementing unique names.
    '<!-- wp:navigation {"ref":4,"overlayMenu":"never","_isWithinOverlayTemplatePart":true} /-->'
)
NAV_OVERLAY_CUSTOM_PART = (
    '<!-- wp:group {"layout":{"type":"constrained"}} -->'
    '<div class="wp-block-group">'
    '<!-- wp:navigation-overlay-close {"displayMode":"both","text":"Dismiss"} /-->'
    '<!-- wp:navigation {"ref":4,"overlayMenu":"always"} /-->'
    '<!-- wp:image --><figure class="wp-block-image">'
    '<img src="https://example.org/banner.jpg" alt="Banner"/>'
    '</figure><!-- /wp:image -->'
    '<!-- wp:paragraph --><p>Custom overlay body</p><!-- /wp:paragraph -->'
    '</div><!-- /wp:group -->'
)
NAV_OVERLAY_NO_CLOSE_PART = (
    '<!-- wp:paragraph --><p>Overlay without close block</p><!-- /wp:paragraph -->'
)
NAV_CUSTOM_OVERLAY_CONTENT = (
    '<!-- wp:navigation {"ref":4,"overlayMenu":"always",'
    '"overlay":"twentytwentyfive//nav-overlay-custom",'
    '"overlayBackgroundColor":"contrast","overlayTextColor":"base",'
    '"customOverlayBackgroundColor":"#112233"} /-->\n'
    '<!-- wp:navigation {"ref":4,"overlay":"nav-overlay-no-close"} /-->\n'
    '<!-- wp:navigation {"ref":4,"overlay":"twentytwentyfive//sidebar"} /-->\n'
    '<!-- wp:navigation {"ref":4,"overlay":"other-theme//nav-overlay-custom",'
    '"overlayBackgroundColor":"contrast"} /-->\n'
    '<!-- wp:navigation {"ref":4,"overlay":"twentytwentyfive//does-not-exist"} /-->'
)
FOOTNOTE_CONTENT = ('<!-- wp:paragraph -->\n<p>Footnoted text<sup data-fn="f1a2b3c4-0000-4000-8000-000000000001" class="fn">'
                    '<a href="#f1a2b3c4-0000-4000-8000-000000000001" id="f1a2b3c4-0000-4000-8000-000000000001-link">1</a></sup></p>\n'
                    '<!-- /wp:paragraph -->\n\n<!-- wp:footnotes /-->')
FOOTNOTES = '[{"content":"A note","id":"f1a2b3c4-0000-4000-8000-000000000001"}]'
# Saves, each with the reads that show their effect (`steps`).
VIEWPORT_CONTENT = (
    '<!-- wp:group {"style":{"@mobile":{"layout":{"type":"flex","orientation":"vertical"},"spacing":{"blockGap":"3px"}},'
    '"@tablet":{"color":{"background":"#00ff00"}}},"layout":{"type":"flex"}} --><div class="wp-block-group">'
    '<!-- wp:paragraph {"style":{"@mobile":{"color":{"text":"#ff0000"}},"@tablet":{"layout":{"selfStretch":"fixed","flexSize":"10px"}}}} -->'
    '<p>Responsive</p><!-- /wp:paragraph --></div><!-- /wp:group -->'
    '<!-- wp:navigation {"style":{"@mobile":{"layout":{"orientation":"vertical"}},"@tablet":{"layout":{"justifyContent":"right"}}}} -->'
    '<!-- wp:navigation-link {"label":"A","url":"#a"} /--><!-- /wp:navigation -->'
    '<!-- wp:gallery {"linkTo":"none","style":{"@mobile":{"spacing":{"blockGap":"2px"}},"@tablet":{"spacing":{"blockGap":"5px"}}}} -->'
    '<figure class="wp-block-gallery has-nested-images columns-default is-cropped"><!-- wp:image {"linkDestination":"none"} -->'
    '<figure class="wp-block-image"><img src="http://127.0.0.1:8081/a.png" alt=""/></figure><!-- /wp:image --></figure><!-- /wp:gallery -->'
)

RESPONSIVE_CONTENT = (
    '<!-- wp:paragraph --><p>Text <a href="#a">link</a></p><!-- /wp:paragraph -->'
    '<!-- wp:heading --><h2 class="wp-block-heading">Head <a href="#h">link</a></h2><!-- /wp:heading -->'
    '<!-- wp:group {"layout":{"type":"flex"}} --><div class="wp-block-group">'
    '<!-- wp:paragraph --><p>Inner</p><!-- /wp:paragraph --></div><!-- /wp:group -->'
)
RESPONSIVE_STYLES = {
    'elements': {'link': {'color': {'text': '#111111'}, '@mobile': {'color': {'text': '#222222'}}}},
    'blocks': {
        'core/paragraph': {
            'color': {'text': '#333333'},
            '@mobile': {'color': {'text': '#ff0000'}, 'typography': {'fontSize': '12px'}, 'css': 'opacity:.9',
                        'elements': {'link': {'color': {'text': '#0000ff'}, ':hover': {'color': {'text': '#00ff00'}}}}},
            '@tablet': {'spacing': {'padding': {'top': '4px'}}, 'bogus': 1},
            '@desktop': {'color': {'text': '#000000'}},
        },
        'core/group': {'@mobile': {'spacing': {'blockGap': '3px'}, 'color': {'background': '#eeeeee'}}},
        'core/heading': {
            'elements': {'link': {'color': {'text': '#123456'}}},
            '@tablet': {'elements': {'link': {'color': {'text': '#654321'}}}},
        },
    },
}

PSEUDO_CONTENT = (
    '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button -->'
    '<div class="wp-block-button"><a class="wp-block-button__link wp-element-button">Go</a></div>'
    '<!-- /wp:button --></div><!-- /wp:buttons -->'
    '<!-- wp:navigation {"overlayMenu":"never"} --><!-- wp:navigation-link {"label":"Home","url":"/"} /-->'
    '<!-- /wp:navigation -->'
)
PSEUDO_STYLES = {
    'blocks': {
        'core/button': {
            'color': {'background': '#111111'},
            ':hover': {'color': {'background': '#222222', 'text': '#ffffff'},
                       'typography': {'writingMode': 'vertical-rl'}, 'css': 'outline:1px solid red'},
            ':focus-visible': {'border': {'color': '#333333', 'width': '2px', 'style': 'solid'}},
            ':visited': {'color': {'text': '#444444'}},
            '@mobile': {'color': {'background': '#555555'}, ':active': {'color': {'background': '#666666'}}},
            '@tablet': {':hover': {'typography': {'fontSize': '20px'}}},
        },
        'core/navigation-link': {
            ':focus': {'color': {'text': '#777777'}},
            '-current': {'color': {'text': '#888888'}, ':hover': {'color': {'text': '#999999'}}},
        },
    },
}

VARIATION_STATE_CONTENT = (
    '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button {"className":"is-style-outline"} -->'
    '<div class="wp-block-button is-style-outline"><a class="wp-block-button__link wp-element-button">Go</a></div>'
    '<!-- /wp:button --></div><!-- /wp:buttons -->'
    '<!-- wp:quote {"className":"is-style-plain"} --><blockquote class="wp-block-quote is-style-plain">'
    '<!-- wp:paragraph --><p>Said <a href="/">here</a></p><!-- /wp:paragraph --></blockquote><!-- /wp:quote -->'
)
VARIATION_STATE_STYLES = {
    'blocks': {
        'core/button': {
            'variations': {
                'outline': {
                    'color': {'text': '#101010'},
                    ':hover': {'color': {'background': '#202020', 'text': '#fefefe'},
                               'border': {'color': '#212121', 'width': '1px', 'style': 'solid'}},
                    ':focus': {'color': {'text': '#303030'}},
                    '@mobile': {'color': {'background': '#404040'}, 'css': 'outline:2px dashed blue',
                                ':hover': {'color': {'text': '#505050'}}},
                    '@tablet': {'border': {'radius': '9px'}, ':active': {'color': {'background': '#606060'}}},
                },
            },
        },
        'core/quote': {
            'variations': {
                'plain': {
                    'color': {'background': '#707070'},
                    '@tablet': {'typography': {'fontSize': '13px'},
                                'elements': {'link': {'color': {'text': '#808080'},
                                                      ':hover': {'color': {'text': '#909090'}}}}},
                },
            },
        },
    },
}

BUTTON_WIDTH_SETTINGS = {
    'typography': {'textIndent': 'all'},
    'dimensions': {'dimensionSizes': [{'slug': 'half', 'name': 'Half', 'size': '50%'},
                                      {'slug': 'wide', 'name': 'Wide', 'size': '20rem'}]},
}
BUTTON_WIDTH_STYLES = {
    'blocks': {
        'core/button': {
            'dimensions': {'width': '25%'},
            ':hover': {'dimensions': {'width': '33.5%'}},
            '@mobile': {'dimensions': {'width': 'var:preset|dimension|half'}},
            'variations': {
                'outline': {
                    'dimensions': {'width': 'var:preset|dimension|half'},
                    ':hover': {'dimensions': {'width': 'var:preset|dimension|wide'}},
                    '@tablet': {'dimensions': {'width': '12.5%'}},
                },
            },
        },
        'core/paragraph': {'typography': {'textIndent': '2em', 'fontSize': '15px'}},
    },
}
# Styles > block duotone filters that are not presets: 'unset' renders no
# rule, other values go to the block's duotone selector (not the general
# selector), and blocks outside the preset map render untouched.
DUOTONE_STYLES = {
    'blocks': {
        'core/image': {'filter': {'duotone': 'unset'}, 'color': {'background': '#eeeeee'}},
        'core/cover': {'filter': {'duotone': 'grayscale(1)'}},
        'core/post-featured-image': {'filter': {'duotone': 'url(#wp-duotone-custom)'}, 'border': {'radius': '4px'}},
    },
}
DUOTONE_CONTENT = (
    '<!-- wp:image --><figure class="wp-block-image"><img src="https://example.com/a.jpg" alt=""/></figure>'
    '<!-- /wp:image -->'
)

VARIATION_LEGACY_STYLES = {
    'blocks': {
        'core/group': {
            'variations': {
                'section-1': {
                    'blocks': {
                        'core/post-comments': {
                            'color': {'text': '#131313', 'background': '#f4f4f4'},
                            'typography': {'fontSize': '17px', 'letterSpacing': '1px'},
                            'elements': {'link': {'color': {'text': '#242424'}}},
                        },
                        'core/paragraph': {'color': {'text': '#353535'}},
                    },
                },
            },
        },
    },
}
VARIATION_LEGACY_CONTENT = (
    '<!-- wp:group {"className":"is-style-section-1","layout":{"type":"constrained"}} -->'
    '<div class="wp-block-group is-style-section-1"><!-- wp:paragraph --><p>Inside</p><!-- /wp:paragraph -->'
    '</div><!-- /wp:group -->'
)

BUTTON_WIDTH_CONTENT = (
    '<!-- wp:buttons --><div class="wp-block-buttons"><!-- wp:button -->'
    '<div class="wp-block-button"><a class="wp-block-button__link wp-element-button">One</a></div><!-- /wp:button -->'
    '<!-- wp:button {"className":"is-style-outline"} -->'
    '<div class="wp-block-button is-style-outline"><a class="wp-block-button__link wp-element-button">Two</a></div>'
    '<!-- /wp:button --></div><!-- /wp:buttons -->'
    '<!-- wp:paragraph --><p>First</p><!-- /wp:paragraph --><!-- wp:paragraph --><p>Second</p><!-- /wp:paragraph -->'
)

VISIBILITY_CONTENT = (
    '<!-- wp:paragraph {"metadata":{"blockVisibility":{"viewport":{"tablet":false,"mobile":false,"desktop":true}}}} -->'
    '<p class="lead">Hidden on small screens</p><!-- /wp:paragraph -->'
    '<!-- wp:paragraph {"metadata":{"blockVisibility":{"viewport":{"desktop":false,"wide":false}}}} -->'
    '<p>Hidden on desktop</p><!-- /wp:paragraph -->'
    '<!-- wp:paragraph {"metadata":{"blockVisibility":{"viewport":{"mobile":true,"tablet":0}}}} -->'
    '<p>Visible everywhere</p><!-- /wp:paragraph -->'
    '<!-- wp:image {"metadata":{"blockVisibility":{"viewport":{"mobile":false}}}} -->'
    '<figure class="wp-block-image"><img src="http://127.0.0.1:8081/a.png" alt=""/></figure><!-- /wp:image -->'
    '<!-- wp:group {"metadata":{"blockVisibility":{"viewport":{"mobile":false}}},"layout":{"type":"constrained"}} -->'
    '<div class="wp-block-group"><!-- wp:image --><figure class="wp-block-image"><img src="http://127.0.0.1:8081/b.png" alt=""/></figure>'
    '<!-- /wp:image --></div><!-- /wp:group -->'
)

# Styles > block duotone presets: blocks without a duotone attribute take the
# global preset (its SVG filter, :root custom property and block CSS); block
# attributes naming a preset, an unregistered preset, 'unset' or custom
# colors take their own filters.
DUOTONE_PRESET_STYLES = {
    'blocks': {
        'core/image': {'filter': {'duotone': 'var:preset|duotone|dark-grayscale'}},
        'core/cover': {'filter': {'duotone': 'var(--wp--preset--duotone--blue-orange)'}},
    },
}
_DUOTONE_IMAGE = ('<!-- wp:image{attrs} --><figure class="wp-block-image"><img src="https://example.com/a.jpg" alt=""/>'
                  '</figure><!-- /wp:image -->')
DUOTONE_PRESET_CONTENT = ''.join([
    _DUOTONE_IMAGE.replace('{attrs}', ''),
    '<!-- wp:cover {"url":"https://example.com/c.jpg","dimRatio":50} --><div class="wp-block-cover">'
    '<span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span>'
    '<img class="wp-block-cover__image-background" alt="" src="https://example.com/c.jpg" data-object-fit="cover"/>'
    '<div class="wp-block-cover__inner-container"><!-- wp:paragraph --><p>Cover</p><!-- /wp:paragraph -->'
    '</div></div><!-- /wp:cover -->',
    _DUOTONE_IMAGE.replace('{attrs}', ' {"style":{"color":{"duotone":"var:preset|duotone|purple-yellow"}}}'),
    _DUOTONE_IMAGE.replace('{attrs}', ' {"style":{"color":{"duotone":"var:preset|duotone|midnight"}}}'),
    _DUOTONE_IMAGE.replace('{attrs}', ' {"style":{"color":{"duotone":"var:preset|duotone|purple-yellow"}}}'),
    _DUOTONE_IMAGE.replace('{attrs}', ' {"style":{"color":{"duotone":"var:preset|duotone|not-a-preset"}}}'),
    _DUOTONE_IMAGE.replace('{attrs}', ' {"style":{"color":{"duotone":"unset"}}}'),
    _DUOTONE_IMAGE.replace('{attrs}', ' {"style":{"color":{"duotone":["#000","#fff"]}}}'),
    _DUOTONE_IMAGE.replace('{attrs}', ''),
])

# Styles > block duotone presets that settings do not register.
DUOTONE_UNREGISTERED_STYLES = {
    'blocks': {
        'core/image': {'filter': {'duotone': 'var:preset|duotone|not-registered'}},
        'core/cover': {'filter': {'duotone': 'var(--wp--preset--duotone--also-missing)'}},
    },
}
DUOTONE_UNREGISTERED_CONTENT = ''.join([
    _DUOTONE_IMAGE.replace('{attrs}', ''),
    '<!-- wp:cover {"url":"https://example.com/c.jpg","dimRatio":50} --><div class="wp-block-cover">'
    '<span aria-hidden="true" class="wp-block-cover__background has-background-dim"></span>'
    '<img class="wp-block-cover__image-background" alt="" src="https://example.com/c.jpg" data-object-fit="cover"/>'
    '<div class="wp-block-cover__inner-container"><!-- wp:paragraph --><p>Cover</p><!-- /wp:paragraph -->'
    '</div></div><!-- /wp:cover -->',
    _DUOTONE_IMAGE.replace('{attrs}', ' {"style":{"color":{"duotone":"var:preset|duotone|midnight"}}}'),
    _DUOTONE_IMAGE.replace('{attrs}', ''),
])

# A custom duotone preset whose colors are a CSS string: the global styles
# custom property takes the string, and get_filter_svg() warns on its
# foreach and prints a filter with empty tables.
DUOTONE_CSS_SETTINGS = {
    'color': {'duotone': [{'slug': 'no-filter', 'name': 'No filter', 'colors': 'unset'},
                          {'slug': 'Two Tone', 'name': 'Two tone', 'colors': ['#000', '#fff']}]},
}
DUOTONE_CSS_STYLES = {
    'blocks': {
        'core/image': {'filter': {'duotone': 'var:preset|duotone|no-filter'}},
        'core/cover': {'filter': {'duotone': 'var(--wp--preset--duotone--two-tone)'}},
    },
}

SAVES = [
    ('save-header', [
        ('POST', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header', {'id': 'twentytwentyfive//header', 'content': HEADER}),
        ('GET', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header/revisions&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header',
         {'id': 'twentytwentyfive//header', 'content': HEADER.replace('Edited header', 'Edited again'), 'title': 'My header'}),
        ('GET', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header/revisions&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/template-parts&context=edit&per_page=-1', None),
        ('GET', '/', None),
        ('POST', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header&source=theme', {}),
        ('GET', '/?p=1', None),
    ]),
    ('save-home-template', [
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//home',
         {'id': 'twentytwentyfive//home', 'content': '<!-- wp:template-part {"slug":"header"} /-->\n\n<!-- wp:paragraph -->\n<p>Edited home</p>\n<!-- /wp:paragraph -->'}),
        ('GET', '/?rest_route=/wp/v2/templates&context=edit&per_page=-1', None),
        ('GET', '/', None),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//home&source=theme', {}),
        ('GET', '/', None),
    ]),
    ('template-autosaves', [
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//home/autosaves&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//home/autosaves',
         {'id': 'twentytwentyfive//home', 'content': '<!-- wp:paragraph --><p>Blocked</p><!-- /wp:paragraph -->'}),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//nonexistent/autosaves&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//page',
         {'id': 'twentytwentyfive//page', 'content': '<!-- wp:post-content {"layout":{"type":"constrained"}} /-->'}),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves/999999&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves',
         {'id': 'twentytwentyfive//page', 'title': 'Autosaved Page',
          'content': '<!-- wp:post-content {"layout":{"type":"constrained"}} /-->\n<!-- wp:paragraph --><p>Autosave 1</p><!-- /wp:paragraph -->'}),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves',
         {'id': 'twentytwentyfive//page', 'title': 'Autosaved Page',
          'content': '<!-- wp:post-content {"layout":{"type":"constrained"}} /-->\n<!-- wp:paragraph --><p>Autosave 1</p><!-- /wp:paragraph -->'}),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves',
         {'id': 'twentytwentyfive//page',
          'content': '<!-- wp:post-content {"layout":{"type":"constrained"}} /-->\n<!-- wp:paragraph --><p>Autosave 2</p><!-- /wp:paragraph -->'}),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves&context=view', None),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//page/autosaves/1&context=edit', None),
        ('GET', '/wp-admin/post.php?post=2&action=edit', None),
        ('POST', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header',
         {'id': 'twentytwentyfive//header', 'content': HEADER}),
        ('POST', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header/autosaves',
         {'id': 'twentytwentyfive//header', 'content': HEADER.replace('Edited header', 'Autosaved header')}),
        ('GET', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header/autosaves&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header/autosaves/1&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//page&source=theme', {}),
        ('POST', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header&source=theme', {}),
    ]),
    ('create-template', [
        ('POST', '/?rest_route=/wp/v2/templates',
         {'slug': 'page-sample-page', 'title': 'Sample page template', 'content': '<!-- wp:paragraph -->\n<p>Custom</p>\n<!-- /wp:paragraph -->'}),
        ('GET', '/?rest_route=/wp/v2/templates/lookup&slug=page-sample-page', None),
        ('GET', '/?page_id=2', None),
        ('DELETE', '/?rest_route=/wp/v2/templates/twentytwentyfive//page-sample-page&force=true', None),
        ('GET', '/?page_id=2', None),
    ]),
    # Delete without force: the template goes to the trash (as a post), a
    # second delete reports it already trashed, then force removes it.
    ('trash-template', [
        ('POST', '/?rest_route=/wp/v2/templates',
         {'slug': 'page-sample-page', 'title': 'Sample page template', 'content': '<!-- wp:paragraph -->\n<p>Custom</p>\n<!-- /wp:paragraph -->'}),
        ('DELETE', '/?rest_route=/wp/v2/templates/twentytwentyfive//page-sample-page', None),
        ('GET', '/?rest_route=/wp/v2/templates&context=edit&per_page=-1', None),
        ('GET', '/?page_id=2', None),
        ('DELETE', '/?rest_route=/wp/v2/templates/twentytwentyfive//page-sample-page&force=false', None),
        ('POST', '/?rest_route=/wp/v2/templates',
         {'slug': 'wp-custom-template-landing', 'title': 'Landing', 'content': '<!-- wp:paragraph -->\n<p>Landing</p>\n<!-- /wp:paragraph -->'}),
        ('DELETE', '/?rest_route=/wp/v2/templates/twentytwentyfive//wp-custom-template-landing', None),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//wp-custom-template-landing&context=edit', None),
    ]),
    # Add template (the site editor's modal): status, is_wp_suggestion and
    # author arguments; a theme template customised with is_wp_suggestion.
    ('add-template', [
        ('POST', '/?rest_route=/wp/v2/templates',
         {'description': 'Displays a single post on your website unless a custom template has been applied.',
          'slug': 'single-post-hello-world', 'status': 'publish', 'title': 'Post: Hello world!', 'is_wp_suggestion': True}),
        ('GET', '/?rest_route=/wp/v2/templates/twentytwentyfive//single-post-hello-world&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//single-post-hello-world',
         {'id': 'twentytwentyfive//single-post-hello-world', 'author': 999999}),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//single-post-hello-world',
         {'id': 'twentytwentyfive//single-post-hello-world', 'author': 1, 'type': 'wp_template',
          'content': '<!-- wp:post-title /-->'}),
        ('POST', '/?rest_route=/wp/v2/templates',
         {'slug': 'wp-custom-template-plain', 'status': 'publish', 'title': 'Plain', 'is_wp_suggestion': False}),
        ('POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//archive',
         {'id': 'twentytwentyfive//archive', 'is_wp_suggestion': 'false', 'status': 'publish',
          'content': '<!-- wp:paragraph -->\n<p>Archive</p>\n<!-- /wp:paragraph -->'}),
        ('GET', '/?rest_route=/wp/v2/templates&context=edit&per_page=-1', None),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/template-parts',
         {'slug': 'promo', 'title': 'Promo', 'area': 'footer', 'status': 'publish',
          'content': '<!-- wp:paragraph -->\n<p>Promo</p>\n<!-- /wp:paragraph -->'}),
        ('GET', '/?rest_route=/wp/v2/template-parts&context=edit&per_page=-1', None),
    ]),
    # The templates' has_valid_params (slug required, minLength 1, pattern),
    # a slug wp_insert_post sanitizes, and revisions in the embed context.
    ('template-slug-validation', [
        ('POST', '/?rest_route=/wp/v2/templates', {'title': 'No slug'}),
        ('POST', '/?rest_route=/wp/v2/templates', {'slug': ''}),
        ('POST', '/?rest_route=/wp/v2/template-parts', {'slug': '!!!', 'title': 'Bad'}),
        ('GET', '/?rest_route=/wp/v2/templates/lookup', None),
        ('POST', '/?rest_route=/wp/v2/templates', {'slug': 'Page-Sample-Page', 'title': 'Upper', 'content': ''}),
        ('GET', '/?rest_route=/wp/v2/templates/lookup&slug=page-sample-page', None),
        ('DELETE', '/?rest_route=/wp/v2/templates/twentytwentyfive//page-sample-page&force=true', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': {'color': {'text': '#222222'}}}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}/revisions&context=embed', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'status': 'draft', 'slug': 'x', 'author': 999, 'content': 'ignored', 'title': 'Kept'}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}/revisions&context=embed&_embed=true', None),
    ]),
    ('save-global-styles', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': {'color': {'background': '#ff0000'}}}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}/revisions&per_page=100&page=1', None),
        ('GET', '/', None),
    ]),
    ('save-style-variation', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'color': {'palette': {'theme': [{'color': '#111111', 'name': 'Base', 'slug': 'base'}]}}},
          'styles': {'typography': {'fontSize': '20px'}}, 'title': 'Evening'}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('GET', '/?p=1', None),
    ]),
    # Styles > Typography: text and heading fonts, sizes, a block's size and a
    # custom font size preset, then the front end.
    ('save-typography', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {
            'id': '{gs}',
            'settings': {'typography': {'fontSizes': {'custom': [
                {'name': 'Huge', 'slug': 'huge', 'size': '4rem'}]}}},
            'styles': {
                'typography': {'fontFamily': 'var:preset|font-family|fira-code', 'fontSize': 'var:preset|font-size|large',
                               'lineHeight': '1.6', 'letterSpacing': '0.02em'},
                'elements': {
                    'heading': {'typography': {'fontFamily': 'var:preset|font-family|manrope', 'fontWeight': '700'}},
                    'link': {'typography': {'textDecoration': 'none'}},
                    'h1': {'typography': {'fontSize': 'var:preset|font-size|huge'}},
                },
                'blocks': {'core/paragraph': {'typography': {'fontSize': '18px', 'fontStyle': 'italic'}}},
            },
        }),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('GET', '/', None),
        ('GET', '/?p=1', None),
    ]),
    # Styles > custom settings.viewport breakpoints (sanitized: trimmed,
    # px/em/rem only, tablet dropped unless wider than mobile) and the
    # responsive layout, state, navigation and gallery styles they scope.
    ('save-viewport', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'viewport': {'mobile': ' 37.5em ', 'tablet': '1024px', 'desktop': '2000px'}}}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': VIEWPORT_CONTENT}),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'viewport': {'mobile': '900px', 'tablet': '50rem'}}}),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'viewport': {'mobile': 'calc(10px)', 'tablet': '.5em'}}}),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'viewport': {'mobile': '40%', 'tablet': 700}}}),
        ('GET', '/?p=1', None),
    ]),
    # Viewport block visibility (block-supports/block-visibility.php):
    # wp-block-hidden-<viewport> classes, their `display:none !important`
    # rules in each breakpoint's media query (desktop included) and
    # fetchpriority=auto on the hidden block's images.
    ('save-viewport-visibility', [
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': VISIBILITY_CONTENT}),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'viewport': {'mobile': '500px', 'tablet': '900px'}}}),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'viewport': {'mobile': '600px', 'tablet': '10px'}}}),
        ('GET', '/?p=1', None),
    ]),
    # Styles > per-breakpoint block styles: theme.json sanitize keeps the
    # @mobile/@tablet states of blocks and elements (not @desktop), and the
    # responsive block and block element nodes render in media queries.
    ('save-responsive-styles', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': RESPONSIVE_STYLES}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': RESPONSIVE_CONTENT}),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': {'viewport': {'mobile': '500px'}}, 'styles': RESPONSIVE_STYLES}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('GET', '/?p=1', None),
    ]),
    # Styles > block states: core/button and core/navigation-link pseudo
    # selector nodes (with pseudo-scoped feature selectors), their
    # responsive @media nodes, and the navigation-link -current custom state.
    ('save-pseudo-styles', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': PSEUDO_STYLES}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': PSEUDO_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    # Styles > block style variation states: :hover/:focus pseudo states and
    # @mobile/@tablet breakpoints inside a variation (base, feature, pseudo,
    # custom CSS and nested element rules in media queries).
    ('save-variation-states', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': VARIATION_STATE_STYLES}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': VARIATION_STATE_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    # Styles > button width: percentage widths (direct and dimension
    # presets) become the block-gap calc() in block, pseudo, responsive and
    # variation rules; paragraph textIndent "all" retargets its selector.
    ('save-button-width', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': BUTTON_WIDTH_SETTINGS, 'styles': BUTTON_WIDTH_STYLES}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': BUTTON_WIDTH_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    # Styles > block duotone filters with non-preset values: the stylesheet
    # moves them to each block's duotone selector and drops 'unset'.
    ('save-duotone-filters', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': DUOTONE_STYLES}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': DUOTONE_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    ('save-site-identity', [
        ('POST', '/?rest_route=/wp/v2/settings', {'title': 'Edited Title', 'description': 'Edited tagline'}),
        ('GET', '/', None),
    ]),
    ('save-site-logo', [
        ('POST', '/?rest_route=/wp/v2/settings', {'site_logo': 32, 'site_icon': 32}),
        ('GET', '/?rest_route=/&_fields=description,gmt_offset,home,image_max_bit_depth,image_sizes,image_size_threshold,image_strip_meta,name,site_icon,site_icon_url,site_logo,timezone_string,url,page_for_posts,page_on_front,show_on_front', None),
        ('GET', '/', None),
        ('POST', '/?rest_route=/wp/v2/settings', {'site_logo': 0}),
        ('GET', '/?p=1', None),
    ]),
    ('footnotes-post', [
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': FOOTNOTE_CONTENT, 'meta': {'footnotes': FOOTNOTES}}),
        ('GET', '/?rest_route=/wp/v2/posts/1/revisions&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'meta': {'footnotes': FOOTNOTES.replace('A note', 'An edited note')}}),
        ('GET', '/?rest_route=/wp/v2/posts/1/revisions&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': FOOTNOTE_CONTENT, 'meta': {'footnotes': FOOTNOTES.replace('A note', 'An edited note')}}),
        ('GET', '/?rest_route=/wp/v2/posts/1&context=edit', None),
        ('GET', '/?p=1', None),
    ]),
    ('footnotes-page-create', [
        ('POST', '/?rest_route=/wp/v2/pages',
         {'title': 'Footnoted', 'status': 'publish', 'content': FOOTNOTE_CONTENT, 'meta': {'footnotes': FOOTNOTES}}),
        ('GET', '/?pagename=footnoted', None),
    ]),
    ('footnotes-markup-page', [
        ('POST', '/?rest_route=/wp/v2/pages',
         {'title': 'Footnoted markup', 'status': 'publish', 'content': FOOTNOTE_CONTENT,
          'meta': {'footnotes': FOOTNOTES.replace('A note', 'A <em>note</em> <script>x()</script> &amp; AT&T <a href=\\"javascript:x()\\" onclick=\\"y()\\">link</a>')}}),
        ('GET', '/?pagename=footnoted-markup', None),
    ]),
    ('create-navigation', [
        ('POST', '/?rest_route=/wp/v2/navigation',
         {'title': 'Main menu', 'status': 'publish', 'content': '<!-- wp:navigation-link {"label":"Home","url":"/","kind":"custom"} /-->'}),
        ('GET', '/?rest_route=/wp/v2/navigation&context=edit&per_page=100&order=desc&orderby=date&status%5B0%5D=publish&status%5B1%5D=draft', None),
        ('POST', '/?rest_route=/wp/v2/navigation/4', {'id': 4, 'content': '<!-- wp:navigation-link {"label":"About","url":"/about","kind":"custom"} /-->'}),
        ('GET', '/?rest_route=/wp/v2/navigation/4&context=edit', None),
        ('GET', '/', None),
    ]),
    ('navigation-ref', [
        ('POST', '/?rest_route=/wp/v2/navigation/4', {'id': 4, 'content': NAV_ITEMS}),
        ('POST', '/?rest_route=/wp/v2/template-parts/twentytwentyfive//header',
         {'id': 'twentytwentyfive//header', 'content': HEADER_WITH_NAV}),
        ('GET', '/', None),
        ('GET', '/?page_id=2', None),
    ]),
    # Styles > a block style variation's inner block styles for
    # core/post-comments, the legacy block registered without block.json:
    # the variation instance stylesheet scopes its default selector.
    ('save-variation-legacy-inner-block', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': VARIATION_LEGACY_STYLES}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': VARIATION_LEGACY_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    ('save-duotone-presets', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': DUOTONE_PRESET_STYLES}),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': DUOTONE_PRESET_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    # Styles > a block duotone preset that settings do not register:
    # WP_Duotone::enqueue_global_styles_preset is _doing_it_wrong() and
    # enqueues no filter, but the block still takes the filter class.
    ('save-duotone-unregistered-preset', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': DUOTONE_UNREGISTERED_STYLES}),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': DUOTONE_UNREGISTERED_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    ('save-duotone-css-preset', [
        ('POST', '/?rest_route=/wp/v2/global-styles/{gs}',
         {'id': '{gs}', 'settings': DUOTONE_CSS_SETTINGS, 'styles': DUOTONE_CSS_STYLES}),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': DUOTONE_PRESET_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    # core/navigation that never collapses into an overlay: its menu from
    # the wp_navigation post named by ref (and that post's title as its
    # aria-label), the fallback menu for a missing ref or no inner blocks,
    # and nothing for a menu that contains a navigation block.
    ('navigation-never-ref', [
        ('POST', '/?rest_route=/wp/v2/navigation/4', {'id': 4, 'content': NAV_ITEMS}),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': NAV_NEVER_CONTENT}),
        ('GET', '/?p=1', None),
        ('POST', '/?rest_route=/wp/v2/navigation/4',
         {'id': 4, 'content': '<!-- wp:navigation-link {"label":"Loop","url":"#"} /--><!-- wp:navigation {"ref":4} /-->'}),
        ('GET', '/?p=1', None),
    ]),
    ('navigation-legacy-and-children', [
        ('POST', '/?rest_route=/wp/v2/navigation/4', {'id': 4, 'content': NAV_ITEMS}),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': NAV_LEGACY_CHILDREN_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
    ('navigation-custom-overlay', [
        ('POST', '/?rest_route=/wp/v2/navigation/4', {'id': 4, 'content': NAV_ITEMS}),
        ('POST', '/?rest_route=/wp/v2/template-parts', {
            'slug': 'nav-overlay-custom',
            'title': 'Nav Overlay Custom',
            'area': 'navigation-overlay',
            'content': NAV_OVERLAY_CUSTOM_PART,
        }),
        ('POST', '/?rest_route=/wp/v2/template-parts', {
            'slug': 'nav-overlay-no-close',
            'title': 'Nav Overlay No Close',
            'area': 'navigation-overlay',
            'content': NAV_OVERLAY_NO_CLOSE_PART,
        }),
        ('POST', '/?rest_route=/wp/v2/posts/1', {'content': NAV_CUSTOM_OVERLAY_CONTENT}),
        ('GET', '/?p=1', None),
    ]),
]


class Form(dict):
    """A multipart/form-data body (the font library's FormData); a tuple
    value (file name, file path relative to the root or bytes, type) is a
    file part."""


FONTS = 'assets/wp-content/themes/twentytwentythree/assets/fonts/'
WOFF2 = ('DMSans-Regular.woff2', FONTS + 'dm-sans/DMSans-Regular.woff2', 'font/woff2')
TTF = ('Inter.ttf', FONTS + 'inter/Inter-VariableFont_slnt,wght.ttf', 'font/ttf')


def family(**settings):
    return json.dumps(settings)


MONO = family(name='<b>Wprs</b> Mono', slug='Wprs Mono!', fontFamily='Wprs Mono, monospace',
              preview='https://example.org/mono.svg')
# The font library (Styles > Typography > Manage fonts): installs, edits and
# deletions, in the `fonts` state; `{font3}` is the family a step installed.
FONT_SAVES = [
    ('font-install', [
        ('POST', '/?rest_route=/wp/v2/font-families', Form(font_family_settings=MONO)),
        ('GET', '/?rest_route=/wp/v2/font-families/{font3}&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/font-families&context=edit&_embed=true&_locale=user', None),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': MONO}),
        ('POST', '/?rest_route=/wp/v2/font-families',
         Form(font_family_settings=family(name='Plain', slug='plain', fontFamily='Plain'), theme_json_version='3')),
        ('POST', '/?rest_route=/wp/v2/font-families&_fields=id,font_family_settings',
         {'font_family_settings': family(slug='generic', name='Generic', fontFamily='generic(ui-sans), "Quoted", 0, , serif')}),
    ]),
    ('font-update', [
        ('POST', '/?rest_route=/wp/v2/font-families/{font}', {'font_family_settings': family(name='Renamed Sans')}),
        ('GET', '/?rest_route=/wp/v2/font-families/{font}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/font-families/{font2}',
         Form(font_family_settings=family(fontFamily="'Serif Two', serif", preview='https://example.org/s.svg'))),
        ('PUT', '/?rest_route=/wp/v2/font-families/{font2}', {'font_family_settings': family(name='Serif Two')}),
        ('POST', '/?rest_route=/wp/v2/font-families/{font}', {'font_family_settings': family(slug='other')}),
        ('POST', '/?rest_route=/wp/v2/font-families/{font}', {'font_family_settings': family(fontFamily='')}),
        ('POST', '/?rest_route=/wp/v2/font-families/999999', {'font_family_settings': family(name='Nope')}),
        ('GET', '/?rest_route=/wp/v2/font-families&context=edit', None),
    ]),
    ('font-validation', [
        ('POST', '/?rest_route=/wp/v2/font-families', {}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': {'name': 'Object'}}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': 'not json'}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': '5'}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': family(name='A', fontFamily='A')}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': family(name='A', slug='a', fontFamily='A', extra='x')}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': family(name='', slug='a', fontFamily='A')}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': family(name=7, slug='a', fontFamily='A')}),
        ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': '[]'}),
        ('POST', '/?rest_route=/wp/v2/font-families/{font}', {'font_family_settings': '[1]'}),
        ('POST', '/?rest_route=/wp/v2/font-families/{font}', {'font_family_settings': 'null'}),
    ]),
    ('font-delete', [
        ('DELETE', '/?rest_route=/wp/v2/font-families/{font}', None),
        ('DELETE', '/?rest_route=/wp/v2/font-families/{font}&force=true', None),
        ('GET', '/?rest_route=/wp/v2/font-families&context=edit', None),
        ('DELETE', '/?rest_route=/wp/v2/font-families/{font2}&force=1', None),
    ]),
    ('font-face-delete', [
        ('DELETE', '/?rest_route=/wp/v2/font-families/{font2}/font-faces/{face}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/font-families/999999/font-faces/{face}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/font-families/{font}/font-faces/{face}', None),
        ('DELETE', '/?rest_route=/wp/v2/font-families/{font}/font-faces/{face}&force=true', None),
        ('GET', '/?rest_route=/wp/v2/font-families/{font}&context=edit', None),
    ]),
]
def tpl_body(text):
    return f'<!-- wp:paragraph -->\n<p>{text}</p>\n<!-- /wp:paragraph -->'


TPL = '/?rest_route=/wp/v2/templates/twentytwentyfive//wprs-method'
PART = '/?rest_route=/wp/v2/template-parts/twentytwentyfive//wprs-part'
# Every method a site-building route registers (POST, PUT, PATCH, DELETE),
# the revisions and autosaves under it, one resource at a time.
METHOD_SAVES = [
    ('method-templates', [
        ('POST', '/?rest_route=/wp/v2/templates', {'slug': 'wprs-method', 'title': 'Method', 'content': tpl_body('One')}),
        ('PUT', TPL, {'content': tpl_body('Two')}),
        ('PATCH', TPL, {'title': 'Method patched', 'content': tpl_body('Three')}),
        ('GET', TPL + '/revisions&context=edit', None),
        ('GET', TPL + '/revisions/{tplrev}&context=edit', None),
        ('GET', TPL + '/revisions/999999&context=edit', None),
        ('POST', TPL + '/autosaves', {'id': 'twentytwentyfive//wprs-method', 'content': tpl_body('Auto')}),
        ('GET', TPL + '/autosaves&context=edit', None),
        ('GET', TPL + '/autosaves/{tplauto}&context=edit', None),
        ('DELETE', TPL + '/revisions/{tplrev}', None),
        ('DELETE', TPL + '/revisions/{tplrev}&force=true', None),
        ('DELETE', TPL + '/revisions/{tplrev}&force=true', None),
        ('DELETE', TPL + '&force=true', None),
        ('GET', TPL + '&context=edit', None),
    ]),
    ('method-template-parts', [
        ('POST', '/?rest_route=/wp/v2/template-parts', {'slug': 'wprs-part', 'title': 'Part', 'area': 'footer',
                                                       'content': tpl_body('One')}),
        ('PUT', PART, {'content': tpl_body('Two')}),
        ('PATCH', PART, {'title': 'Part patched', 'content': tpl_body('Three')}),
        ('GET', PART + '/revisions&context=edit', None),
        ('GET', PART + '/revisions/{partrev}&context=edit', None),
        ('POST', PART + '/autosaves', {'id': 'twentytwentyfive//wprs-part', 'content': tpl_body('Auto')}),
        ('GET', PART + '/autosaves&context=edit', None),
        ('GET', PART + '/autosaves/{partauto}&context=edit', None),
        ('DELETE', PART + '/revisions/{partrev}&force=true', None),
        ('DELETE', PART + '&force=true', None),
        ('GET', PART + '&context=edit', None),
    ]),
    ('method-navigation', [
        ('POST', '/?rest_route=/wp/v2/navigation', {'title': 'Method nav', 'status': 'publish', 'content': tpl_body('One')}),
        ('PUT', '/?rest_route=/wp/v2/navigation/{navnew}', {'content': tpl_body('Two')}),
        ('PATCH', '/?rest_route=/wp/v2/navigation/{navnew}', {'title': 'Method nav', 'content': tpl_body('Three')}),
        ('POST', '/?rest_route=/wp/v2/navigation/{navnew}', {'title': 'Method nav', 'content': tpl_body('Post')}),
        ('GET', '/?rest_route=/wp/v2/navigation/{navnew}/revisions&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/navigation/{navnew}/revisions/{navrev}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/navigation/{navnew}/autosaves', {'id': '{navnew}', 'content': tpl_body('Auto')}),
        ('GET', '/?rest_route=/wp/v2/navigation/{navnew}/autosaves&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/navigation/{navnew}/autosaves/{navauto}&context=edit', None),
        ('DELETE', '/?rest_route=/wp/v2/navigation/{navnew}/revisions/{navrev}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/navigation/{navnew}', None),
        ('DELETE', '/?rest_route=/wp/v2/navigation/{navnew}&force=true', None),
    ]),
    ('method-blocks', [
        ('POST', '/?rest_route=/wp/v2/blocks', {'title': 'Method block', 'status': 'publish', 'content': tpl_body('One')}),
        ('PATCH', '/?rest_route=/wp/v2/blocks/{blknew}', {'content': tpl_body('Two')}),
        ('PUT', '/?rest_route=/wp/v2/blocks/{blknew}', {'content': tpl_body('Three'), 'title': 'Method block'}),
        ('POST', '/?rest_route=/wp/v2/blocks/{blknew}', {'content': tpl_body('Post')}),
        ('GET', '/?rest_route=/wp/v2/blocks/{blknew}&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/blocks/{blknew}/revisions&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/blocks/{blknew}/revisions/{blkrev}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/blocks/{blknew}/autosaves', {'id': '{blknew}', 'content': tpl_body('Auto')}),
        ('GET', '/?rest_route=/wp/v2/blocks/{blknew}/autosaves&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/blocks/{blknew}/autosaves/{blkauto}&context=edit', None),
        ('DELETE', '/?rest_route=/wp/v2/blocks/{blknew}/revisions/{blkrev}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/blocks/{blknew}&force=true', None),
    ]),
    ('method-global-styles', [
        ('PUT', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': {'color': {'text': '#111111'}}}),
        ('PATCH', '/?rest_route=/wp/v2/global-styles/{gs}', {'id': '{gs}', 'styles': {'color': {'text': '#222222'}}}),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}/revisions&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}/revisions/{gsrev}&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}/revisions/{gsrev}', None),
        ('GET', '/?rest_route=/wp/v2/global-styles/{gs}/revisions/999999', None),
    ]),
    ('method-posts', [
        ('POST', '/?rest_route=/wp/v2/posts', {'title': 'Method post', 'status': 'publish', 'content': tpl_body('One')}),
        ('PUT', '/?rest_route=/wp/v2/posts/{mpost}', {'content': tpl_body('Two')}),
        ('GET', '/?rest_route=/wp/v2/posts/{mpost}/revisions&context=edit', None),
        ('DELETE', '/?rest_route=/wp/v2/posts/{mpost}/revisions/{mpostrev}', None),
        ('DELETE', '/?rest_route=/wp/v2/posts/{mpost}/revisions/{mpostrev}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/posts/{mpost}/revisions/{mpostrev}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/posts/{mpost}&force=true', None),
    ]),
    ('method-pages', [
        ('POST', '/?rest_route=/wp/v2/pages', {'title': 'Method page', 'status': 'publish', 'content': tpl_body('One')}),
        ('PUT', '/?rest_route=/wp/v2/pages/{mpage}', {'content': tpl_body('Two')}),
        ('GET', '/?rest_route=/wp/v2/pages/{mpage}/revisions&context=edit', None),
        ('DELETE', '/?rest_route=/wp/v2/pages/{mpage}/revisions/{mpagerev}', None),
        ('DELETE', '/?rest_route=/wp/v2/pages/{mpage}/revisions/{mpagerev}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/pages/{mpage}/revisions/{mpagerev}&force=true', None),
        ('DELETE', '/?rest_route=/wp/v2/pages/{mpage}&force=true', None),
    ]),
    ('method-pattern-categories', [
        ('POST', '/?rest_route=/wp/v2/wp_pattern_category', {'name': 'Method cat'}),
        ('PUT', '/?rest_route=/wp/v2/wp_pattern_category/{patcat}', {'description': 'Put'}),
        ('PATCH', '/?rest_route=/wp/v2/wp_pattern_category/{patcat}', {'description': 'Patch'}),
        ('DELETE', '/?rest_route=/wp/v2/wp_pattern_category/{patcat}', None),
        ('DELETE', '/?rest_route=/wp/v2/wp_pattern_category/{patcat}&force=true', None),
    ]),
    ('method-settings', [
        ('PATCH', '/?rest_route=/wp/v2/settings', {'title': 'Patched title', 'posts_per_page': 7}),
        ('PUT', '/?rest_route=/wp/v2/settings', {'description': 'Put tagline'}),
        ('GET', '/?rest_route=/wp/v2/settings', None),
    ]),
    ('method-menus', [
        ('PUT', '/?rest_route=/wp/v2/menus/{menu}', {'description': 'Put menu'}),
        ('PATCH', '/?rest_route=/wp/v2/menus/{menu}', {'name': 'Patched menu'}),
        ('GET', '/?rest_route=/wp/v2/menus/{menu}&context=edit', None),
    ]),
    ('method-sidebars', [
        ('PATCH', '/?rest_route=/wp/v2/sidebars/wp_inactive_widgets', {'widgets': []}),
        ('GET', '/?rest_route=/wp/v2/sidebars/wp_inactive_widgets&context=edit', None),
    ]),
]
FONT_METHODS = [
    ('font-methods', [
        ('PATCH', '/?rest_route=/wp/v2/font-families/{font}', {'font_family_settings': family(name='Patched Sans')}),
        ('GET', '/?rest_route=/wp/v2/font-families/{font}&context=edit', None),
    ]),
]

FACES = '/?rest_route=/wp/v2/font-families/{font}/font-faces'
# Font face installs (Manage fonts > Upload, and collection installs, which
# upload the downloaded files) and their validation.
FONT_UPLOADS = [
    ('font-upload', [
        ('POST', FACES, Form(font_face_settings=json.dumps({
            'fontFamily': 'Wprs Sans', 'fontStyle': 'normal', 'fontWeight': '500', 'src': 'file-0-0'}),
            **{'file-0-0': WOFF2})),
        ('GET', FACES + '&context=edit', None),
        ('GET', '/?rest_route=/wp/v2/font-families/{font}&context=edit&_embed=true', None),
        ('POST', FACES, Form(font_face_settings=json.dumps({
            'fontFamily': 'Wprs Sans', 'fontWeight': 500, 'src': 'file-0-0'}), **{'file-0-0': WOFF2})),
        ('POST', FACES, Form(font_face_settings=json.dumps({
            'fontFamily': '"Wprs Sans"', 'fontStyle': 'italic', 'fontWeight': 'bold', 'fontStretch': 'semi-condensed',
            'fontDisplay': 'swap', 'unicodeRange': 'u+0000-00ff', 'src': ['file-1-0', 'file-1-1']}),
            **{'file-1-0': WOFF2, 'file-1-1': TTF})),
        ('POST', FACES + '&_fields=id,parent,font_face_settings', {'font_face_settings': json.dumps({
            'fontFamily': 'Wprs Sans', 'fontWeight': '300', 'src': ['  http://127.0.0.1:8081/wp-content/f.woff2',
                                                                   'https://93.184.215.14/f.woff']})}),
        ('GET', FACES + '&context=edit&per_page=100', None),
        ('DELETE', '/?rest_route=/wp/v2/font-families/{font}&force=true', None),
    ]),
    ('font-upload-errors', [
        ('POST', FACES, Form(font_face_settings=json.dumps({'fontFamily': 'A', 'src': 'file-0-0'}),
                             **{'file-0-0': ('notes.txt', b'plain text notes', 'text/plain')})),
        ('POST', FACES, Form(font_face_settings=json.dumps({'fontFamily': 'A', 'src': 'file-0-0'}),
                             **{'file-0-0': ('DMSans.woff', WOFF2[1], 'font/woff')})),
        ('POST', FACES, Form(font_face_settings=json.dumps({'fontFamily': 'A', 'src': 'http://10.0.0.1/a.woff2'}))),
        ('POST', FACES, Form(font_face_settings=json.dumps({'fontFamily': 'A', 'src': 'https://93.184.215.14/a.woff2'}),
                             **{'file-9': WOFF2})),
        ('POST', FACES, Form(font_face_settings=json.dumps({'fontFamily': 'A', 'src': 'file-0-0'}))),
        ('POST', '/?rest_route=/wp/v2/font-families/999999/font-faces',
         {'font_face_settings': json.dumps({'fontFamily': 'A', 'src': 'https://93.184.215.14/a.woff2'})}),
        ('POST', FACES, {}),
        ('POST', FACES, {'font_face_settings': ['x']}),
        ('POST', FACES, {'font_face_settings': '{'}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': 'A'})}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': 'A', 'src': 'x', 'colour': 'red'})}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': 'A', 'src': 'x', 'fontWeight': True})}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': 'A', 'src': 'x', 'fontDisplay': 'late'})}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': '', 'src': 'x'})}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': 'A', 'src': []})}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': 'A', 'src': ['https://93.184.215.14/a', ' ']})}),
        ('POST', FACES, {'font_face_settings': json.dumps({'fontFamily': 'A', 'src': 'not a url'})}),
        ('GET', FACES + '&context=edit', None),
    ]),
]
# Writes by users without edit_theme_options: valid bodies are refused,
# invalid ones fail validation first.
FONT_DENIED = [
    ('POST', '/?rest_route=/wp/v2/font-families', Form(font_family_settings=MONO)),
    ('POST', '/?rest_route=/wp/v2/font-families', {'font_family_settings': 'not json'}),
    ('POST', '/?rest_route=/wp/v2/font-families/{font}', {'font_family_settings': family(name='X')}),
    ('DELETE', '/?rest_route=/wp/v2/font-families/{font}&force=true', None),
    ('DELETE', '/?rest_route=/wp/v2/font-families/{font}/font-faces/{face}&force=true', None),
    ('POST', FACES, Form(font_face_settings=json.dumps({'fontFamily': 'A', 'src': 'file-0-0'}), **{'file-0-0': WOFF2})),
]

# The editors' preferences persistence (@wordpress/preferences-persistence):
# a keepalive PUT of the whole preferences object on the first load and on
# each preference change.
PREFERENCES = {'core': {'fixedToolbar': True, 'distractionFree': False},
               'core/edit-site': {'welcomeGuide': False, 'welcomeGuideStyles': False, 'welcomeGuidePage': False},
               'core/edit-post': {}, '_modified': '2026-11-19T16:06:56.920Z'}
PREFERENCE_SAVES = [
    ('PUT', '/?rest_route=/wp/v2/users/me&_locale=user', {'meta': {'persisted_preferences': PREFERENCES}}),
    ('GET', '/?rest_route=/wp/v2/users/me&context=edit', None),
    ('PUT', '/?rest_route=/wp/v2/users/me&_locale=user', {'meta': {'persisted_preferences': PREFERENCES}}),
    ('PUT', '/?rest_route=/wp/v2/users/me&_locale=user', {'meta': {'persisted_preferences': dict(
        PREFERENCES, _modified='2026-11-19T16:07:12.004Z', core={'fixedToolbar': False, 'showListViewByDefault': True})}}),
    ('POST', '/?rest_route=/wp/v2/users/me&_fields=id,meta', {'meta': {'persisted_preferences': {'core': {'a': 1}}}}),
]

# The Patterns screens (site editor and post editor): a new category, an
# unsynced and a synced pattern, rename, recategorise, force delete.
# `{patcat}` and `{pattern}` resolve after the steps that create them.
PATTERN_CONTENT = '<!-- wp:paragraph -->\n<p>Sale</p>\n<!-- /wp:paragraph -->'
PATTERN_SAVES = [
    ('POST', '/?rest_route=/wp/v2/wp_pattern_category&_locale=user', {'name': 'Promos'}),
    ('POST', '/?rest_route=/wp/v2/blocks&_locale=user',
     {'title': 'Promo banner', 'content': PATTERN_CONTENT, 'status': 'publish',
      'meta': {'wp_pattern_sync_status': 'unsynced'}, 'wp_pattern_category': ['{patcat}']}),
    ('GET', '/?rest_route=/wp/v2/blocks/{pattern}&context=edit', None),
    ('GET', '/?rest_route=/wp/v2/wp_pattern_category&slug=promos&_fields=id,name,description,slug,count,link', None),
    ('POST', '/?rest_route=/wp/v2/blocks/{pattern}&_locale=user', {'id': '{pattern}', 'title': 'Renamed promo', 'wp_pattern_category': []}),
    ('GET', '/?rest_route=/wp/v2/blocks&context=edit&per_page=100', None),
    ('POST', '/?rest_route=/wp/v2/blocks&_locale=user',
     {'title': 'Synced footer', 'content': PATTERN_CONTENT, 'status': 'publish', 'wp_pattern_category': ['{patcat}']}),
    ('PUT', '/?rest_route=/wp/v2/blocks/{pattern}', {'meta': {'wp_pattern_sync_status': 'partial'}, 'wp_pattern_category': ['{patcat}']}),
    ('DELETE', '/?rest_route=/wp/v2/blocks/{pattern}&force=true', None),
    ('GET', '/?rest_route=/wp/v2/wp_pattern_category&slug=promos&_fields=id,name,description,slug,count,link', None),
    ('GET', '/?rest_route=/wp/v2/blocks&context=edit&per_page=100', None),
]

# Block bindings whose sources return null: the blocks render as written
# (WP_Block::process_block_bindings computes no attributes). The page's
# rendered content is read through REST, the site editor's preload and the
# front end.
BOUND_CONTENT = (
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"movie_field"}}}}} -->\n'
    '<p>Unregistered meta</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"_edit_last"}}}}} -->\n'
    '<p>Protected meta</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:heading {"metadata":{"name":"Hero","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<h2 class="wp-block-heading">No overrides</h2>\n<!-- /wp:heading -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"plugin/missing"}}}} -->\n'
    '<p>Unregistered source</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-data","args":{"field":"title"}}}}} -->\n'
    '<p>Unknown post field</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:list -->\n<ul class="wp-block-list"><!-- wp:list-item {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"name"}}}}} -->\n'
    '<li>No term context</li>\n<!-- /wp:list-item --></ul>\n<!-- /wp:list -->\n\n'
    '<!-- wp:group {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"footnotes"}}}},"layout":{"type":"constrained"}} -->\n'
    '<div class="wp-block-group"><!-- wp:paragraph {"metadata":{"bindings":{"url":{"source":"core/post-meta","args":{"key":"footnotes"}}}}} -->\n'
    '<p>Unsupported attributes</p>\n<!-- /wp:paragraph --></div>\n<!-- /wp:group -->'
)
BINDINGS = [
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Bound page', 'slug': 'wprs-bound-page', 'status': 'publish', 'content': BOUND_CONTENT}),
    ('GET', '/?rest_route=/wp/v2/pages/{bound}&context=edit', None),
    ('GET', '/wp-admin/site-editor.php?p=%2Fpage%2F{bound}&canvas=edit', None),
    ('GET', '/wp-admin/site-editor.php?postType=page&postId={bound}', None),
    ('GET', '/?page_id={bound}', None),
]

# core/post-data values: the page's date and permalink spliced into rich
# text and button attributes (WP_Block::replace_html), and passed to
# render_block_core_post_date as `datetime`. The page has a fixed date; a
# bound post date whose field the source does not know renders nothing,
# while one bound without `args` still takes the legacy branch.
DATA_BOUND_CONTENT = (
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-data","args":{"field":"date"}}}}} -->\n'
    '<p>Bound date</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-data","args":{"key":"date"}}}}} -->\n'
    '<p>Bound by key</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:heading {"metadata":{"bindings":{"content":{"source":"core/post-data","args":{"field":"link"}}}}} -->\n'
    '<h2 class="wp-block-heading">Bound link</h2>\n<!-- /wp:heading -->\n\n'
    '<!-- wp:buttons -->\n<div class="wp-block-buttons"><!-- wp:button {"metadata":{"bindings":{"url":{"source":"core/post-data","args":{"field":"link"}},"text":{"source":"core/post-data","args":{"field":"date"}}}}} -->\n'
    '<div class="wp-block-button"><a class="wp-block-button__link wp-element-button" href="https://example.com/">Read more</a></div>\n'
    '<!-- /wp:button --></div>\n<!-- /wp:buttons -->\n\n'
    '<!-- wp:post-date {"format":"Y-m-d H:i","metadata":{"bindings":{"datetime":{"source":"core/post-data","args":{"field":"date"}}}}} /-->\n\n'
    '<!-- wp:post-date {"metadata":{"bindings":{"datetime":{"source":"core/post-data","args":{"field":"title"}}}}} /-->\n\n'
    '<!-- wp:post-date {"isLink":true,"metadata":{"bindings":{"datetime":{"source":"core/post-data"}}}} /-->\n\n'
    '<!-- wp:post-date /-->'
)
DATA_BINDINGS = [
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Data bound page', 'slug': 'wprs-data-bound-page', 'status': 'publish',
      'date': '2024-03-05T10:20:30', 'content': DATA_BOUND_CONTENT}),
    ('GET', '/?rest_route=/wp/v2/pages/{databound}&context=edit', None),
    ('GET', '/?page_id={databound}', None),
]

# core/post-meta values: a page's registered `footnotes` meta (shown in
# REST for post, page and wp_block) spliced into rich text and a button;
# a protected key, a key registered only for wp_block and an unregistered
# key leave the markup as saved.
META_BOUND_CONTENT = (
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"footnotes"}}}}} -->\n'
    '<p>Bound footnotes</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:heading {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"wp_pattern_sync_status"}}}}} -->\n'
    '<h2 class="wp-block-heading">Sync status</h2>\n<!-- /wp:heading -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"_edit_last"}}}}} -->\n'
    '<p>Protected</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/post-meta","args":{"key":"wprs_unregistered"}}}}} -->\n'
    '<p>Unregistered</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:buttons -->\n<div class="wp-block-buttons"><!-- wp:button {"metadata":{"bindings":{"text":{"source":"core/post-meta","args":{"key":"footnotes"}}}}} -->\n'
    '<div class="wp-block-button"><a class="wp-block-button__link wp-element-button" href="https://example.com/">Notes</a></div>\n'
    '<!-- /wp:button --></div>\n<!-- /wp:buttons -->'
)
META_BINDINGS = [
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Meta bound page', 'slug': 'wprs-meta-bound-page', 'status': 'publish',
      'content': META_BOUND_CONTENT, 'meta': {'footnotes': '[{"content":"A bound note","id":"n1"}]'}}),
    ('GET', '/?page_id={metabound}', None),
]

# core/term-data values: each tag a terms-query lists (hideEmpty off)
# provides termId/taxonomy context to its template's paragraphs and button,
# whose bound fields are escaped (description through wp_kses_post); an
# unknown field and a missing field leave the markup as saved.
TERM_BOUND_CONTENT = (
    '<!-- wp:terms-query {"termQuery":{"perPage":3,"taxonomy":"post_tag","order":"desc","orderBy":"name","include":[],"hideEmpty":false,"showNested":false,"inherit":false}} -->\n'
    '<div class="wp-block-terms-query"><!-- wp:term-template -->\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"id"}}}}} -->\n'
    '<p>Term id</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"name"}}}}} -->\n'
    '<p>Term name</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"slug"}}}}} -->\n'
    '<p>Term slug</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"description"}}}}} -->\n'
    '<p>Term description</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"parent"}}}}} -->\n'
    '<p>Term parent</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"count"}}}}} -->\n'
    '<p>Term count</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data","args":{"field":"bogus"}}}}} -->\n'
    '<p>Term bogus</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"core/term-data"}}}} -->\n'
    '<p>No field</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:buttons -->\n<div class="wp-block-buttons"><!-- wp:button {"metadata":{"bindings":{"url":{"source":"core/term-data","args":{"field":"link"}},"text":{"source":"core/term-data","args":{"field":"name"}}}}} -->\n'
    '<div class="wp-block-button"><a class="wp-block-button__link wp-element-button" href="https://example.com/">Term link</a></div>\n'
    '<!-- /wp:button --></div>\n<!-- /wp:buttons -->\n'
    '<!-- /wp:term-template --></div>\n<!-- /wp:terms-query -->'
)
TERM_BINDINGS = [
    ('POST', '/?rest_route=/wp/v2/tags&_locale=user',
     {'name': 'Zz bound <tag> & co', 'slug': 'zz-bound-tag',
      'description': 'Tag <b>bold</b><script>alert(1)</script> & text'}),
    ('POST', '/?rest_route=/wp/v2/tags&_locale=user', {'name': 'Zy plain', 'slug': 'zy-plain'}),
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Term bound page', 'slug': 'wprs-term-bound-page', 'status': 'publish',
      'content': TERM_BOUND_CONTENT}),
    ('GET', '/?page_id={termbound}', None),
]

# Navigation link and submenu `url` bindings: the post-data and term-data
# sources read the entity from the block's own `id`/`type` attributes (`tag`
# maps to post_tag), and the computed `url` reaches the render callback's
# href through esc_url. Sample Page (2) and Uncategorized (1) exist on every
# instance; the bogus field and the missing id leave the saved url.
NAV_BOUND_CONTENT = (
    '<!-- wp:navigation {"overlayMenu":"never"} -->\n'
    '<!-- wp:navigation-link {"label":"Bound page","type":"page","id":2,"url":"https://example.com/stale","kind":"post-type","metadata":{"bindings":{"url":{"source":"core/post-data","args":{"field":"link"}}}}} /-->\n'
    '<!-- wp:navigation-link {"label":"Bound category","type":"category","id":1,"url":"https://example.com/old-cat","kind":"taxonomy","metadata":{"bindings":{"url":{"source":"core/term-data","args":{"field":"link"}}}}} /-->\n'
    '<!-- wp:navigation-link {"label":"Bogus field","type":"page","id":2,"url":"https://example.com/kept","kind":"post-type","metadata":{"bindings":{"url":{"source":"core/post-data","args":{"field":"title"}}}}} /-->\n'
    '<!-- wp:navigation-link {"label":"No id","url":"https://example.com/no-id","kind":"custom","metadata":{"bindings":{"url":{"source":"core/post-data","args":{"field":"link"}}}}} /-->\n'
    '<!-- wp:navigation-submenu {"label":"Bound submenu","type":"category","id":1,"url":"https://example.com/sub","kind":"taxonomy","metadata":{"bindings":{"url":{"source":"core/term-data","args":{"field":"link"}}}}} -->'
    '<!-- wp:navigation-link {"label":"Child","url":"https://example.org/","kind":"custom"} /-->'
    '<!-- /wp:navigation-submenu -->\n'
    '<!-- /wp:navigation -->'
)

NAV_BINDINGS = [
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Nav bound page', 'slug': 'wprs-nav-bound-page', 'status': 'publish',
      'content': NAV_BOUND_CONTENT}),
    ('GET', '/?page_id={navbound}', None),
]

# A source the active theme registers: Twenty Twenty-Five's
# twentytwentyfive/format (twentytwentyfive_format_binding) prints the
# global post's format name, and nothing for a standard post. (No wprs
# write path sets a post format yet: REST `format` refuses.)
FORMAT_BOUND_CONTENT = (
    '<!-- wp:paragraph {"metadata":{"bindings":{"content":{"source":"twentytwentyfive/format"}}},"fontSize":"small"} -->\n'
    '<p class="has-small-font-size">Stale</p>\n<!-- /wp:paragraph -->'
)

FORMAT_BINDINGS = [
    ('POST', '/?rest_route=/wp/v2/posts&_locale=user',
     {'title': 'Format bound standard', 'slug': 'wprs-format-bound-standard', 'status': 'publish',
      'content': FORMAT_BOUND_CONTENT}),
    ('GET', '/?p={formatstandard}', None),
]

# Pattern overrides: a synced pattern whose named blocks bind every
# supported attribute (`__default`), placed on a page by a core/block whose
# `content` overrides some of them. WP_Block::replace_html splices the values
# into the markup: rich text through wp_kses_post, stopping at the nested
# list's inner block; attributes through the tag processor (href with
# esc_url). `{synced}` is substituted inside the page content, whose block
# attributes are written as serialize_block_attributes() writes them.
SYNCED_CONTENT = (
    '<!-- wp:heading {"metadata":{"name":"Title","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<h2 class="wp-block-heading">Card title</h2>\n<!-- /wp:heading -->\n\n'
    '<!-- wp:paragraph {"metadata":{"name":"Intro","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<p>Card intro</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:paragraph {"metadata":{"name":"Kept","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<p>Not overridden</p>\n<!-- /wp:paragraph -->\n\n'
    '<!-- wp:list -->\n<ul class="wp-block-list"><!-- wp:list-item {"metadata":{"name":"Item","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<li>Parent item<!-- wp:list -->\n<ul class="wp-block-list"><!-- wp:list-item -->\n<li>Child item</li>\n<!-- /wp:list-item --></ul>\n<!-- /wp:list --></li>\n'
    '<!-- /wp:list-item --></ul>\n<!-- /wp:list -->\n\n'
    '<!-- wp:buttons -->\n<div class="wp-block-buttons"><!-- wp:button {"metadata":{"name":"Cta","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<div class="wp-block-button"><a class="wp-block-button__link wp-element-button" href="https://example.com/">Read more</a></div>\n'
    '<!-- /wp:button --></div>\n<!-- /wp:buttons -->'
)


def serialized_attributes(value):
    """serialize_block_attributes(): the form the REST response's
    re-serialized content.raw keeps (insert_hooked_blocks_into_rest_response)."""
    encoded = json.dumps(value, separators=(',', ':'), ensure_ascii=False)
    for raw, escaped in (('--', '\\u002d\\u002d'), ('<', '\\u003c'), ('>', '\\u003e'),
                         ('&', '\\u0026'), ('\\"', '\\u0022')):
        encoded = encoded.replace(raw, escaped)
    return encoded


OVERRIDES = {
    'Title': {'content': 'New <em>title</em>'},
    'Intro': {'content': 'Hello <b>world</b><script>alert(1)</script> &amp; more'},
    'Item': {'content': 'Overridden parent'},
    'Cta': {'text': 'Go', 'url': 'https://example.org/?a=1&b=<2>', 'linkTarget': '_blank', 'rel': 'noopener'},
}
PATTERN_OVERRIDES = [
    ('POST', '/?rest_route=/wp/v2/blocks&_locale=user',
     {'title': 'Overridable card', 'content': SYNCED_CONTENT, 'status': 'publish'}),
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Card page', 'slug': 'wprs-card-page', 'status': 'publish',
      'content': '<!-- wp:block {"ref":{synced},"content":' + serialized_attributes(OVERRIDES) + '} /-->'}),
    ('GET', '/?rest_route=/wp/v2/pages/{card}&context=edit', None),
    ('GET', '/?page_id={card}', None),
]

# Image pattern overrides: core/image binds id, url, title, alt and caption.
# url/title/alt reach the img through the tag processor (src with esc_url),
# caption through replace_rich_text into the figcaption, and a bound id makes
# render_block_core_image rewrite the mismatched wp-image-N class. The second
# image has no override, so it keeps its markup.
IMAGE_SYNCED_CONTENT = (
    '<!-- wp:image {"id":5,"sizeSlug":"large","metadata":{"name":"Photo","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<figure class="wp-block-image size-large"><img src="https://example.com/old.jpg" alt="Old alt" class="wp-image-5 extra wp-image-7"/>'
    '<figcaption class="wp-element-caption">Old caption</figcaption></figure>\n<!-- /wp:image -->\n\n'
    '<!-- wp:image {"id":9,"metadata":{"name":"Plain","bindings":{"__default":{"source":"core/pattern-overrides"}}}} -->\n'
    '<figure class="wp-block-image"><img src="https://example.com/plain.jpg" alt="" class="wp-image-9"/>'
    '<figcaption class="wp-element-caption">Plain caption</figcaption></figure>\n<!-- /wp:image -->'
)
IMAGE_OVERRIDES = {
    'Photo': {'id': 42, 'url': 'https://example.org/new.jpg?a=1&b=<2>', 'alt': 'New "alt" & more',
              'title': 'A title', 'caption': 'New <em>caption</em><script>x()</script>'},
}
IMAGE_PATTERN_OVERRIDES = [
    ('POST', '/?rest_route=/wp/v2/blocks&_locale=user',
     {'title': 'Overridable image', 'content': IMAGE_SYNCED_CONTENT, 'status': 'publish'}),
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Image page', 'slug': 'wprs-image-card-page', 'status': 'publish',
      'content': '<!-- wp:block {"ref":{syncedimage},"content":' + serialized_attributes(IMAGE_OVERRIDES) + '} /-->'}),
    ('GET', '/?page_id={imagecard}', None),
]

# block_core_image_extract_empty_figcaption_element: an empty <figcaption>
# (comments allowed) is cut when the caption attribute is empty. The span is
# measured before the <img> updates apply, so a bound id that rewrites the
# wp-image-N class shifts the cut.
IMAGE_EMPTY_CAPTION_CONTENT = (
    '<!-- wp:image {"id":3} -->\n<figure class="wp-block-image"><img src="https://example.com/a.jpg" alt="" class="wp-image-3"/>'
    '<figcaption class="wp-element-caption"></figcaption></figure>\n<!-- /wp:image -->\n\n'
    '<!-- wp:image -->\n<figure class="wp-block-image"><img src="https://example.com/b.jpg" alt=""/>'
    '<figcaption class="wp-element-caption"><!-- note --><!----></figcaption></figure>\n<!-- /wp:image -->\n\n'
    '<!-- wp:image -->\n<figure class="wp-block-image"><img src="https://example.com/c.jpg" alt=""/>'
    '<figcaption class="wp-element-caption"> </figcaption></figure>\n<!-- /wp:image -->\n\n'
    '<!-- wp:image {"caption":"Kept"} -->\n<figure class="wp-block-image"><img src="https://example.com/d.jpg" alt=""/>'
    '<figcaption class="wp-element-caption"></figcaption></figure>\n<!-- /wp:image -->\n\n'
    '<!-- wp:block {"ref":{syncedimage},"content":' + serialized_attributes(
        {'Photo': {'id': 42, 'caption': ''}, 'Plain': {'caption': ''}}) + '} /-->'
)
IMAGE_EMPTY_CAPTION = [
    ('POST', '/?rest_route=/wp/v2/blocks&_locale=user',
     {'title': 'Overridable image', 'content': IMAGE_SYNCED_CONTENT, 'status': 'publish'}),
    ('POST', '/?rest_route=/wp/v2/pages&_locale=user',
     {'title': 'Empty captions', 'slug': 'wprs-image-caption-page', 'status': 'publish',
      'content': IMAGE_EMPTY_CAPTION_CONTENT}),
    ('GET', '/?page_id={imagecaption}', None),
]

# The editors after a preferences save: the screens inline the stored
# preferences (wp_json_encode with JSON_HEX_TAG | JSON_UNESCAPED_SLASHES).
PREFERENCE_SCREENS = [
    ('PUT', '/?rest_route=/wp/v2/users/me&_locale=user', {'meta': {'persisted_preferences': dict(
        PREFERENCES, core={'note': '</script><b>&amp; a/b</b>', 'fixedToolbar': True})}}),
    ('GET', '/wp-admin/site-editor.php', None),
    ('GET', '/wp-admin/site-editor.php?p=%2Fpattern', None),
]

# The heartbeat (wp-admin/admin-ajax.php) a browser session sends from the
# post editor, the site editor and the posts list (recorded with headless
# Chrome), with `{hb}` the actor's heartbeat nonce and `{hb-old}` the one of
# the previous nonce tick. Bodies are form-encoded strings.
HB = '&interval=10&_nonce={hb}&action=heartbeat&has_focus=true'
LOCKED = '&'.join(f'data%5Bwp-check-locked-posts%5D%5B%5D=post-{i}' for i in (11, 1, 10, 9, 0)) \
    + '&data%5Bwp-check-locked-posts%5D%5B%5D=xyz'
AJAX = [
    ('heartbeat-post-lock', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1' + HB + '&screen_id=post'),
    ]),
    ('heartbeat-site-editor', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'interval=60&_nonce={hb}&action=heartbeat&screen_id=site-editor&has_focus=true'),
    ]),
    ('heartbeat-locked-posts', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', LOCKED + HB + '&screen_id=edit-post'),
    ]),
    ('post-locked:heartbeat-lock-error', 'administrator', 'post-locked', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1' + HB + '&screen_id=post'),
        ('POST', '/wp-admin/admin-ajax.php', LOCKED + HB + '&screen_id=edit-post'),
    ]),
    ('post-locked:heartbeat-own-lock', 'editor', 'post-locked', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1' + HB + '&screen_id=post'),
        ('POST', '/wp-admin/admin-ajax.php', LOCKED + HB + '&screen_id=edit-post'),
    ]),
    ('heartbeat-old-nonce', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-nonces%5D%5Bpost_id%5D=1'
         '&data%5Bwp-refresh-metabox-loader-nonces%5D%5Bpost_id%5D=1'
         '&data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1&interval=10&_nonce={hb-old}&action=heartbeat&screen_id=post'),
    ]),
    ('heartbeat-expired-nonce', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-nonces%5D%5Bpost_id%5D=1'
         '&data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1&interval=10&_nonce=0123456789&action=heartbeat&screen_id=post'),
    ]),
    ('heartbeat-no-nonce', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'interval=60&action=heartbeat&screen_id=site-editor'),
    ]),
    ('heartbeat-scalar-data', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'data=text' + HB + '&screen_id=Post%20Screen'),
    ]),
    ('heartbeat-no-action', 'administrator', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'interval=60&_nonce={hb}'),
    ]),
    ('heartbeat-post-lock', 'author', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1' + HB + '&screen_id=post'),
    ]),
    ('heartbeat-post-lock', 'editor', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1' + HB + '&screen_id=post'),
    ]),
    ('heartbeat', 'anonymous', 'site-editor', [
        ('POST', '/wp-admin/admin-ajax.php', 'data%5Bwp-refresh-post-lock%5D%5Bpost_id%5D=1&interval=60&_nonce=x&action=heartbeat&screen_id=front'),
        ('POST', '/wp-admin/admin-ajax.php', 'interval=60'),
    ]),
]


# Path placeholders resolved on the reference by slug, because fixture IDs
# differ between harness instances.
PLACEHOLDERS = {
    '{menu}': 'echo (int) get_term_by( "slug", "wprs-cap-menu", "nav_menu" )->term_id;',
    '{font}': 'echo (int) get_page_by_path( "wprs-sans", OBJECT, "wp_font_family" )->ID;',
    '{font2}': 'echo (int) get_page_by_path( "wprs-serif", OBJECT, "wp_font_family" )->ID;',
    '{patcat}': 'echo (int) ( get_term_by( "slug", "promos", "wp_pattern_category" )->term_id ?? 0 );',
    '{pattern}': 'echo (int) ( get_posts( array( "post_type" => "wp_block", "post_status" => "any", "title" => "Promo banner", "numberposts" => 1, "fields" => "ids" ) )[0] ?? get_posts( array( "post_type" => "wp_block", "post_status" => "any", "title" => "Renamed promo", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{mpost}': 'echo (int) ( get_posts( array( "post_type" => "post", "post_status" => "any", "title" => "Method post", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{mpostrev}': 'echo (int) ( get_posts( array( "post_type" => "revision", "post_status" => "inherit", "post_parent" => get_posts( array( "post_type" => "post", "post_status" => "any", "title" => "Method post", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, "orderby" => "ID", "order" => "DESC", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{mpage}': 'echo (int) ( get_posts( array( "post_type" => "page", "post_status" => "any", "title" => "Method page", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{mpagerev}': 'echo (int) ( get_posts( array( "post_type" => "revision", "post_status" => "inherit", "post_parent" => get_posts( array( "post_type" => "page", "post_status" => "any", "title" => "Method page", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, "orderby" => "ID", "order" => "DESC", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{tplauto}': 'echo (int) ( wp_get_post_autosave( get_posts( array( "post_type" => "wp_template", "name" => "wprs-method", "post_status" => "any", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, 0 )->ID ?? 0 );',
    '{partauto}': 'echo (int) ( wp_get_post_autosave( get_posts( array( "post_type" => "wp_template_part", "name" => "wprs-part", "post_status" => "any", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, 0 )->ID ?? 0 );',
    '{tplrev}': 'echo (int) ( get_posts( array( "post_type" => "revision", "post_status" => "inherit", "post_parent" => get_posts( array( "post_type" => "wp_template", "name" => "wprs-method", "post_status" => "any", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, "orderby" => "ID", "order" => "DESC", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{partrev}': 'echo (int) ( get_posts( array( "post_type" => "revision", "post_status" => "inherit", "post_parent" => get_posts( array( "post_type" => "wp_template_part", "name" => "wprs-part", "post_status" => "any", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, "orderby" => "ID", "order" => "DESC", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{navnew}': 'echo (int) ( get_posts( array( "post_type" => "wp_navigation", "post_status" => "any", "title" => "Method nav", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{navrev}': 'echo (int) ( get_posts( array( "post_type" => "revision", "post_status" => "inherit", "post_parent" => get_posts( array( "post_type" => "wp_navigation", "post_status" => "any", "title" => "Method nav", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, "orderby" => "ID", "order" => "DESC", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{navauto}': 'echo (int) ( wp_get_post_autosave( get_posts( array( "post_type" => "wp_navigation", "post_status" => "any", "title" => "Method nav", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, 0 )->ID ?? 0 );',
    '{blknew}': 'echo (int) ( get_posts( array( "post_type" => "wp_block", "post_status" => "any", "title" => "Method block", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{blkrev}': 'echo (int) ( get_posts( array( "post_type" => "revision", "post_status" => "inherit", "post_parent" => get_posts( array( "post_type" => "wp_block", "post_status" => "any", "title" => "Method block", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, "orderby" => "ID", "order" => "DESC", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{blkauto}': 'echo (int) ( wp_get_post_autosave( get_posts( array( "post_type" => "wp_block", "post_status" => "any", "title" => "Method block", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0, 0 )->ID ?? 0 );',
    '{gsrev}': 'echo (int) ( get_posts( array( "post_type" => "revision", "post_status" => "inherit", "post_parent" => WP_Theme_JSON_Resolver::get_user_global_styles_post_id(), "orderby" => "ID", "order" => "DESC", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{font3}': 'echo (int) get_page_by_path( "wprs-mono", OBJECT, "wp_font_family" )->ID;',
    '{bound}': 'echo (int) ( get_page_by_path( "wprs-bound-page", OBJECT, "page" )->ID ?? 0 );',
    '{card}': 'echo (int) ( get_page_by_path( "wprs-card-page", OBJECT, "page" )->ID ?? 0 );',
    '{databound}': 'echo (int) ( get_page_by_path( "wprs-data-bound-page", OBJECT, "page" )->ID ?? 0 );',
    '{metabound}': 'echo (int) ( get_page_by_path( "wprs-meta-bound-page", OBJECT, "page" )->ID ?? 0 );',
    '{termbound}': 'echo (int) ( get_page_by_path( "wprs-term-bound-page", OBJECT, "page" )->ID ?? 0 );',
    '{navbound}': 'echo (int) ( get_page_by_path( "wprs-nav-bound-page", OBJECT, "page" )->ID ?? 0 );',
    '{imagecard}': 'echo (int) ( get_page_by_path( "wprs-image-card-page", OBJECT, "page" )->ID ?? 0 );',
    '{imagecaption}': 'echo (int) ( get_page_by_path( "wprs-image-caption-page", OBJECT, "page" )->ID ?? 0 );',
    '{formatstandard}': 'echo (int) ( get_page_by_path( "wprs-format-bound-standard", OBJECT, "post" )->ID ?? 0 );',
    '{face}': 'echo (int) get_posts( array( "post_type" => "wp_font_face", "post_parent" => get_page_by_path( "wprs-sans", OBJECT, "wp_font_family" )->ID, "orderby" => "ID", "order" => "ASC", "numberposts" => 1, "fields" => "ids" ) )[0];',
}

# Placeholders substituted anywhere in a step's body (a block reference
# inside post content), resolved on the reference like PLACEHOLDERS.
INLINE_PLACEHOLDERS = {
    '{synced}': 'echo (int) ( get_posts( array( "post_type" => "wp_block", "post_status" => "any", "title" => "Overridable card", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
    '{syncedimage}': 'echo (int) ( get_posts( array( "post_type" => "wp_block", "post_status" => "any", "title" => "Overridable image", "numberposts" => 1, "fields" => "ids" ) )[0] ?? 0 );',
}


def resolve_placeholders(native, step_path, step_body):
    """Resolve every placeholder a step uses on the reference in one WP-CLI
    eval. Steps run in order and may create what a later step names, so the
    lookup happens per step, just before it is sent."""
    text_body = json.dumps(step_body) if step_body is not None and not isinstance(step_body, Form) else ''
    wanted = [name for name in PLACEHOLDERS if name in step_path or f'"{name}"' in text_body]
    wanted += [name for name in INLINE_PLACEHOLDERS if name in text_body]
    if not wanted:
        return {}
    php = '$wprs_values = array();'
    for name in wanted:
        code = PLACEHOLDERS.get(name) or INLINE_PLACEHOLDERS[name]
        php += f' ob_start(); {code} $wprs_values[{json.dumps(name)}] = ob_get_clean();'
    return json.loads(native.wp('eval', php + ' echo json_encode( $wprs_values );'))


def ajax_fetch(fetch, base, path, user, body):
    """A browser's form POST to admin-ajax.php with the wp-admin cookies."""
    headers = {'Content-Type': 'application/x-www-form-urlencoded; charset=UTF-8'}
    if user.get('admin_cookie'):
        headers['Cookie'] = user['admin_cookie']
    return fetch(base, path, headers, 'POST', body.encode())


def form_fetch(fetch, base, path, user, method, fields, root):
    """A FormData request: multipart/form-data with the REST cookie and nonce."""
    boundary = '----wprsFontLibrary7MA4YWxkTrZu0gW'
    headers = {'Content-Type': f'multipart/form-data; boundary={boundary}'}
    if user['cookie']:
        headers['Cookie'] = user['cookie']
        headers['X-WP-Nonce'] = user['nonce']
    body = b''
    for name, value in fields.items():
        if isinstance(value, tuple):
            filename, content, mime = value
            if isinstance(content, str):
                content = (root / content).read_bytes()
            body += (f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"; filename="{filename}"\r\n'
                     f'Content-Type: {mime}\r\n\r\n').encode() + content + b'\r\n'
        else:
            body += f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n{value}\r\n'.encode()
    return fetch(base, path, headers, method, body + f'--{boundary}--\r\n'.encode())


def bodiless(response):
    """A HEAD response's empty body, as JSON `null` for the comparator (an
    unexpected body on either side still differs)."""
    return dict(response, body='null') if response['body'] == '' else response


def font_files(path):
    """The fonts directory's files: name and size."""
    if not path.is_dir():
        return {}
    return {entry.name: entry.stat().st_size for entry in path.iterdir() if entry.is_file()}


def site_editor_requests():
    out = []
    for name, role, state, steps in AJAX:
        out.append((f'{role}:{name}', role, 'STEPS', '', steps, state))
    for name, query in SCREENS:
        out.append((f'administrator:screen-{name}', 'administrator', 'GET', '/wp-admin/site-editor.php' + query, None, 'site-editor'))
    out.append(('administrator:fresh-theme:screen-root', 'administrator', 'GET', '/wp-admin/site-editor.php', None, 'fresh-theme'))
    for role in ['editor', 'author', 'subscriber']:
        out.append((f'{role}:screen-root', role, 'GET', '/wp-admin/site-editor.php', None, 'site-editor'))
    for name, route in READS:
        out.append((f'administrator:{name}', 'administrator', 'GET', '/?rest_route=' + route, None, 'site-editor'))
    for name, route in MENU_READS:
        out.append((f'administrator:{name}', 'administrator', 'GET', '/?rest_route=' + route, None, 'site-editor'))
        out.append((f'administrator:menu-options:{name}', 'administrator', 'GET', '/?rest_route=' + route, None,
                    'menu-options'))
    for name, route in FONT_READS:
        out.append((f'administrator:fonts:{name}', 'administrator', 'GET', '/?rest_route=' + route, None, 'fonts'))
    for role in ['editor', 'author', 'subscriber', 'anonymous']:
        out.append((f'{role}:fonts:font-library', role, 'GET', '/?rest_route=' + FONT_READS[0][1], None, 'fonts'))
        out.append((f'{role}:fonts:font-family', role, 'GET', '/?rest_route=/wp/v2/font-families/{font}', None, 'fonts'))
        out.append((f'{role}:fonts:font-face', role, 'GET', '/?rest_route=' + FONT_READS[14][1], None, 'fonts'))
        out.append((f'{role}:fonts:font-collections', role, 'GET', '/?rest_route=/wp/v2/font-collections', None, 'fonts'))
    for role in ['editor', 'author', 'contributor', 'subscriber', 'anonymous']:
        out.append((f'{role}:menus', role, 'GET', '/?rest_route=' + MENU_READS[0][1], None, 'site-editor'))
        out.append((f'{role}:menu', role, 'GET', '/?rest_route=/wp/v2/menus/{menu}', None, 'site-editor'))
        out.append((f'{role}:menus-edit', role, 'GET', '/?rest_route=/wp/v2/menus&context=edit', None, 'site-editor'))
    for role in ['editor', 'author', 'subscriber']:
        out.append((f'{role}:theme-editors', role, 'GET', '/?rest_route=/wp/v2/users&context=view&per_page=100&_fields=id%2Cname%2Cavatar_urls&capabilities%5B0%5D=edit_theme_options', None, 'site-editor'))
        out.append((f'{role}:users', role, 'GET', '/?rest_route=/wp/v2/users&per_page=100', None, 'site-editor'))
    for role in ['author', 'subscriber', 'anonymous']:
        out.append((f'{role}:view-config-page', role, 'GET', '/?rest_route=/wp/v2/view-config&kind=postType&name=page', None, 'site-editor'))
        out.append((f'{role}:view-config-root', role, 'GET', '/?rest_route=/wp/v2/view-config&kind=root&name=site', None, 'site-editor'))
    for role in ['editor', 'author', 'contributor', 'anonymous']:
        out.append((f'{role}:templates', role, 'GET', '/?rest_route=/wp/v2/templates&context=edit&per_page=-1', None, 'site-editor'))
        out.append((f'{role}:navigation', role, 'GET', '/?rest_route=/wp/v2/navigation&context=edit', None, 'site-editor'))
    out.append(('administrator:no-navigation:navigation-fallback', 'administrator', 'GET',
                '/?rest_route=/wp-block-editor/v1/navigation-fallback&_embed=true', None, 'no-navigation'))
    # The front end creates the fallback menu when none is published.
    out.append(('anonymous:no-navigation:front-page', 'anonymous', 'GET', '/', None, 'no-navigation'))
    for name, route in OPTIONS:
        state = 'fonts' if name.startswith('font') else 'site-editor'
        out.append((f'administrator:options-{name}', 'administrator', 'OPTIONS', '/?rest_route=' + route, None, state))
    for role in ['author', 'subscriber']:
        out.append((f'{role}:options-font-families', role, 'OPTIONS', '/?rest_route=/wp/v2/font-families', None, 'fonts'))
        out.append((f'{role}:options-menus', role, 'OPTIONS', '/?rest_route=/wp/v2/menus', None, 'site-editor'))
        out.append((f'{role}:options-block-directory-search', role, 'OPTIONS', '/?rest_route=/wp/v2/block-directory/search', None, 'site-editor'))
    out.append(('administrator:user-item-edit', 'administrator', 'GET', '/?rest_route=/wp/v2/users/1&context=edit', None, 'site-editor'))
    out.append(('editor:user-item-edit-denied', 'editor', 'GET', '/?rest_route=/wp/v2/users/1&context=edit', None, 'site-editor'))
    out.append(('editor:template-autosave-denied', 'editor', 'POST', '/?rest_route=/wp/v2/templates/twentytwentyfive//home/autosaves',
                {'content': '<p>Denied</p>'}, 'site-editor'))
    for name, steps in SAVES + METHOD_SAVES:
        out.append((f'administrator:{name}', 'administrator', 'STEPS', '', steps, 'site-editor'))
    out.append(('editor:save-header', 'editor', 'STEPS', '', SAVES[0][1][:1], 'site-editor'))
    out.append(('author:filter-global-styles-post', 'author', 'STEPS', '', [
        ('POST', '/?rest_route=/wp/v2/posts', {
            'title': 'GS Filter',
            'status': 'publish',
            'content': json.dumps({
                'version': 3,
                'isGlobalStylesUserThemeJSON': True,
                'styles': {
                    'color': {'text': '#112233', 'background': 'expression(alert(1))'},
                    'css': 'body { color: red; }',
                    'elements': {'link': {'color': {'text': '#0055aa'}, ':hover': {'color': {'text': 'expression(1)'}}}},
                },
                'settings': {
                    'color': {
                        'custom': True,
                        'palette': {'custom': [
                            {'slug': 'brand', 'name': 'Brand', 'color': '#123456'},
                            {'slug': 'bad<slug', 'name': 'Bad', 'color': '#123456'},
                            {'slug': 'evil-css', 'name': 'Evil', 'color': 'expression(1)'},
                        ]},
                    },
                    'layout': {'contentSize': '645px', 'wideSize': 'expression(1)'},
                },
            }),
        }),
    ], 'site-editor'))
    for role in ['administrator', 'editor', 'author']:
        out.append((f'{role}:preferences', role, 'STEPS', '', PREFERENCE_SAVES, 'site-editor'))
        out.append((f'{role}:patterns', role, 'STEPS', '', PATTERN_SAVES, 'site-editor'))
    out.append(('administrator:preferences-screens', 'administrator', 'STEPS', '', PREFERENCE_SCREENS, 'site-editor'))
    out.append(('administrator:block-bindings', 'administrator', 'STEPS', '', BINDINGS, 'site-editor'))
    out.append(('administrator:pattern-overrides', 'administrator', 'STEPS', '', PATTERN_OVERRIDES, 'site-editor'))
    out.append(('administrator:post-data-bindings', 'administrator', 'STEPS', '', DATA_BINDINGS, 'site-editor'))
    out.append(('administrator:post-meta-bindings', 'administrator', 'STEPS', '', META_BINDINGS, 'site-editor'))
    out.append(('administrator:term-data-bindings', 'administrator', 'STEPS', '', TERM_BINDINGS, 'site-editor'))
    out.append(('administrator:navigation-bindings', 'administrator', 'STEPS', '', NAV_BINDINGS, 'site-editor'))
    out.append(('administrator:format-bindings', 'administrator', 'STEPS', '', FORMAT_BINDINGS, 'site-editor'))
    out.append(('administrator:image-pattern-overrides', 'administrator', 'STEPS', '', IMAGE_PATTERN_OVERRIDES, 'site-editor'))
    out.append(('administrator:image-empty-caption', 'administrator', 'STEPS', '', IMAGE_EMPTY_CAPTION, 'site-editor'))
    # HEAD requests (the Patterns screen's counts): the GET handler, no body.
    for name, route in [('blocks', '/wp/v2/blocks&per_page=1&_locale=user'), ('templates', '/wp/v2/templates'),
                        ('pages', '/wp/v2/pages&per_page=2&page=2'), ('missing-route', '/wp/v2/nowhere'),
                        ('post-only-route', '/wp/v2/media/1/sideload')]:
        out.append((f'administrator:head-{name}', 'administrator', 'HEAD', '/?rest_route=' + route, None, 'site-editor'))
    for name, route in [('styles', '/wp/v2/global-styles/{gs}&context=edit'), ('styles-view', '/wp/v2/global-styles/{gs}')]:
        out.append((f'administrator:private-styles:{name}', 'administrator', 'GET', '/?rest_route=' + route, None,
                    'private-styles'))
    # User global styles saved with an older schema (WP_Theme_JSON_Schema).
    for state in ['v1-styles', 'unversioned-styles', 'spacing-scale-styles', 'spacing-scale-string-styles', 'preset-names-styles', 'unsafe-css-styles']:
        out.append((f'administrator:{state}:styles', 'administrator', 'GET',
                    '/?rest_route=/wp/v2/global-styles/{gs}&context=edit', None, state))
        out.append((f'anonymous:{state}:front-page', 'anonymous', 'GET', '/', None, state))
    out.append(('administrator:other-theme-template:template', 'administrator', 'GET',
                '/?rest_route=/wp/v2/templates/twentytwentyfour//home&context=edit', None, 'other-theme-template'))
    out.append(('anonymous:head-users', 'anonymous', 'HEAD', '/?rest_route=/wp/v2/users', None, 'site-editor'))
    # The editors under the other bundled block themes.
    for theme in ['twentytwentyfour', 'twentytwentythree']:
        state = f'theme-{theme}'
        for name, path in [('site-editor', '/wp-admin/site-editor.php'),
                           ('site-editor-styles', '/wp-admin/site-editor.php?p=%2Fstyles'),
                           ('site-editor-template-home',
                            f'/wp-admin/site-editor.php?p=%2Fwp_template%2F{theme}%2F%2Fhome&canvas=edit'),
                           ('block-patterns', '/?rest_route=/wp/v2/block-patterns/patterns&_locale=user'),
                           ('post-new', '/wp-admin/post-new.php'),
                           ('page-new', '/wp-admin/post-new.php?post_type=page'),
                           ('post-edit', '/wp-admin/post.php?post=1&action=edit')]:
            out.append((f'administrator:{state}:{name}', 'administrator', 'GET', path, None, state))
    for name, steps in FONT_SAVES + FONT_UPLOADS + FONT_METHODS:
        out.append((f'administrator:fonts:{name}', 'administrator', 'STEPS', '', steps, 'fonts'))
    for role in ['editor', 'author', 'anonymous']:
        out.append((f'{role}:fonts:font-writes', role, 'STEPS', '', FONT_DENIED, 'fonts'))
    return out


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and not selected.startswith(PREFIX):
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'site-editor-fixture-checkpoint.json'
    prepared = local / 'site-editor-prepared-checkpoint.json'
    # Every write case starts from the same post-setup state (each restores
    # it), so it is saved once; each case restores a private copy because
    # rest-write-state.php deletes the checkpoint it restores.
    setup_state = local / 'site-editor-setup-checkpoint.json'
    payload = local / 'site-editor-contract-private.json'
    admin_payload = local / 'site-editor-admin-private.json'
    state_file = local / 'site-editor-state-check.json'
    compared = local / 'site-editor-compare-check.json'
    styles_id = local / 'site-editor-styles-id.txt'
    base = f'http://127.0.0.1:{port}'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    state_php = str(root / 'harness/php/site-editor-check.php')
    snapshot_php = str(root / 'harness/php/snapshot.php')

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state_file))
        return json.loads(state_file.read_text())

    def then_transfer(script, *args, compare=False, transfer=True):
        # One WP-CLI process for the state comparison (when asked), a script
        # and the fixture transfer after it (harness/php/chain.php): WordPress
        # boots less per write case. The comparison is written to `compared`,
        # the transfer to `state_file`. Without the transfer it returns None.
        steps = [[script, *args]]
        if transfer:
            steps.append([snapshot_php, 'transfer', state_file])
        if compare:
            compared.unlink(missing_ok=True)
            steps.insert(0, [snapshot_php, 'compare', compared])
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))
        return json.loads(state_file.read_text()) if transfer else None

    for stale in (pristine, prepared, setup_state, payload, admin_payload):
        stale.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    results = []
    server = None
    try:
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({}, output)
        native.wp('eval-file', str(root / 'harness/php/editor-check.php'), 'setup', str(payload))
        data = json.loads(payload.read_text())
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        admin = json.loads(admin_payload.read_text())
        for role, user in admin['users'].items():
            data['users'][role]['admin_cookie'] = user['cookie']
        data['users']['anonymous']['admin_cookie'] = ''
        nonces = json.loads(native.wp('eval-file', state_php, 'nonces'))
        for role, user in data['users'].items():
            user['heartbeat'] = nonces.get(role, {'current': '', 'previous': ''})
        if not snapshot('transfer')['passed']:
            raise RuntimeError('Site editor fixture transfer differs')
        native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
        with (local / 'site-editor-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                       env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Site editor target exited; inspect site-editor-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Site editor target did not become ready')
            origins = {'reference': instance.reference_base(), 'wprs': base}
            reference_fonts_dir = None
            # A selection ending in `*` runs every case with that prefix.
            chosen = [request for request in requests(data)
                      if selected in (None, PREFIX, PREFIX + request[0]) or (
                          selected.endswith('*') and (PREFIX + request[0]).startswith(selected[:-1]))]
            for index, (name, role, method, path, body, state) in enumerate(chosen):
                case_id = PREFIX + name
                # When the next case sets a state, its state script runs on
                # the restored reference and transfers both databases, so this
                # case's restore skips its own transfer (and its check: the
                # next transfer's check covers the restored state).
                next_state = index + 1 < len(chosen) and bool(chosen[index + 1][5])
                user = data['users'][role]
                # Reads without a state compare responses only; screens,
                # writes and states also compare the database state.
                write = bool(state) or method != 'GET' or path.startswith('/wp-admin/')
                diffs = []
                responses = None
                if not write:
                    responses = {side: fetch_as(fetch, origins[side], path, user, method, body) for side in origins}
                    diffs = differences(*(normalized(align_post_lock(responses)[side]) for side in ('reference', 'wprs')))
                else:
                    fd = os.open(prepared, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
                    with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
                        shutil.copyfileobj(source, output)
                    restored = None
                    try:
                        if state == 'fonts':
                            # Uploaded font files: both sides start without any.
                            # The reference's font directory follows its
                            # upload settings, which no case changes: read it
                            # once per suite.
                            if reference_fonts_dir is None:
                                reference_fonts_dir = Path(native.wp('eval', 'echo wp_get_font_dir()["basedir"];'))
                            fonts_dirs = {'reference': reference_fonts_dir,
                                          'wprs': root / 'wp-content/uploads/fonts'}
                            for fonts_dir in fonts_dirs.values():
                                shutil.rmtree(fonts_dir, ignore_errors=True)
                        if state and state.startswith('theme-'):
                            # switch_theme() leaves theme_switched set; a
                            # separate boot's init (check_theme_switched)
                            # settles it before the transfer, so this state
                            # is not chained.
                            native.wp('eval-file', state_php, 'state', state)
                            if not snapshot('transfer')['passed']:
                                raise RuntimeError('Site editor state transfer differs')
                        elif state in ('site-editor', 'private-styles', 'v1-styles', 'unversioned-styles',
                                       'spacing-scale-styles', 'spacing-scale-string-styles', 'preset-names-styles', 'unsafe-css-styles'):
                            # The state script writes the user global styles
                            # post's ID (`{gs}`; private in private-styles)
                            # in the same WP-CLI process.
                            styles_id.unlink(missing_ok=True)
                            if not then_transfer(state_php, 'state', state, styles_id)['passed']:
                                raise RuntimeError('Site editor state transfer differs')
                        elif state:
                            if not then_transfer(state_php, 'state', state)['passed']:
                                raise RuntimeError('Site editor state transfer differs')
                        styles = styles_id.read_text() if state in ('site-editor', 'private-styles', 'v1-styles', 'unversioned-styles',
                                                                    'spacing-scale-styles', 'spacing-scale-string-styles', 'preset-names-styles', 'unsafe-css-styles') else ''
                        steps = body if method == 'STEPS' else [(method, path, body)]
                        for step_method, step_path, step_body in steps:
                            step_path = step_path.replace('{gs}', styles)
                            values = resolve_placeholders(native, step_path, step_body)
                            for placeholder in PLACEHOLDERS:
                                if placeholder in step_path:
                                    step_path = step_path.replace(placeholder, values[placeholder])
                            if step_body is not None and not isinstance(step_body, Form):
                                text_body = json.dumps(step_body).replace('"{gs}"', styles or '0')
                                for placeholder in PLACEHOLDERS:
                                    if f'"{placeholder}"' in text_body:
                                        text_body = text_body.replace(f'"{placeholder}"', str(int(values[placeholder])))
                                for placeholder in INLINE_PLACEHOLDERS:
                                    if placeholder in text_body:
                                        text_body = text_body.replace(placeholder, str(int(values[placeholder])))
                                step_body = json.loads(text_body)
                            # The front end is read logged out.
                            actor = user if step_path.startswith(('/?rest_route=', '/wp-admin/')) \
                                else data['users']['anonymous']
                            # Screens and writes stamp the current time: both
                            # sides read the same second (harness/fixed_clock.py).
                            # A front-end or REST GET writes nothing dated and
                            # may share the previous step's second.
                            fixed_clock.step(distinct=step_method != 'GET' or step_path.startswith('/wp-admin/'))
                            with ThreadPoolExecutor(2) as pool:
                                if isinstance(step_body, Form):
                                    futures = {side: pool.submit(form_fetch, fetch, origins[side], step_path,
                                                                 actor, step_method, step_body, root)
                                               for side in origins}
                                elif isinstance(step_body, str):
                                    form = step_body.replace('{hb}', actor['heartbeat']['current']) \
                                        .replace('{hb-old}', actor['heartbeat']['previous'])
                                    futures = {side: pool.submit(ajax_fetch, fetch, origins[side], step_path,
                                                                 actor, form)
                                               for side in origins}
                                else:
                                    futures = {side: pool.submit(fetch_as, fetch, origins[side], step_path, actor,
                                                                 step_method, step_body)
                                               for side in origins}
                                responses = {side: future.result() for side, future in futures.items()}
                            if step_method == 'HEAD':
                                responses = {side: bodiless(r) for side, r in responses.items()}
                            found = differences(*(normalized(align_post_lock(responses)[side]) for side in ('reference', 'wprs')))
                            if state == 'fonts':
                                files = {side: font_files(path) for side, path in fonts_dirs.items()}
                                if files['reference'] != files['wprs']:
                                    found.append({'field': 'font-files', 'reference': files['reference'],
                                                  'wprs': files['wprs']})
                            if method == 'STEPS':
                                found = [dict(d, step=f'{step_method} {step_path}') for d in found]
                            diffs += found
                        align_edit_locks(native)
                        restored = then_transfer(checkpoint_php, 'restore', prepared, compare=True,
                                                 transfer=not next_state) or {'passed': True}
                        after = json.loads(compared.read_text())
                        if not after['passed']:
                            diffs.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
                        if state == 'fonts':
                            for fonts_dir in fonts_dirs.values():
                                shutil.rmtree(fonts_dir, ignore_errors=True)
                        if restored is None:
                            restored = then_transfer(checkpoint_php, 'restore', prepared)
                        prepared.unlink(missing_ok=True)
                        if not restored['passed']:
                            raise RuntimeError('Site editor state restore differs')
                results.append({'id': case_id, 'kind': 'site-editor', 'path': path, 'passed': not diffs,
                                'differences': diffs, 'reference_status': responses['reference']['status'],
                                'wprs_status': responses['wprs']['status'],
                                **({'method': method} if method != 'GET' else {}),
                                **({'state': state} if state else {})})
    finally:
        if server is not None:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
        try:
            native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
            snapshot('transfer')
        finally:
            payload.unlink(missing_ok=True)
            admin_payload.unlink(missing_ok=True)
            prepared.unlink(missing_ok=True)
            compared.unlink(missing_ok=True)
            styles_id.unlink(missing_ok=True)
            setup_state.unlink(missing_ok=True)
    return results


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case site-editor:<name>')
