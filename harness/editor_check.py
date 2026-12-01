"""Block editor REST requests (the paths edit-form-blocks.php and
site-editor.php preload, and the reads and saves the editor scripts make),
compared PHP-vs-Rust response by response for each role.

The setup adds autosaves, a revision and the active theme's user global
styles post to the reference, transfers it, and restores both afterwards.
Each write starts from the same transferred state and is also compared by
database state, then the state is restored.
"""
from concurrent.futures import ThreadPoolExecutor
import json
import os
import subprocess
import re
import time

import fixed_clock
import instance
import mail_capture
from compare import differences, normalized


POST_LOCK = re.compile(r'"activePostLock":"(\d+):(\d+)"')


def align_post_lock(responses):
    """Live-clock contract (NORMALISE.md): the editor settings embed
    wp_set_post_lock()'s "time:user" stamp. Both sides start on the same
    second boundary, but a slow response can land one second later. When
    both bodies carry exactly one lock for the same user, at most two
    seconds apart, the wprs stamp is aligned to the reference; anything
    else stays exact."""
    ref, rs = (POST_LOCK.findall(responses[side].get('body') or '') for side in ('reference', 'wprs'))
    if len(ref) != 1 or len(rs) != 1 or ref[0][1] != rs[0][1] or abs(int(ref[0][0]) - int(rs[0][0])) > 2:
        return responses
    body = POST_LOCK.sub(f'"activePostLock":"{ref[0][0]}:{ref[0][1]}"', responses['wprs']['body'])
    return dict(responses, wprs=dict(responses['wprs'], body=body))

LIGHTBOX_ID = re.compile(r'(?:data-wp-key="|imageId(?:"|&quot;):(?:"|&quot;))([0-9a-f]{13})(?![0-9a-f])')


def mask_lightbox_ids(responses):
    """Image lightbox ids (NORMALISE.md): block_core_image_render_lightbox
    names each image with uniqid(), a microsecond wall-clock value. In a
    body that renders a lightbox, each such id (found in data-wp-key or the
    imageId context) is renamed by order of first appearance on both sides,
    everywhere it occurs (the context, the key and the state metadata)."""
    out = dict(responses)
    for side in ('reference', 'wprs'):
        body = responses[side].get('body') or ''
        if 'wp-lightbox-container' not in body:
            continue
        ids = []
        for found in LIGHTBOX_ID.findall(body):
            if found not in ids:
                ids.append(found)
        for index, found in enumerate(ids):
            body = body.replace(found, f'<uniqid-{index}>')
        out[side] = dict(responses[side], body=body)
    return out


PREFIX = 'editor:'


def align_edit_locks(native):
    """The `_edit_lock` rows ("time:user") a screen or flow wrote: when both
    databases hold exactly one lock per post, for the same user, with times at
    most two seconds apart, the target's is set to the reference's value.
    Everything else in the state comparison stays exact (NORMALISE.md)."""
    def locks(database):
        rows = native.sql(f"SELECT post_id, meta_value FROM `{database}`.wp_postmeta WHERE meta_key = '_edit_lock' ORDER BY meta_id")
        out = {}
        for line in rows.splitlines():
            post_id, _, value = line.partition('\t')
            out.setdefault(post_id, []).append(value)
        return out
    reference, target = locks(instance.REFERENCE_DB), locks(instance.TARGET_DB)
    for post_id, values in reference.items():
        other = target.get(post_id)
        if len(values) != 1 or not other or len(other) != 1 or values == other:
            continue
        a, b = values[0].split(':'), other[0].split(':')
        if (len(a) == 2 and len(b) == 2 and a[1] == b[1] and a[0].isdigit() and b[0].isdigit()
                and abs(int(a[0]) - int(b[0])) <= 2 and post_id.isdigit()):
            native.sql(f"UPDATE `{instance.TARGET_DB}`.wp_postmeta SET meta_value = '{values[0]}' "
                       f"WHERE post_id = {int(post_id)} AND meta_key = '_edit_lock'")


def requests(data):
    """(case name, role, method, path, JSON body or None)."""
    ids = data['ids']
    published, draft, page = ids['published'], ids['draft'], ids['page']
    revision = data['revisions'][0] if data['revisions'] else 0
    out = []

    def get(name, role, path):
        out.append((name, role, 'GET', path, None))

    for role in ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']:
        get(f'{role}:post-autosaves-edit', role, f'/?rest_route=/wp/v2/posts/{published}/autosaves&context=edit')
        get(f'{role}:post-revisions', role, f'/?rest_route=/wp/v2/posts/{published}/revisions')
    get('administrator:post-autosaves-view', 'administrator', f'/?rest_route=/wp/v2/posts/{published}/autosaves')
    get('administrator:draft-autosaves-edit', 'administrator', f'/?rest_route=/wp/v2/posts/{draft}/autosaves&context=edit')
    get('administrator:page-autosaves-edit', 'administrator', f'/?rest_route=/wp/v2/pages/{page}/autosaves&context=edit')
    get('administrator:page-revisions-edit', 'administrator', f'/?rest_route=/wp/v2/pages/{page}/revisions&context=edit')
    get('administrator:post-revisions-edit', 'administrator', f'/?rest_route=/wp/v2/posts/{published}/revisions&context=edit')
    get('administrator:post-revisions-embed', 'administrator', f'/?rest_route=/wp/v2/posts/{published}/revisions&context=embed')
    get('administrator:post-revisions-fields', 'administrator', f'/?rest_route=/wp/v2/posts/{published}/revisions&_fields=id,title.raw,parent&context=edit')
    get('administrator:post-revision', 'administrator', f'/?rest_route=/wp/v2/posts/{published}/revisions/{revision}&context=edit')
    get('administrator:post-revision-mismatch', 'administrator', f'/?rest_route=/wp/v2/posts/{draft}/revisions/{revision}')
    get('administrator:post-revision-missing', 'administrator', f'/?rest_route=/wp/v2/posts/{published}/revisions/999999')
    get('administrator:page-as-post-revisions', 'administrator', f'/?rest_route=/wp/v2/posts/{page}/revisions')
    # page and per_page (the editor's revisions screen pages them).
    for name, query in [('per-page-1', '&per_page=1'), ('per-page-1-page-2', '&per_page=1&page=2'),
                        ('page-1', '&page=1'), ('page-2', '&page=2'), ('per-page-1-page-99', '&per_page=1&page=99'),
                        ('per-page-0', '&per_page=0'), ('page-0', '&page=0'),
                        ('per-page-1-fields', '&per_page=1&page=1&context=edit&_fields=id,parent')]:
        get(f'administrator:post-revisions-{name}', 'administrator',
            f'/?rest_route=/wp/v2/posts/{published}/revisions{query}')
    get('administrator:page-revisions-per-page-1-page-2', 'administrator',
        f'/?rest_route=/wp/v2/pages/{page}/revisions&per_page=1&page=2')
    get('administrator:missing-revisions', 'administrator', f'/?rest_route=/wp/v2/posts/999999/autosaves')
    get('administrator:post-autosave', 'administrator', f'/?rest_route=/wp/v2/posts/{published}/autosaves/{revision}&context=edit')
    get('administrator:third-autosave-none', 'administrator', f'/?rest_route=/wp/v2/posts/{ids["third"]}/autosaves/1')
    get('editor:post-autosave', 'editor', f'/?rest_route=/wp/v2/posts/{published}/autosaves/1')
    get('author:post-autosave', 'author', f'/?rest_route=/wp/v2/posts/{published}/autosaves/1')
    get('subscriber:post-revision', 'subscriber', f'/?rest_route=/wp/v2/posts/{published}/revisions/{revision}')
    # Revision collection parameters.
    revs = f'/?rest_route=/wp/v2/posts/{published}/revisions'
    for name, query in [
        ('per-page', '&per_page=1&_fields=id'), ('page-past', '&per_page=1&page=3'),
        ('offset-zero', '&offset=0&_fields=id'), ('offset-past', '&offset=5'),
        ('orderby-id-asc', '&orderby=id&order=asc&_fields=id'), ('orderby-slug', '&orderby=slug&_fields=id'),
        ('orderby-title', '&orderby=title&_fields=id'), ('relevance-no-search', '&orderby=relevance'),
        ('search', '&search=Harness&_fields=id'), ('search-miss', '&search=zzzz&per_page=2&page=2'),
        ('include', f'&include={revision}&_fields=id'), ('exclude', f'&exclude={revision}&_fields=id'),
        ('orderby-include', f'&orderby=include&include={revision},999&_fields=id'),
        ('orderby-include-missing', '&orderby=include'), ('per-page-invalid', '&per_page=0'),
    ]:
        get(f'administrator:post-revisions-{name}', 'administrator', revs + query)
    get('administrator:page-revisions-page-two', 'administrator', f'/?rest_route=/wp/v2/pages/{page}/revisions&page=2')
    # Global styles and the active theme (edit-form-blocks.php preloads).
    styles = data['global_styles']
    theme = '/?rest_route=/wp/v2/global-styles/themes/twentytwentyfive'
    for role in ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']:
        get(f'{role}:global-styles-theme', role, theme + '&context=view')
        get(f'{role}:global-styles-variations', role, theme + '/variations&context=view')
        get(f'{role}:global-styles-user-edit', role, f'/?rest_route=/wp/v2/global-styles/{styles}&context=edit')
        get(f'{role}:global-styles-user', role, f'/?rest_route=/wp/v2/global-styles/{styles}')
        get(f'{role}:themes-active', role, '/?rest_route=/wp/v2/themes&context=edit&status=active')
    get('administrator:global-styles-theme-fields', 'administrator', theme + '&_fields=settings.color,styles.blocks')
    get('administrator:global-styles-theme-embed', 'administrator', theme + '&context=embed')
    get('administrator:global-styles-other-theme', 'administrator', '/?rest_route=/wp/v2/global-styles/themes/twentytwentyfour')
    get('administrator:global-styles-other-variations', 'administrator', '/?rest_route=/wp/v2/global-styles/themes/twentytwentyfour/variations')
    get('administrator:global-styles-variation-titles', 'administrator', theme + '/variations&_fields=title,slug')
    get('administrator:global-styles-user-fields', 'administrator', f'/?rest_route=/wp/v2/global-styles/{styles}&_fields=title.raw,settings&context=edit')
    get('administrator:global-styles-user-embed', 'administrator', f'/?rest_route=/wp/v2/global-styles/{styles}&context=embed')
    get('administrator:global-styles-missing', 'administrator', '/?rest_route=/wp/v2/global-styles/999999')
    get('administrator:global-styles-not-styles', 'administrator', f'/?rest_route=/wp/v2/global-styles/{published}')
    get('administrator:themes-bad-status', 'administrator', '/?rest_route=/wp/v2/themes&status=bogus')
    get('author:themes-all', 'author', '/?rest_route=/wp/v2/themes')
    get('administrator:themes-all', 'administrator', '/?rest_route=/wp/v2/themes')
    get('administrator:themes-inactive', 'administrator', '/?rest_route=/wp/v2/themes&status=inactive')
    get('administrator:themes-both', 'administrator', '/?rest_route=/wp/v2/themes&status=active,inactive')
    get('administrator:themes-fields', 'administrator', '/?rest_route=/wp/v2/themes&_fields=stylesheet,status,is_block_theme')
    get('administrator:theme-active', 'administrator', '/?rest_route=/wp/v2/themes/twentytwentyfive')
    get('administrator:theme-inactive', 'administrator', '/?rest_route=/wp/v2/themes/twentytwentyfour')
    get('administrator:theme-missing', 'administrator', '/?rest_route=/wp/v2/themes/nonexistent')
    get('author:theme-active', 'author', '/?rest_route=/wp/v2/themes/twentytwentyfive')
    get('author:theme-inactive', 'author', '/?rest_route=/wp/v2/themes/twentytwentyfour')
    get('subscriber:theme-active', 'subscriber', '/?rest_route=/wp/v2/themes/twentytwentyfive')
    get('anonymous:theme-active', 'anonymous', '/?rest_route=/wp/v2/themes/twentytwentyfive')
    # Template lookups (the post's single template and the front page).
    lookup = '/?rest_route=/wp/v2/templates/lookup&slug='
    for role in ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']:
        get(f'{role}:template-lookup-single', role, lookup + 'single-post')
        get(f'{role}:template-lookup-front-page', role, lookup + 'front-page')
    for slug in ['page', 'single-post-hello-world', 'page-no-title', 'page-sample-page', 'single-page', 'index',
                 'archive', 'category-news', 'taxonomy-post_format', 'author-admin', 'date', 'search', '404', 'bogus']:
        get(f'administrator:template-lookup-{slug}', 'administrator', lookup + slug)
    # The "Add template" modal's lookups: is_custom and template_prefix.
    for name, query in [
        ('custom', 'wp-custom-template-landing&is_custom=true'),
        ('custom-1', 'wp-custom-template-landing&is_custom=1'),
        ('custom-false', 'page-sample-page&is_custom=false'),
        ('prefix-category', 'category-news&is_custom=false&template_prefix=category'),
        ('prefix-single-post', 'single-post-hello-world&template_prefix=single-post'),
        ('prefix-single-page', 'single-page-sample-page&template_prefix=single-page'),
        ('prefix-taxonomy', 'taxonomy-post_format-post-format-aside&template_prefix=taxonomy-post_format'),
        ('prefix-author', 'author-admin&template_prefix=author'),
        ('prefix-same-as-slug', 'category&template_prefix=category'),
        ('prefix-zero', 'category-news&template_prefix=0'),
        ('prefix-empty', 'category-news&template_prefix='),
        ('custom-and-prefix', 'front-page&is_custom=true&template_prefix=page'),
    ]:
        get(f'administrator:template-lookup-{name}', 'administrator', lookup + query)
    # The template-parts lookup (same controller, fallback resolved as a wp_template).
    part_lookup = '/?rest_route=/wp/v2/template-parts/lookup&slug='
    for role in ['administrator', 'editor', 'author', 'subscriber', 'anonymous']:
        get(f'{role}:part-lookup-header', role, part_lookup + 'header')
        get(f'{role}:part-lookup-missing-slug', role, '/?rest_route=/wp/v2/template-parts/lookup')
    for name, query in [
        ('footer', 'footer'),
        ('page', 'page'),
        ('bogus', 'bogus'),
        ('custom', 'wp-custom-template-landing&is_custom=true'),
        ('prefix', 'category-news&template_prefix=category'),
        ('bad-custom', 'page&is_custom=maybe'),
    ]:
        get(f'administrator:part-lookup-{name}', 'administrator', part_lookup + query)
    # The link control's searches (WP_REST_Search_Controller) for logged-in users.
    search = '/?rest_route=/wp/v2/search&_locale=user'
    for role in ['administrator', 'contributor', 'subscriber']:
        get(f'{role}:search-posts', role, search + '&search=hello&per_page=20&type=post&subtype=any')
    for name, query in [
        ('page', '&search=sample&per_page=20&type=post&subtype=page'),
        ('empty', '&per_page=20&type=post&subtype=post'),
        ('include', f'&type=post&include={published},{page}'),
        ('exclude', f'&type=post&exclude={published}'),
        ('terms', '&search=un&per_page=20&type=term&subtype=category'),
        ('formats', '&type=post-format'),
        ('page-two', '&type=post&per_page=1&page=2'),
        ('embed', '&search=hello&type=post&context=embed'),
    ]:
        get(f'administrator:search-{name}', 'administrator', search + query)
    # OPTIONS route descriptions with schemas (the preloaded ones).
    for role in ['administrator', 'author', 'contributor', 'subscriber', 'anonymous']:
        for route in ['posts', 'pages', 'media', 'blocks', 'templates', 'settings', f'global-styles/{styles}']:
            name = route.split('/')[0]
            out.append((f'{role}:options-{name}', role, 'OPTIONS', f'/?rest_route=/wp/v2/{route}', None))
    for role in ['administrator', 'subscriber', 'anonymous']:
        out.append((f'{role}:options-batch', role, 'OPTIONS', '/?rest_route=/batch/v1', None))
    out.append(('administrator:options-no-route', 'administrator', 'OPTIONS', '/?rest_route=/wp/v2/nothing-here', None))
    # The block editor screens (post-new.php, post.php?action=edit).
    for role in ['administrator', 'editor', 'author', 'contributor', 'subscriber']:
        get(f'{role}:screen-post-new', role, '/wp-admin/post-new.php')
        get(f'{role}:screen-page-new', role, '/wp-admin/post-new.php?post_type=page')
        get(f'{role}:screen-edit-published', role, f'/wp-admin/post.php?post={published}&action=edit')
        get(f'{role}:screen-edit-draft', role, f'/wp-admin/post.php?post={draft}&action=edit')
        get(f'{role}:screen-edit-page', role, f'/wp-admin/post.php?post={page}&action=edit')
    get('administrator:screen-edit-second', 'administrator', f'/wp-admin/post.php?post={ids["second"]}&action=edit')
    get('administrator:screen-edit-private', 'administrator', f'/wp-admin/post.php?post={ids["private"]}&action=edit')
    get('administrator:screen-edit-missing', 'administrator', '/wp-admin/post.php?post=999999&action=edit')
    get('administrator:screen-edit-no-id', 'administrator', '/wp-admin/post.php?action=edit')
    # The shareable revision URL: the server ignores `revision` (the block
    # editor reads it in the browser), valid, invalid or missing.
    get('administrator:screen-edit-revision', 'administrator', f'/wp-admin/post.php?post={published}&action=edit&revision={revision}')
    get('administrator:screen-edit-revision-invalid', 'administrator', f'/wp-admin/post.php?post={published}&action=edit&revision=999999')
    get('anonymous:screen-post-new', 'anonymous', '/wp-admin/post-new.php')
    # core/page-list escapes page titles with wp_kses_post() (markup and
    # ampersands), rendered in a page's content.rendered.
    out.append(('administrator:page-list-title-kses', 'administrator', 'GET',
                '/?rest_route=/wp/v2/pages&slug=page-list-host&_fields=content', None, None, None,
                [['post', 'create', '--post_type=page', '--post_status=publish',
                  '--post_title=Fish &amp; <em>chips</em> <script>x</script> & more'],
                 ['post', 'create', '--post_type=page', '--post_status=publish', '--post_title=Page list host',
                  '--post_name=page-list-host', '--post_content=<!-- wp:page-list /-->']]))
    # Force-deleting a page reparents its child pages and attachments to its
    # parent; a child of another type keeps the deleted parent (wp_delete_post).
    out.append(('administrator:force-delete-page-children', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/pages/990001&force=true', None, None, None,
                [['post', 'create', '--import_id=990001', '--post_type=page', '--post_status=publish',
                  '--post_title=Delete parent', '--post_parent=12'],
                 ['post', 'create', '--import_id=990002', '--post_type=page', '--post_status=draft',
                  '--post_title=Delete child', '--post_parent=990001'],
                 ['post', 'create', '--import_id=990003', '--post_type=attachment', '--post_status=inherit',
                  '--post_title=Delete attachment', '--post_parent=990001', '--post_mime_type=image/png'],
                 ['post', 'create', '--import_id=990004', '--post_status=draft',
                  '--post_title=Post under a page', '--post_parent=990001']]))
    out.append(('administrator:force-delete-post-attachment', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/posts/990011&force=true', None, None, None,
                [['post', 'create', '--import_id=990011', '--post_status=publish', '--post_title=Delete with media'],
                 ['post', 'create', '--import_id=990012', '--post_type=attachment', '--post_status=inherit',
                  '--post_title=Attached media', '--post_parent=990011', '--post_mime_type=image/png']]))
    # Excerpts render the allowed blocks inside wrapper blocks (group,
    # columns, column), recursively (_excerpt_render_inner_blocks).
    out.append(('administrator:excerpt-wrapper-blocks', 'administrator', 'GET',
                '/?rest_route=/wp/v2/posts&slug=excerpt-wrappers&_fields=excerpt', None, None, None,
                [['post', 'create', '--post_status=publish', '--post_title=Excerpt wrappers',
                  '--post_name=excerpt-wrappers', '--post_content=<!-- wp:group --><div class="wp-block-group"><!-- wp:paragraph --><p>Grouped intro.</p><!-- /wp:paragraph --><!-- wp:image --><figure class="wp-block-image"><img alt=""/></figure><!-- /wp:image --><!-- wp:columns --><div class="wp-block-columns"><!-- wp:column --><div class="wp-block-column"><!-- wp:heading --><h2 class="wp-block-heading">Nested heading</h2><!-- /wp:heading --></div><!-- /wp:column --></div><!-- /wp:columns --><!-- wp:paragraph {"metadata":{"blockVisibility":false}} --><p>Hidden.</p><!-- /wp:paragraph --></div><!-- /wp:group --><!-- wp:paragraph --><p>After the group.</p><!-- /wp:paragraph -->']]))
    # The block editor persists its preferences in the registered user meta
    # (PUT /wp/v2/users/me, WP_REST_Meta_Fields).
    preferences = {'meta': {'persisted_preferences': {
        'core/edit-post': {'welcomeGuide': False, 'fullscreenMode': True},
        'core': {'editorMode': 'visual'}, '_modified': '2026-11-19T18:00:00.000Z'}}}
    me = '/?rest_route=/wp/v2/users/me&_locale=user'
    for role in ['administrator', 'contributor', 'subscriber', 'anonymous']:
        out.append((f'{role}:users-me-preferences', role, 'PUT', me, preferences))
    out.append(('administrator:users-me-preferences-empty', 'administrator', 'PUT', me,
                {'meta': {'persisted_preferences': {}}}))
    # Under pretty permalinks (as wp-env runs the Gutenberg e2e suite): the
    # REST root (wpApiSettings, api-fetch) and the media settings' oEmbed
    # proxy use /wp-json/.
    for name, path in [('screen-upload', '/wp-admin/upload.php'),
                       ('screen-dashboard', '/wp-admin/index.php')]:
        out.append((f'administrator:{name}-pretty-permalinks', 'administrator', 'GET', path, None, None, None,
                    [['rewrite', 'structure', '/%postname%/']]))
    # Stored block editor preferences are printed into every admin screen
    # (wp_default_packages_inline_scripts: wp-preferences serverData).
    stored = ('{"core\\/edit-post":{"welcomeGuide":false,"fullscreenMode":true},'
              '"core":{"editorMode":"visual","inactivePanels":[],"pinnedItems":{"core\\/edit-post":{"x":true}}},'
              '"_modified":"2026-11-19T18:00:00.000Z"}')
    for name, path in [('screen-post-new', '/wp-admin/post-new.php'), ('screen-dashboard', '/wp-admin/index.php')]:
        out.append((f'administrator:{name}-stored-preferences', 'administrator', 'GET', path, None, None, None,
                    [['user', 'meta', 'update', '1', 'wp_persisted_preferences', stored, '--format=json']]))
    # Write, save a draft, publish, then read it on the front end.
    content = '<!-- wp:paragraph -->\n<p>Written in the block editor &amp; saved.</p>\n<!-- /wp:paragraph -->'
    for role in ['administrator', 'editor']:
        out.append((f'{role}:flow-draft-publish', role, 'FLOW', '/wp-admin/post-new.php', [
            ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Editor flow', 'content': content, 'status': 'draft'}),
            ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Editor flow', 'content': content, 'status': 'publish'}),
            ('GET', '/?p={id}', None),
            ('GET', '/', None),
        ]))
    # Autosaves: a draft updated in place, a published post's new
    # autosave revision, an unchanged repeat, and refusals.
    autosave = {'title': 'Autosaved title', 'content': '<!-- wp:paragraph -->\n<p>Autosaved body.</p>\n<!-- /wp:paragraph -->', 'excerpt': ''}
    for role in ['administrator', 'editor']:
        out.append((f'{role}:flow-autosave-draft', role, 'FLOW', '/wp-admin/post-new.php', [
            ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', dict(autosave, id='{id}')),
            ('GET', '/?rest_route=/wp/v2/posts/{id}/autosaves&context=edit', None),
        ]))
    out.append(('administrator:autosave-published', 'administrator', 'POST',
                f'/?rest_route=/wp/v2/posts/{ids["second"]}/autosaves', dict(autosave, id=ids['second'])))
    out.append(('editor:autosave-others-published', 'editor', 'POST',
                f'/?rest_route=/wp/v2/posts/{ids["second"]}/autosaves', dict(autosave, id=ids['second'])))
    out.append(('contributor:autosave-denied', 'contributor', 'POST',
                f'/?rest_route=/wp/v2/posts/{ids["second"]}/autosaves', dict(autosave, id=ids['second'])))
    # Autosaves with the revisioned footnotes meta (the editor sends it): a
    # new autosave carries it, a repeat with equal meta is unchanged, a
    # meta-only change overwrites the autosave; a draft ignores it.
    notes = '[{"content":"Note","id":"n1"}]'
    out.append(('administrator:flow-autosave-meta', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Meta flow', 'content': 'Body', 'status': 'publish'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', dict(autosave, id='{id}', meta={'footnotes': notes})),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', dict(autosave, id='{id}', meta={'footnotes': notes})),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', dict(autosave, id='{id}', meta={'footnotes': ''})),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', {'id': '{id}', 'title': 'Meta flow', 'meta': {'footnotes': notes}}),
        ('GET', '/?rest_route=/wp/v2/posts/{id}/autosaves&context=edit', None),
    ]))
    out.append(('administrator:flow-autosave-draft-meta', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', dict(autosave, id='{id}', meta={'footnotes': notes})),
        ('GET', '/?rest_route=/wp/v2/posts/{id}&context=edit', None),
    ]))
    out.append(('administrator:autosave-missing', 'administrator', 'POST',
                '/?rest_route=/wp/v2/posts/999999/autosaves', dict(autosave, id=999999)))
    # core/accordion and core/accordion-item: render callbacks and the
    # Interactivity API directives processed at the root block (REST
    # content.rendered).
    def accordion_item(title, body, open_attr=''):
        return ('<!-- wp:accordion-item' + open_attr + ' -->\n<div class="wp-block-accordion-item">'
                '<!-- wp:accordion-heading -->\n<h3 class="wp-block-accordion-heading has-icon has-icon-right">'
                '<button type="button" class="wp-block-accordion-heading__toggle"><span class="wp-block-accordion-heading__toggle-title">'
                + title + '</span><span class="wp-block-accordion-heading__toggle-icon" aria-hidden="true">+</span></button></h3>\n'
                '<!-- /wp:accordion-heading -->\n\n<!-- wp:accordion-panel -->\n<div role="region" class="wp-block-accordion-panel">'
                + body + '</div>\n<!-- /wp:accordion-panel --></div>\n<!-- /wp:accordion-item -->')
    image = '<!-- wp:image -->\n<figure class="wp-block-image"><img src="https://example.com/a.png" alt=""/></figure>\n<!-- /wp:image -->'
    paragraph = '<!-- wp:paragraph -->\n<p>Panel</p>\n<!-- /wp:paragraph -->'
    accordion = ('<!-- wp:accordion {"autoclose":true} -->\n<div role="group" class="wp-block-accordion">'
                 + accordion_item('First', paragraph, ' {"openByDefault":true}')
                 + accordion_item('Second', image) + '</div>\n<!-- /wp:accordion -->\n\n'
                 '<!-- wp:accordion -->\n<div role="group" class="wp-block-accordion">'
                 + accordion_item('Third', paragraph) + '</div>\n<!-- /wp:accordion -->')
    out.append(('administrator:flow-accordion', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Accordion', 'content': accordion, 'status': 'draft'}),
        ('GET', '/?rest_route=/wp/v2/posts/{id}&context=edit', None),
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'status': 'publish'}),
        # The page: view modules in enqueue order and the interactivity data.
        ('GET', '/?p={id}', None),
    ]))
    # Fit text: the script module in the head and its directives, alone and
    # inside an interactive root (core/accordion) that processes them.
    fit = ('<!-- wp:paragraph {"fitText":true} -->\n<p class="has-fit-text">Fit me</p>\n<!-- /wp:paragraph -->\n\n'
           '<!-- wp:heading {"fitText":true,"style":{"typography":{"fontSize":"3rem"}}} -->\n'
           '<h2 class="wp-block-heading has-fit-text" style="font-size:3rem">Heading</h2>\n<!-- /wp:heading -->\n\n'
           '<!-- wp:accordion -->\n<div role="group" class="wp-block-accordion">'
           + accordion_item('Fit', '<!-- wp:paragraph {"fitText":true} -->\n<p class="has-fit-text">Inside</p>\n<!-- /wp:paragraph -->')
           + '</div>\n<!-- /wp:accordion -->')
    out.append(('administrator:flow-fit-text', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Fit', 'content': fit, 'status': 'publish'}),
        ('GET', '/?p={id}', None),
    ]))
    # Image lightbox (enabled, unlinked): the lightbox markup, its config and
    # state data and the footer overlay; a linked image and a disabled one
    # after it keep their plain markup.
    lightbox = ('<!-- wp:image {"lightbox":{"enabled":true},"className":"is-style-rounded"} -->\n'
                '<figure class="wp-block-image is-style-rounded" style="margin-top:1em"><img src="https://example.com/a.png" alt="An &quot;alt&quot;" class="extra" style="border-radius:4px"/>'
                '<figcaption class="wp-element-caption">Caption</figcaption></figure>\n<!-- /wp:image -->\n\n'
                '<!-- wp:image {"lightbox":{"enabled":true}} -->\n<figure class="wp-block-image"><img src="https://example.com/b.png"/></figure>\n<!-- /wp:image -->\n\n'
                '<!-- wp:image {"lightbox":{"enabled":false}} -->\n<figure class="wp-block-image"><img src="https://example.com/c.png" alt=""/></figure>\n<!-- /wp:image -->')
    out.append(('administrator:flow-image-lightbox', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Lightbox', 'content': lightbox, 'status': 'publish'}),
        ('GET', '/?p={id}', None),
    ]))
    # block_core_image_get_lightbox_settings from the user's global styles:
    # the block-level `lightbox` wins even without `enabled`; only when it is
    # absent is the top-level `lightbox` read. A linked image or a block
    # `lightbox` attribute skips the theme settings.
    themed = ('<!-- wp:image {"id":3} -->\n<figure class="wp-block-image"><img src="https://example.com/a.jpg" alt="A" class="wp-image-3"/></figure>\n<!-- /wp:image -->\n\n'
              '<!-- wp:image {"linkDestination":"custom"} -->\n<figure class="wp-block-image"><a href="https://example.com/"><img src="https://example.com/b.jpg" alt=""/></a></figure>\n<!-- /wp:image -->\n\n'
              '<!-- wp:image {"lightbox":{"enabled":false}} -->\n<figure class="wp-block-image"><img src="https://example.com/c.jpg" alt=""/></figure>\n<!-- /wp:image -->')
    user_styles = f'/?rest_route=/wp/v2/global-styles/{styles}'
    out.append(('administrator:flow-image-lightbox-theme', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Themed lightbox', 'content': themed, 'status': 'publish'}),
        ('POST', user_styles, {'id': int(styles), 'settings': {'blocks': {'core/image': {'lightbox': {'enabled': True}}}}}),
        ('GET', '/?p={id}', None),
        ('POST', user_styles, {'id': int(styles), 'settings': {'lightbox': {'enabled': True}}}),
        ('GET', '/?p={id}', None),
        ('POST', user_styles, {'id': int(styles), 'settings': {'lightbox': {'enabled': True},
                                                              'blocks': {'core/image': {'lightbox': {'allowEditing': False}}}}}),
        ('GET', '/?p={id}', None),
    ]))
    # Users without unfiltered_html: the kses save filters on title,
    # content and excerpt (post policy, style filtering, value rules).
    unsafe = ('<!-- wp:paragraph {"style":{"color":{"text":"#f00"}}} -->\n'
              '<p class="has-text-color" style="color:#f00;">Hi <script>alert(1)</script>'
              '<a href="javascript:alert(1)" onclick="x" target="_blank" rel="noopener">x</a>'
              '<span style="position:fixed; color: red ;behavior:url(x)">s</span></p>\n'
              '<!-- /wp:paragraph -->\n'
              '<iframe src="x"></iframe><img src="a.png" alt="" loading="lazy" onerror="x">'
              '<ol reversed start="3" type="i"><li value="2">x</li></ol><details open>d</details>'
              '<div data-wp-bind--hidden="x" data-foo="1" aria-label="q" role="note" hidden>q</div>'
              '<td colspan="2" style="width:50%">c</td><area shape="rect" coords="1" href="x"/>'
              '<a href="x" style="">e</a><p style="0">z</p><input type="text"><form action="x">f</form>')
    unsafe_title = '<b>Bold</b> <script>x</script> <span class="a">title</span>&#150;'
    unsafe_excerpt = '<em>ex</em><div onclick="x" style="color:red">d</div>'
    out.append(('author:flow-kses-publish', 'author', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': unsafe_title, 'content': unsafe, 'excerpt': unsafe_excerpt, 'status': 'draft'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', {'id': '{id}', 'title': ' Autosaved <i>t</i> ', 'content': unsafe}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': unsafe_title, 'content': unsafe, 'status': 'publish'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', {'id': '{id}', 'title': unsafe_title, 'content': unsafe + '<p onclick="y">more</p>'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', {'id': '{id}', 'excerpt': unsafe_excerpt}),
        ('GET', '/?rest_route=/wp/v2/posts/{id}/autosaves&context=edit', None),
        ('GET', '/?p={id}', None),
    ]))
    out.append(('contributor:flow-kses-pending', 'contributor', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves', {'id': '{id}', 'title': unsafe_title, 'content': unsafe, 'excerpt': unsafe_excerpt}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': unsafe_title, 'content': unsafe, 'status': 'publish'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': unsafe_title, 'content': unsafe, 'status': 'pending'}),
        ('GET', '/?rest_route=/wp/v2/posts/{id}&context=edit', None),
        ('DELETE', '/?rest_route=/wp/v2/posts/{id}&force=true', None),
    ]))
    out.append(('contributor:flow-kses-draft-trash', 'contributor', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Trashed draft', 'content': unsafe, 'status': 'draft'}),
        ('DELETE', '/?rest_route=/wp/v2/posts/{id}', None),
        ('DELETE', '/?rest_route=/wp/v2/posts/{id}&force=true', None),
    ]))
    objects = ('<object data="http://example.com/a.swf" type="application/pdf">a</object>'
               '<object data="http://example.com/a.pdf?x" type="application/pdf">b</object><object type="text/html"/>')
    out.append(('author:flow-kses-objects', 'author', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}', {'id': '{id}', 'title': 'Objects', 'content': objects, 'status': 'draft'}),
        ('DELETE', '/?rest_route=/wp/v2/posts/{id}&force=true', None),
    ]))
    # The requests the editor sends after loading (recorded from the
    # reference in a browser); apiFetch adds _locale=user to every request.
    for role in ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']:
        get(f'{role}:lazy-blocks', role, '/?rest_route=/wp/v2/blocks&context=edit&per_page=100&page=1&_locale=user')
        get(f'{role}:lazy-pattern-categories', role,
            '/?rest_route=/wp/v2/wp_pattern_category&context=view&per_page=100&_fields=id,name,description,slug&_locale=user')
        get(f'{role}:lazy-notes-draft', role,
            f'/?rest_route=/wp/v2/comments&context=edit&post={draft}&type=note&status=all&per_page=100&_locale=user')
        get(f'{role}:lazy-notes-published', role,
            f'/?rest_route=/wp/v2/comments&context=edit&post={published}&type=note&status=all&per_page=100&_locale=user')
        get(f'{role}:lazy-users-me', role, '/?rest_route=/wp/v2/users/me&context=edit&_locale=user')
    get('administrator:blocks-view', 'administrator', '/?rest_route=/wp/v2/blocks')
    get('administrator:blocks-embed', 'administrator', '/?rest_route=/wp/v2/blocks&context=embed')
    get('administrator:blocks-drafts', 'administrator', '/?rest_route=/wp/v2/blocks&status=draft&context=edit')
    get('contributor:posts-edit-context', 'contributor', '/?rest_route=/wp/v2/posts&context=edit&per_page=5')
    get('author:pattern-categories-edit', 'author', '/?rest_route=/wp/v2/wp_pattern_category&context=edit&_fields=id,name')
    get('administrator:pattern-categories-search', 'administrator', '/?rest_route=/wp/v2/wp_pattern_category&search=patterns&_fields=id')
    get('author:comments-protected-param', 'author', f'/?rest_route=/wp/v2/comments&post={published}&type=note')
    out.append(('author:flow-locale-user-save', 'author', 'FLOW', '/wp-admin/post-new.php', [
        ('GET', '/?rest_route=/wp/v2/comments&context=edit&post={id}&type=note&status=all&per_page=100&_locale=user', None),
        ('POST', '/?rest_route=/wp/v2/posts/{id}/autosaves&_locale=user', {'id': '{id}', 'title': 'Locale', 'content': '<p>a</p>'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}&_locale=user', {'id': '{id}', 'title': 'Locale', 'content': '<p>b</p>', 'status': 'draft'}),
        ('DELETE', '/?rest_route=/wp/v2/posts/{id}&force=true&_locale=user', None),
    ]))
    # Rich-editing browsers get the TinyMCE default editor settings.
    for agent in USER_AGENTS:
        out.append((f'administrator:screen-post-new-{agent}', 'administrator', 'GET', '/wp-admin/post-new.php', None, agent))
        out.append((f'author:screen-edit-published-{agent}', 'author', 'GET', f'/wp-admin/post.php?post={published}&action=edit', None, agent))
    # Client-side media processing (WP 7.1) is enabled for a localhost
    # Host: the REST index media settings and sideload/finalize routes, the
    # editor flag scripts, and cross-origin isolation for Chromium 137+.
    preload = ('/?rest_route=/&_fields=description,gmt_offset,home,image_max_bit_depth,image_sizes,image_size_threshold,'
               'image_strip_meta,name,site_icon,site_icon_url,site_logo,timezone_string,url,page_for_posts,page_on_front,show_on_front')
    for role in ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']:
        out.append((f'{role}:localhost-index-preload', role, 'GET', preload, None, None, 'localhost'))
    for role in ['administrator', 'subscriber', 'anonymous']:
        out.append((f'{role}:localhost-index', role, 'GET', '/?rest_route=/', None, None, 'localhost'))
    out.append(('administrator:localhost-namespace-wp-v2', 'administrator', 'GET', '/?rest_route=/wp/v2', None, None, 'localhost'))
    out.append(('administrator:sub-localhost-index-preload', 'administrator', 'GET', preload, None, None, 'media.localhost:8080'))
    # requestUtils.batchRest (deleteAllBlocks, deleteAllMenus,
    # deleteAllPatternCategories): WP_REST_Server::serve_batch_request_v1.
    term = ("global $wpdb; $wpdb->insert($wpdb->terms, ['term_id' => 990101, 'name' => 'Batch cat', "
            "'slug' => 'batch-cat']); $wpdb->insert($wpdb->term_taxonomy, ['term_taxonomy_id' => 990101, "
            "'term_id' => 990101, 'taxonomy' => 'wp_pattern_category', 'description' => '', 'parent' => 0, "
            "'count' => 0]);")
    batch_setup = [['post', 'create', '--import_id=990201', '--post_type=wp_block', '--post_status=publish',
                    '--post_title=Batch block one', '--post_content=<!-- wp:paragraph --><p>One</p><!-- /wp:paragraph -->'],
                   ['post', 'create', '--import_id=990202', '--post_type=wp_block', '--post_status=draft',
                    '--post_title=Batch block two'],
                   ['post', 'create', '--import_id=990203', '--post_type=wp_navigation', '--post_status=publish',
                    '--post_title=Batch navigation'],
                   ['eval', term]]
    batch = '/?rest_route=/batch/v1&_locale=user'
    deletes = [{'method': 'DELETE', 'path': '/wp/v2/blocks/990201?force=true'},
               {'method': 'DELETE', 'path': '/wp/v2/blocks/990202?force=true'},
               {'method': 'DELETE', 'path': '/wp/v2/navigation/990203?force=true'},
               {'method': 'DELETE', 'path': '/wp/v2/wp_pattern_category/990101?force=true'}]
    out.append(('administrator:batch-empty', 'administrator', 'POST', batch,
                {'requests': [], 'validation': 'require-all-validate'}))
    for role in ['administrator', 'contributor']:
        out.append((f'{role}:batch-delete-all', role, 'POST', batch,
                    {'requests': deletes, 'validation': 'require-all-validate'}, None, None, batch_setup))
    mixed = [deletes[0],
             {'method': 'DELETE', 'path': '/wp/v2/nothing-here/1'},
             {'method': 'POST', 'path': '/wp/v2/templates', 'body': {'slug': 'x'}},
             {'path': '/wp/v2/blocks/990202', 'body': {'title': 'Renamed in a batch'}},
             {'method': 'DELETE', 'path': '/wp/v2/blocks/990299?force=true'},
             {'method': 'DELETE', 'path': '/wp/v2/blocks/990202'}]
    for mode in ['require-all-validate', 'normal']:
        out.append((f'administrator:batch-mixed-{mode}', 'administrator', 'POST', batch,
                    {'requests': mixed, 'validation': mode}, None, None, batch_setup))
    out.append(('administrator:batch-default-validation', 'administrator', 'POST', batch,
                {'requests': [deletes[1], {'method': 'PUT', 'path': '/wp/v2/blocks/990201?_fields=id,title',
                                           'body': {'status': 'draft'}}]}, None, None, batch_setup))
    # deleteAllMenus: WP_REST_Menus_Controller::delete_item through a batch
    # (wp_delete_nav_menu: its items, the term, the locations holding it).
    menu = ("global $wpdb; $wpdb->insert($wpdb->terms, ['term_id' => 990301, 'name' => 'Batch menu', "
            "'slug' => 'batch-menu']); $wpdb->insert($wpdb->term_taxonomy, ['term_taxonomy_id' => 990301, "
            "'term_id' => 990301, 'taxonomy' => 'nav_menu', 'description' => '', 'parent' => 0, 'count' => 0]); "
            "wp_update_nav_menu_item(990301, 0, ['menu-item-title' => 'One', 'menu-item-url' => 'https://example.org/', "
            "'menu-item-status' => 'publish']); wp_update_nav_menu_item(990301, 0, ['menu-item-title' => 'Two', "
            "'menu-item-url' => 'https://example.org/two', 'menu-item-status' => 'draft']); "
            "set_theme_mod('nav_menu_locations', ['primary' => 990301, 'footer' => 7]);")
    menu_delete = {'method': 'DELETE', 'path': '/wp/v2/menus/990301?force=true'}
    for role in ['administrator', 'editor']:
        out.append((f'{role}:batch-delete-menus', role, 'POST', batch,
                    {'requests': [menu_delete], 'validation': 'require-all-validate'}, None, None, [['eval', menu]]))
    out.append(('administrator:menu-delete', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/menus/990301&force=true', None, None, None, [['eval', menu]]))
    out.append(('administrator:menu-delete-unforced', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/menus/990301', None, None, None, [['eval', menu]]))
    # deleteAllMenus and getNavigationMenus send GET with a JSON body:
    # WP_REST_Request::get_parameter_order puts JSON before GET for any
    # method with a JSON content type.
    statuses = {'status': ['publish', 'pending', 'draft', 'auto-draft', 'future', 'private', 'inherit', 'trash']}
    out.append(('administrator:navigation-get-json-body', 'administrator', 'GET', '/?rest_route=/wp/v2/navigation/',
                statuses, None, None, batch_setup))
    out.append(('administrator:menus-get-json-body', 'administrator', 'GET', '/?rest_route=/wp/v2/menus/',
                statuses, None, None, [['eval', menu]]))
    # createClassicMenu and the menus editor: WP_REST_Menus_Controller
    # create_item / update_item (wp_update_nav_menu_object, locations,
    # auto_add).
    menus = '/?rest_route=/wp/v2/menus/'
    other = ("global $wpdb; $wpdb->insert($wpdb->terms, ['term_id' => 990302, 'name' => 'Other menu', "
             "'slug' => 'other-menu']); $wpdb->insert($wpdb->term_taxonomy, ['term_taxonomy_id' => 990302, "
             "'term_id' => 990302, 'taxonomy' => 'nav_menu', 'description' => 'Kept', 'parent' => 0, 'count' => 0]); "
             "update_option('nav_menu_options', ['auto_add' => [990302, 990301]]);")
    for role in ['administrator', 'editor']:
        out.append((f'{role}:menu-create', role, 'POST', menus, {'name': 'Test Classic 1'}))
    for name, body in [('full', {'name': 'Fish & <b>Chips</b>', 'description': 'A <em>menu</em>',
                                 'locations': [], 'auto_add': True}),
                       ('exists', {'name': 'batch MENU'}),
                       ('missing-name', {'description': 'x'}),
                       ('empty-name', {'name': '  '}),
                       ('slug-ignored', {'name': 'Slugged', 'slug': 'custom-slug'}),
                       ('parent', {'name': 'Child', 'parent': 990301}),
                       ('bad-location', {'name': 'Placed', 'locations': ['nowhere']})]:
        out.append((f'administrator:menu-create-{name}', 'administrator', 'POST', menus, body,
                    None, None, [['eval', menu]]))
    for name, body in [('rename', {'name': 'Renamed menu', 'auto_add': True}),
                       ('description', {'description': 'Only a description'}),
                       ('locations', {'locations': [], 'auto_add': False}),
                       ('auto-add-off', {'auto_add': False}),
                       ('conflict', {'name': 'Other menu'}),
                       ('same-name', {'name': 'Batch menu', 'description': 'New'}),
                       ('nothing', {})]:
        out.append((f'administrator:menu-update-{name}', 'administrator', 'POST', menus + '990301', body,
                    None, None, [['eval', menu], ['eval', other]]))
    out.append(('administrator:menu-update-missing', 'administrator', 'POST', menus + '999999',
                {'name': 'Nope'}))
    # createClassicMenu batches custom links: WP_REST_Menu_Items_Controller
    # create_item (wp_update_nav_menu_item, wp_setup_nav_menu_item).
    items = '/?rest_route=/wp/v2/menu-items&menus=990301'
    link = {'title': 'Custom link', 'url': 'http://localhost:8889/', 'type': 'custom', 'menu_order': 1}
    for role in ['administrator', 'editor']:
        out.append((f'{role}:menu-item-create', role, 'POST', items, link, None, None, [['eval', menu]]))
    for name, body in [('draft', {**link, 'status': 'pending', 'menu_order': 3}),
                       ('fields', {'title': {'raw': 'Fish & "chips"'}, 'url': ' https://example.org/a b ',
                                   'target': '_blank', 'classes': 'one two!', 'xfn': ['me', 'friend x'],
                                   'parent': 5, 'object': 'Page', 'object_id': 7}),
                       ('defaults', {'title': 'Plain', 'url': 'https://example.org/plain'}),
                       ('no-title', {'url': 'https://example.org/'}),
                       ('no-url', {'title': 'No url'}),
                       ('exists', {**link, 'id': 990301})]:
        out.append((f'administrator:menu-item-create-{name}', 'administrator', 'POST', items, body,
                    None, None, [['eval', menu]]))
    out.append(('administrator:menu-item-create-bad-menu', 'administrator', 'POST',
                '/?rest_route=/wp/v2/menu-items&menus=999999', link))
    out.append(('administrator:batch-create-menu-items', 'administrator', 'POST', batch,
                {'requests': [{'method': 'POST', 'path': '/wp/v2/menu-items?menus=990301', 'body': link},
                              {'method': 'POST', 'path': '/wp/v2/menu-items?menus=990301',
                               'body': {**link, 'title': 'Second', 'menu_order': 2}}],
                 'validation': 'require-all-validate'}, None, None, [['eval', menu]]))
    # The Navigation block's classic menu import: WP_REST_Menu_Items_Controller
    # get_items (menus filter, menu_order asc, per_page 100) and get_item.
    def item_php(id, menu, title, order, status='publish', extra=''):
        return (f"wp_insert_post(['import_id' => {id}, 'post_type' => 'nav_menu_item', 'post_status' => '{status}', "
                f"'post_title' => '{title}', 'menu_order' => {order}]); "
                f"foreach (['_menu_item_type' => 'custom', '_menu_item_object' => 'custom', "
                f"'_menu_item_object_id' => {id}, '_menu_item_menu_item_parent' => 0, '_menu_item_target' => '', "
                f"'_menu_item_xfn' => '', '_menu_item_url' => 'https://example.org/{id}'] as $k => $v) "
                f"update_post_meta({id}, $k, $v); {extra}"
                f"wp_set_object_terms({id}, [{menu}], 'nav_menu');")
    menu_items = ' '.join([
        item_php(990311, 990301, 'Second', 2, extra="update_post_meta(990311, '_menu_item_classes', ['']); "),
        item_php(990312, 990301, 'First & one', 1,
                 extra="update_post_meta(990312, '_menu_item_classes', ['a', 'b']); "
                       "update_post_meta(990312, '_menu_item_target', '_blank'); "
                       "update_post_meta(990312, '_menu_item_xfn', 'me friend'); "),
        item_php(990313, 990302, 'Elsewhere', 1),
        item_php(990314, 990301, 'Drafted', 3, status='draft'),
    ])
    items_setup = [['eval', menu], ['eval', other], ['eval', menu_items]]
    items = '/?rest_route=/wp/v2/menu-items'
    for name, query in [('menu', '&menus=990301'),
                        ('edit', '&menus=990301&context=edit'),
                        ('all', ''),
                        ('paged', '&menus=990301&per_page=1&page=2'),
                        ('title-desc', '&menus=990301&orderby=title&order=desc'),
                        ('draft', '&menus=990301&status=draft'),
                        ('exclude-menu', '&menus_exclude=990301'),
                        ('menu-order', '&menu_order=1'),
                        ('bad-order', '&order=up')]:
        out.append((f'administrator:menu-items-get-{name}', 'administrator', 'GET', items + query, None,
                    None, None, items_setup))
    out.append(('editor:menu-items-get', 'editor', 'GET', items + '&menus=990301', None, None, None, items_setup))
    for name, id in [('item', '990312&context=edit'), ('item-view', '990311'), ('item-draft', '990314'),
                     ('item-missing', '999999'), ('item-not-menu-item', '1')]:
        out.append((f'administrator:menu-items-get-{name}', 'administrator', 'GET', f'{items}/{id}', None,
                    None, None, items_setup))
    # Page links (wp_update_nav_menu_item / wp_setup_nav_menu_item post_type
    # branches): the item stores an empty title when it repeats the page's.
    pages = ("wp_insert_post(['import_id' => 990321, 'post_type' => 'page', 'post_status' => 'publish', "
             "'post_title' => 'About us', 'post_name' => 'about-us']); "
             "wp_insert_post(['import_id' => 990322, 'post_type' => 'page', 'post_status' => 'publish', "
             "'post_title' => 'Team', 'post_name' => 'team', 'post_parent' => 990321]); "
             "wp_insert_post(['import_id' => 990323, 'post_type' => 'page', 'post_status' => 'trash', "
             "'post_title' => '', 'post_name' => 'gone']);")
    page_link = {'type': 'post_type', 'object': 'page', 'object_id': 990321, 'title': 'About us'}
    items = '/?rest_route=/wp/v2/menu-items&menus=990301'
    for name, body in [('page', page_link),
                       ('page-renamed', {**page_link, 'title': 'Our story', 'menu_order': 2}),
                       ('page-no-object', {'type': 'post_type', 'object_id': 990322, 'status': 'draft'}),
                       ('page-no-title', {'type': 'post_type', 'object': 'page', 'object_id': 990322}),
                       ('page-trashed', {'type': 'post_type', 'object_id': 990323}),
                       ('page-missing', {'type': 'post_type', 'object_id': 999999}),
                       ('page-bad-type', {'type': 'post_type', 'object': 'nosuch', 'object_id': 990321})]:
        out.append((f'administrator:menu-item-create-{name}', 'administrator', 'POST', items, body,
                    None, None, [['eval', menu], ['eval', pages]]))
    # Term and post type archive links (the taxonomy and post_type_archive
    # branches of the same functions).
    terms = ("global $wpdb; foreach ([[990331, 'News', 'news', 'category', 0], "
             "[990332, 'Local', 'local', 'category', 990331], [990333, 'Tips', 'tips', 'post_tag', 0]] "
             "as [$id, $name, $slug, $tax, $parent]) { $wpdb->insert($wpdb->terms, ['term_id' => $id, "
             "'name' => $name, 'slug' => $slug]); $wpdb->insert($wpdb->term_taxonomy, ['term_taxonomy_id' => $id, "
             "'term_id' => $id, 'taxonomy' => $tax, 'description' => '', 'parent' => $parent, 'count' => 0]); } "
             "clean_term_cache([990331, 990332, 990333]);")
    news = {'type': 'taxonomy', 'object': 'category', 'object_id': 990331, 'title': 'News'}
    for name, body in [('category', news),
                       ('category-renamed', {**news, 'title': 'Latest'}),
                       ('category-no-object', {'type': 'taxonomy', 'object_id': 990332}),
                       ('tag-no-object', {'type': 'taxonomy', 'object_id': 990333, 'status': 'draft'}),
                       ('term-missing', {'type': 'taxonomy', 'object_id': 999999}),
                       ('term-bad-taxonomy', {'type': 'taxonomy', 'object': 'nosuch', 'object_id': 990331}),
                       ('archive-post', {'type': 'post_type_archive', 'object': 'post'}),
                       ('archive-post-titled', {'type': 'post_type_archive', 'object': 'post', 'title': 'Blog'}),
                       ('archive-no-object', {'type': 'post_type_archive'}),
                       ('archive-bad-type', {'type': 'post_type_archive', 'object': 'nosuch'})]:
        out.append((f'administrator:menu-item-create-{name}', 'administrator', 'POST', items, body,
                    None, None, [['eval', menu], ['eval', terms]]))
    # Removing items in the menus editor and the Navigation block's classic
    # menu conversion: WP_REST_Menu_Items_Controller::delete_item (force only,
    # wp_delete_post, the nav_menu count).
    page_item = ("wp_insert_post(['import_id' => 990315, 'post_type' => 'nav_menu_item', 'post_status' => 'publish', "
                 "'post_title' => '', 'menu_order' => 4]); foreach (['_menu_item_type' => 'post_type', "
                 "'_menu_item_object' => 'page', '_menu_item_object_id' => 990321, '_menu_item_menu_item_parent' => 0, "
                 "'_menu_item_target' => '', '_menu_item_xfn' => '', '_menu_item_url' => ''] as $k => $v) "
                 "update_post_meta(990315, $k, $v); wp_set_object_terms(990315, [990301], 'nav_menu');")
    delete_setup = [['eval', menu], ['eval', other], ['eval', menu_items], ['eval', pages], ['eval', page_item]]
    items = '/?rest_route=/wp/v2/menu-items/'
    for name, path in [('', '990312&force=true'), ('-edit', '990312&force=true&context=edit'),
                       ('-draft', '990314&force=true'), ('-unforced', '990311'),
                       ('-force-false', '990311&force=false'), ('-missing', '999999&force=true'),
                       ('-not-menu-item', '1&force=true')]:
        out.append((f'administrator:menu-item-delete{name}', 'administrator', 'DELETE', items + path, None,
                    None, None, delete_setup))
    out.append(('editor:menu-item-delete', 'editor', 'DELETE', items + '990312&force=true', None,
                None, None, delete_setup))
    out.append(('administrator:menu-item-delete-page-link', 'administrator', 'DELETE',
                items + '990315&force=true', None, None, None, delete_setup))
    # Deleting a linked page: _wp_delete_post_menu_item (delete_post) deletes
    # its post_type items (drafts too); trashing leaves them.
    linked_draft = ("wp_insert_post(['import_id' => 990316, 'post_type' => 'nav_menu_item', 'post_status' => 'draft', "
                    "'post_title' => 'Later', 'menu_order' => 5]); foreach (['_menu_item_type' => 'post_type', "
                    "'_menu_item_object' => 'page', '_menu_item_object_id' => 990321, "
                    "'_menu_item_menu_item_parent' => 0, '_menu_item_target' => '', '_menu_item_xfn' => '', "
                    "'_menu_item_url' => ''] as $k => $v) update_post_meta(990316, $k, $v); "
                    "wp_set_object_terms(990316, [990301], 'nav_menu');")
    pages_route = '/?rest_route=/wp/v2/pages/'
    for name, path in [('', '990321?force=true'), ('-trash', '990321')]:
        out.append((f'administrator:page-delete-menu-linked{name}', 'administrator', 'DELETE',
                    pages_route + path.replace('?', '&'), None, None, None,
                    delete_setup + [['eval', linked_draft]]))
    out.append(('administrator:batch-delete-menu-items', 'administrator', 'POST', batch,
                {'requests': [{'method': 'DELETE', 'path': f'/wp/v2/menu-items/{n}?force=true'}
                              for n in (990311, 990312, 990313)],
                 'validation': 'require-all-validate'}, None, None, delete_setup))
    # The Navigation block's fallback with no wp_navigation post but classic
    # menus: WP_Navigation_Fallback::create_classic_menu_fallback (the menu at
    # the primary location, else slugged primary, else the newest) and
    # WP_Classic_To_Block_Menu_Converter::convert.
    no_navigation = ("foreach (get_posts(['post_type' => 'wp_navigation', 'post_status' => 'any', "
                     "'numberposts' => -1, 'fields' => 'ids']) as $id) wp_delete_post($id, true);")
    fallback = '/?rest_route=/wp-block-editor/v1/navigation-fallback&_embed=true'
    primary_slug = "wp_update_term(990301, 'nav_menu', ['slug' => 'primary']);"
    for name, extra in [('', []), ('-primary-slug', [['eval', primary_slug]]),
                        ('-primary-location', [['eval', "wp_update_term(990302, 'nav_menu', ['slug' => 'primary']); "
                                                        "set_theme_mod('nav_menu_locations', ['primary' => 990301]);"]])]:
        out.append((f'administrator:navigation-fallback-classic-menu{name}', 'administrator', 'GET', fallback,
                    None, None, None, delete_setup + [['eval', no_navigation]] + extra))
    # Saving items in the menus editor: WP_REST_Menu_Items_Controller::
    # update_item (prepare_item_for_database merges the stored item, then
    # wp_update_nav_menu_item with its ID runs wp_update_post).
    for name, id, body in [('', 990312, {'title': 'Renamed'}),
                           ('-fields', 990312, {'url': 'https://example.org/new', 'target': '',
                                                'classes': ['c'], 'xfn': 'met', 'parent': 990311}),
                           ('-move', 990311, {'menus': 990302, 'menu_order': 5}),
                           ('-unpublish', 990311, {'status': 'pending'}),
                           ('-publish', 990314, {'status': 'publish'}),
                           ('-nothing', 990311, {}),
                           ('-no-url', 990311, {'url': ''}),
                           ('-no-title', 990311, {'title': ''}),
                           ('-raw-empty', 990311, {'title': {'raw': ''}}),
                           ('-to-page', 990311, {'type': 'post_type', 'object_id': 990321}),
                           ('-page', 990315, {'menu_order': 2}),
                           ('-page-renamed', 990315, {'title': 'Who we are'}),
                           ('-page-other', 990315, {'object_id': 990322}),
                           ('-missing', 999999, {'title': 'Nope'}),
                           ('-not-menu-item', 1, {'title': 'Nope'})]:
        out.append((f'administrator:menu-item-update{name}', 'administrator', 'POST', f'{items}{id}', body,
                    None, None, delete_setup))
    for method in ('PUT', 'PATCH'):
        out.append((f'administrator:menu-item-{method.lower()}', 'administrator', method, items + '990311',
                    {'title': 'Via ' + method}, None, None, delete_setup))
    # Autosaves routes of the menu-items controller: the post type has no
    # revisions support, so WP_REST_Autosaves_Controller answers from the
    # parent's (empty) revision children; creating one saves an autosave.
    for name, method, path, body in [('list', 'GET', '990311/autosaves', None),
                                     ('list-edit', 'GET', '990311/autosaves&context=edit', None),
                                     ('item', 'GET', '990311/autosaves/990311', None),
                                     ('create', 'POST', '990311/autosaves', {'title': 'Autosaved'}),
                                     ('list-missing', 'GET', '999999/autosaves', None),
                                     ('list-not-menu-item', 'GET', '1/autosaves', None)]:
        out.append((f'administrator:menu-item-autosave-{name}', 'administrator', method, items + path, body,
                    None, None, delete_setup))
    saved = ("wp_set_current_user(1); $r = new WP_REST_Request('POST', '/wp/v2/menu-items/990311/autosaves'); "
             "$r->set_body_params(['title' => 'Autosaved']); rest_do_request($r);")
    for name, path in [('list-saved', '990311/autosaves'), ('list-saved-edit', '990311/autosaves&context=edit'),
                       ('item-saved', '990311/autosaves/990311&context=edit')]:
        out.append((f'administrator:menu-item-autosave-{name}', 'administrator', 'GET', items + path, None,
                    None, None, delete_setup + [['eval', saved]]))
    out.append(('administrator:menu-item-autosave-create-again', 'administrator', 'POST', items + '990311/autosaves',
                {'title': 'Again'}, None, None, delete_setup + [['eval', saved]]))
    out.append(('editor:menu-item-autosave-list', 'editor', 'GET', items + '990311/autosaves', None,
                None, None, delete_setup))
    out.append(('editor:menu-item-update', 'editor', 'POST', items + '990312', {'title': 'Renamed'},
                None, None, delete_setup))
    out.append(('administrator:batch-update-menu-items', 'administrator', 'POST', batch,
                {'requests': [{'method': 'PUT', 'path': f'/wp/v2/menu-items/{n}', 'body': {'menu_order': o}}
                              for n, o in ((990311, 1), (990312, 2))],
                 'validation': 'require-all-validate'}, None, None, delete_setup))
    # Menu item title attributes and descriptions (wp_setup_nav_menu_item:
    # nav_menu_attr_title and nav_menu_description run wptexturize and
    # strip_tags; the description is wp_trim_words( ..., 200 ) first).
    long_words = ' '.join(f'w{n}' for n in range(205))
    texts = ("global $wpdb; $wpdb->update($wpdb->posts, ['post_excerpt' => 'Say \"hi\" -- <b>now</b>...', "
             "'post_content' => \"It's <em>here</em>\\n\\tand   there\"], ['ID' => 990311]); "
             f"$wpdb->update($wpdb->posts, ['post_content' => '{long_words}'], ['ID' => 990312]); "
             "clean_post_cache(990311); clean_post_cache(990312);")
    texts_setup = delete_setup + [['eval', texts]]
    get_items = '/?rest_route=/wp/v2/menu-items'
    for name, query in [('texts', '&menus=990301&context=edit'), ('texts-view', '/990311')]:
        path = get_items + query if query.startswith('&') else f'{get_items}{query}'
        out.append((f'administrator:menu-items-get-{name}', 'administrator', 'GET', path, None,
                    None, None, texts_setup))
    out.append(('administrator:menu-item-create-texts', 'administrator', 'POST',
                '/?rest_route=/wp/v2/menu-items&menus=990301',
                {**link, 'attr_title': 'Go "there" -- now', 'description': "It's <b>bold</b> & new"},
                None, None, [['eval', menu]]))
    for name, id, body in [('-texts', 990312, {'attr_title': "Rock 'n' roll", 'description': 'A -- B'}),
                           ('-texts-kept', 990311, {'title': 'Kept texts'})]:
        out.append((f'administrator:menu-item-update{name}', 'administrator', 'POST', f'{items}{id}', body,
                    None, None, texts_setup))
    out.append(('administrator:posts-get-json-body-precedence', 'administrator', 'GET',
                '/?rest_route=/wp/v2/posts&per_page=1&_fields=id', {'per_page': 2}))
    # Widget-area reads: WP_REST_Sidebars_Controller, WP_REST_Widgets_Controller
    # and WP_REST_Widget_Types_Controller get_items/get_item, with the
    # permission checks by role.
    rest = '/?rest_route=/wp/v2/'
    for role in ['administrator', 'editor', 'subscriber', 'anonymous']:
        get(f'{role}:sidebars-list', role, rest + 'sidebars')
        get(f'{role}:sidebar-get', role, rest + 'sidebars/wp_inactive_widgets')
        get(f'{role}:widgets-list', role, rest + 'widgets')
        get(f'{role}:widget-get', role, rest + 'widgets/block-2')
        get(f'{role}:widget-types-list', role, rest + 'widget-types')
        get(f'{role}:widget-type-get', role, rest + 'widget-types/search')
    get('administrator:sidebars-list-edit', 'administrator', rest + 'sidebars&context=edit')
    get('administrator:sidebars-list-embed', 'administrator', rest + 'sidebars&context=embed')
    get('administrator:sidebars-list-fields', 'administrator', rest + 'sidebars&_fields=id,name,widgets')
    get('administrator:sidebar-get-edit', 'administrator', rest + 'sidebars/wp_inactive_widgets&context=edit')
    get('administrator:sidebar-get-missing', 'administrator', rest + 'sidebars/nonexistent')
    get('administrator:sidebar-get-sidebar-1', 'administrator', rest + 'sidebars/sidebar-1')
    get('administrator:widgets-list-edit', 'administrator', rest + 'widgets&context=edit')
    get('administrator:widgets-list-sidebar', 'administrator', rest + 'widgets&sidebar=wp_inactive_widgets')
    get('administrator:widgets-list-sidebar-missing', 'administrator', rest + 'widgets&sidebar=nonexistent')
    get('administrator:widgets-list-fields', 'administrator', rest + 'widgets&_fields=id,id_base,sidebar')
    get('administrator:widget-get-edit', 'administrator', rest + 'widgets/block-2&context=edit')
    get('administrator:widget-get-missing', 'administrator', rest + 'widgets/block-99')
    get('administrator:widget-types-list-edit', 'administrator', rest + 'widget-types&context=edit')
    get('administrator:widget-types-list-embed', 'administrator', rest + 'widget-types&context=embed')
    get('administrator:widget-types-list-fields', 'administrator', rest + 'widget-types&_fields=id,name')
    get('administrator:widget-type-get-text', 'administrator', rest + 'widget-types/text')
    get('administrator:widget-type-get-block', 'administrator', rest + 'widget-types/block&context=edit')
    get('administrator:widget-type-get-missing', 'administrator', rest + 'widget-types/nonexistent')
    # deleteAllWidgets: WP_REST_Widgets_Controller::delete_item (force runs
    # the widget's update callback; otherwise the widget moves to
    # wp_inactive_widgets), alone and through a batch.
    widget = '/?rest_route=/wp/v2/widgets/'
    out.append(('administrator:widget-delete', 'administrator', 'DELETE', widget + 'block-2&force=true', None))
    out.append(('administrator:widget-delete-unforced', 'administrator', 'DELETE', widget + 'block-3', None))
    out.append(('administrator:widget-delete-missing', 'administrator', 'DELETE', widget + 'block-99&force=true', None))
    out.append(('editor:widget-delete', 'editor', 'DELETE', widget + 'block-2&force=true', None))
    # Widget writes (WP_REST_Widgets_Controller::create_item and update_item
    # for the block widget): raw and encoded instances, form data, moving a
    # widget between sidebars and the error answers.
    content = '<!-- wp:paragraph --><p>Saved</p><!-- /wp:paragraph -->'
    for role in ['administrator', 'editor', 'anonymous']:
        out.append((f'{role}:widget-create-block', role, 'POST', '/?rest_route=/wp/v2/widgets',
                    {'id_base': 'block', 'sidebar': 'wp_inactive_widgets', 'instance': {'raw': {'content': content}}}))
    out.append(('administrator:widget-create-block-inactive', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'block', 'instance': {'raw': {'content': content}}}))
    out.append(('administrator:widget-create-block-form-data', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'block', 'sidebar': 'wp_inactive_widgets', 'form_data': 'widget-block[20][content]=Hello'}))
    out.append(('administrator:widget-create-block-fields', 'administrator', 'POST',
                '/?rest_route=/wp/v2/widgets&_fields=id,sidebar,instance',
                {'id_base': 'block', 'instance': {'raw': {'content': content}}}))
    out.append(('administrator:widget-create-no-id-base', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'sidebar': 'wp_inactive_widgets'}))
    out.append(('administrator:widget-create-unknown-id-base', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'nonexistent', 'sidebar': 'wp_inactive_widgets'}))
    out.append(('administrator:widget-create-bad-instance', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'block', 'instance': {'encoded': 'e30=', 'hash': 'nope'}}))
    out.append(('administrator:widget-create-empty-instance', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'block', 'instance': {}}))
    out.append(('administrator:widget-create-bad-types', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': ['block'], 'sidebar': {'a': 1}, 'instance': 'x', 'form_data': 5}))
    out.append(('administrator:widget-update-raw', 'administrator', 'PUT', widget + 'block-6',
                {'instance': {'raw': {'content': content}}}))
    out.append(('administrator:widget-update-raw-sidebar', 'administrator', 'POST', widget + 'block-6',
                {'sidebar': 'wp_inactive_widgets', 'instance': {'raw': {'content': content}}}))
    out.append(('administrator:widget-update-encoded-bad-hash', 'administrator', 'PUT', widget + 'block-6',
                {'instance': {'encoded': 'YTowOnt9', 'hash': 'bad'}}))
    out.append(('administrator:widget-update-instance-missing-parts', 'administrator', 'PUT', widget + 'block-6',
                {'instance': {'encoded': 'YTowOnt9'}}))
    out.append(('administrator:widget-update-move-same', 'administrator', 'PUT', widget + 'block-6',
                {'sidebar': 'wp_inactive_widgets'}))
    out.append(('administrator:widget-update-missing', 'administrator', 'PUT', widget + 'block-99',
                {'sidebar': 'wp_inactive_widgets'}))
    out.append(('administrator:widget-update-search-move', 'administrator', 'PUT', widget + 'block-18',
                {'sidebar': 'wp_inactive_widgets'}))
    out.append(('administrator:widget-update-form-data', 'administrator', 'PUT', widget + 'block-6',
                {'form_data': 'widget-block[6][content]=Form'}))
    out.append(('administrator:widget-update-empty', 'administrator', 'PUT', widget + 'block-6', {}))
    out.append(('editor:widget-update-raw', 'editor', 'PUT', widget + 'block-6',
                {'instance': {'raw': {'content': content}}}))
    # Core widget classes with plain fields (WP_Widget::form() and update()
    # through the widgets controller), seeded in wp_inactive_widgets.
    legacy_widgets = (
        "update_option('widget_search', array(2 => array('title' => 'Find <b>it</b>'), '_multiwidget' => 1)); "
        "update_option('widget_meta', array(2 => array('title' => 'Meta'), '_multiwidget' => 1)); "
        "update_option('widget_calendar', array(2 => array('title' => ''), '_multiwidget' => 1)); "
        "update_option('widget_archives', array(2 => array('title' => 'Arch', 'count' => 1, 'dropdown' => 0), "
        "'_multiwidget' => 1)); "
        "update_option('widget_categories', array(2 => array('title' => 'Cats', 'count' => 0, 'hierarchical' => 1, "
        "'dropdown' => 1), '_multiwidget' => 1)); "
        "update_option('widget_recent-posts', array(2 => array('title' => 'Recent \"q\"', 'number' => 3, "
        "'show_date' => true), '_multiwidget' => 1)); "
        "update_option('widget_recent-comments', array(2 => array('title' => 'Rc', 'number' => 4), "
        "'_multiwidget' => 1)); "
        "update_option('widget_pages', array(2 => array('title' => 'Pgs', 'sortby' => 'ID', 'exclude' => '1,2'), "
        "'_multiwidget' => 1)); "
        "$s = wp_get_sidebars_widgets(); "
        "$s['wp_inactive_widgets'] = array_merge((array) ($s['wp_inactive_widgets'] ?? array()), "
        "array('search-2', 'meta-2', 'calendar-2', 'archives-2', 'categories-2', 'recent-posts-2', "
        "'recent-comments-2', 'pages-2')); "
        "wp_set_sidebars_widgets($s);")
    lw = [['eval', legacy_widgets]]
    for base in ['search', 'meta', 'calendar', 'archives', 'categories', 'recent-posts', 'recent-comments', 'pages']:
        out.append((f'administrator:widget-legacy-get-{base}', 'administrator', 'GET', f'{widget}{base}-2&context=edit',
                    None, None, None, lw))
    out.append(('administrator:widget-legacy-get-view', 'administrator', 'GET', widget + 'pages-2', None, None, None, lw))
    for name, id, body in [
            ('search', 'search-2', {'instance': {'raw': {'title': '  New <i>t</i> '}}}),
            ('meta', 'meta-2', {'instance': {'raw': {'title': "O'Reilly"}}}),
            ('archives', 'archives-2', {'instance': {'raw': {'title': 'A', 'count': 0, 'dropdown': 1}}}),
            ('categories', 'categories-2', {'instance': {'raw': {'title': 'C', 'count': '1'}}}),
            ('recent-posts', 'recent-posts-2', {'instance': {'raw': {'title': 'R', 'number': '7'}}}),
            ('recent-comments', 'recent-comments-2', {'instance': {'raw': {'title': 'R', 'number': -9}}}),
            ('pages-bad-sortby', 'pages-2', {'instance': {'raw': {'title': 'P', 'sortby': 'bad', 'exclude': ' 3, 4 '}}}),
            ('pages-sortby', 'pages-2', {'instance': {'raw': {'title': 'P', 'sortby': 'post_title', 'exclude': ''}}}),
            ('form-data', 'categories-2', {'form_data': 'widget-categories[2][title]=Posted&widget-categories[2][count]=on'}),
            ('form-data-other-number', 'archives-2', {'form_data': 'widget-archives[7][title]=Seven'}),
            ('sidebar', 'search-2', {'sidebar': 'wp_inactive_widgets', 'instance': {'raw': {'title': 'Moved'}}})]:
        out.append((f'administrator:widget-legacy-update-{name}', 'administrator', 'PUT', widget + id, body,
                    None, None, lw))
    out.append(('editor:widget-legacy-update-search', 'editor', 'PUT', widget + 'search-2',
                {'instance': {'raw': {'title': 'Nope'}}}, None, None, lw))
    for base, raw in [('search', {'title': 'Created'}), ('recent-posts', {'title': 'RP', 'number': 2, 'show_date': False}),
                      ('pages', {'title': 'Pg'})]:
        out.append((f'administrator:widget-legacy-create-{base}', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                    {'id_base': base, 'sidebar': 'wp_inactive_widgets', 'instance': {'raw': raw}}, None, None, lw))
    # WP_Widget_Custom_HTML form() and update().
    lw2 = [['eval',
            "update_option('widget_custom_html', array(2 => array('title' => 'Html \"t\"', "
            "'content' => '<p class=\"a\">x & <b>y</b></textarea></p>'), '_multiwidget' => 1)); "
            "$s = wp_get_sidebars_widgets(); "
            "$s['wp_inactive_widgets'] = array_merge((array) ($s['wp_inactive_widgets'] ?? array()), "
            "array('custom_html-2')); wp_set_sidebars_widgets($s);"]]
    out.append(('administrator:widget-html-get', 'administrator', 'GET', widget + 'custom_html-2&context=edit',
                None, None, None, lw2))
    out.append(('administrator:widget-html-update', 'administrator', 'PUT', widget + 'custom_html-2',
                {'instance': {'raw': {'title': ' <i>T</i> ', 'content': '<script>alert(1)</script>'}}},
                None, None, lw2))
    out.append(('administrator:widget-html-create', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'custom_html', 'sidebar': 'wp_inactive_widgets',
                 'instance': {'raw': {'title': 'New', 'content': '<div>n</div>'}}}, None, None, lw2))
    out.append(('administrator:widget-html-form-data', 'administrator', 'PUT', widget + 'custom_html-2',
                {'form_data': 'widget-custom_html[2][title]=Posted&widget-custom_html[2][content]=<em>p</em>'},
                None, None, lw2))
    out.append(('administrator:widget-type-encode-custom-html', 'administrator', 'POST',
                '/?rest_route=/wp/v2/widget-types/custom_html/encode',
                {'form_data': 'widget-custom_html[2][title]=Hi&widget-custom_html[2][content]=<p>"q"</p>'}))
    # WP_Widget_Tag_Cloud and WP_Nav_Menu_Widget form() and update().
    def seed_widget(base, instance, extra=''):
        return [['eval',
                 extra + f"update_option('widget_{base}', array(2 => {instance}, '_multiwidget' => 1)); "
                 "$s = wp_get_sidebars_widgets(); "
                 "$s['wp_inactive_widgets'] = array_merge((array) ($s['wp_inactive_widgets'] ?? array()), "
                 f"array('{base}-2')); wp_set_sidebars_widgets($s);"]]
    tc = seed_widget('tag_cloud', "array('title' => 'Cl\"oud', 'count' => 1, 'taxonomy' => 'category')")
    nm = seed_widget('nav_menu', "array('title' => 'Nav <b>', 'nav_menu' => $m)",
                     "$m = wp_update_nav_menu_object(0, array('menu-name' => 'Main & \"x\"')); "
                     "wp_update_nav_menu_object(0, array('menu-name' => 'Another')); ")
    out.append(('administrator:widget-cloud-get', 'administrator', 'GET', widget + 'tag_cloud-2&context=edit',
                None, None, None, tc))
    out.append(('administrator:widget-cloud-update', 'administrator', 'PUT', widget + 'tag_cloud-2',
                {'instance': {'raw': {'title': ' <i>T</i> ', 'taxonomy': 'post_tag'}}}, None, None, tc))
    out.append(('administrator:widget-cloud-patch', 'administrator', 'PATCH', widget + 'tag_cloud-2',
                {'instance': {'raw': {'title': 'Patched', 'taxonomy': 'post_tag'}}}, None, None, tc))
    out.append(('administrator:widget-cloud-create', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'tag_cloud', 'sidebar': 'wp_inactive_widgets',
                 'instance': {'raw': {'title': 'New', 'count': True, 'taxonomy': 'nope'}}}, None, None, tc))
    out.append(('administrator:widget-cloud-form-data', 'administrator', 'PUT', widget + 'tag_cloud-2',
                {'form_data': 'widget-tag_cloud[2][title]=Posted&widget-tag_cloud[2][count]=on&widget-tag_cloud[2][taxonomy]=link_category'},
                None, None, tc))
    out.append(('administrator:widget-nav-get', 'administrator', 'GET', widget + 'nav_menu-2&context=edit',
                None, None, None, nm))
    out.append(('administrator:widget-nav-update', 'administrator', 'PUT', widget + 'nav_menu-2',
                {'instance': {'raw': {'title': ' <i>T</i> ', 'nav_menu': '2'}}}, None, None, nm))
    out.append(('administrator:widget-nav-create', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'nav_menu', 'sidebar': 'wp_inactive_widgets',
                 'instance': {'raw': {'title': '', 'nav_menu': 0}}}, None, None, nm))
    out.append(('administrator:widget-nav-form-data', 'administrator', 'PUT', widget + 'nav_menu-2',
                {'form_data': 'widget-nav_menu[2][title]=Posted&widget-nav_menu[2][nav_menu]=3'},
                None, None, nm))
    out.append(('administrator:widget-nav-get-nomenu', 'administrator', 'GET', widget + 'nav_menu-2&context=edit',
                None, None, None, seed_widget('nav_menu', "array('title' => 'T')")))
    out.append(('administrator:widget-type-encode-tag-cloud', 'administrator', 'POST',
                '/?rest_route=/wp/v2/widget-types/tag_cloud/encode',
                {'form_data': 'widget-tag_cloud[2][title]=Hi&widget-tag_cloud[2][taxonomy]=post_tag'}))
    out.append(('administrator:widget-type-encode-nav-menu', 'administrator', 'POST',
                '/?rest_route=/wp/v2/widget-types/nav_menu/encode',
                {'form_data': 'widget-nav_menu[2][title]=Hi&widget-nav_menu[2][nav_menu]=7'}))
    # WP_Widget_Text form() and update().
    tv = seed_widget('text', "array('title' => 'T\"x', 'text' => 'Hi & <b>you</b></textarea>', 'filter' => true, 'visual' => true)")
    tl = seed_widget('text', "array('title' => 'Old', 'text' => \"line1\\nline2 <b>\\\"q\\\"</b>\", 'filter' => false)")
    t4 = seed_widget('text', "array('title' => 'Four', 'text' => '<p>x</p>', 'filter' => 'content')")
    tn = seed_widget('text', "array('title' => 'Plain', 'text' => 'just text')")
    out.append(('administrator:widget-text-get-visual', 'administrator', 'GET', widget + 'text-2&context=edit',
                None, None, None, tv))
    out.append(('administrator:widget-text-get-visual-chrome', 'administrator', 'GET', widget + 'text-2&context=edit',
                None, 'chrome', None, tv))
    out.append(('administrator:widget-text-get-legacy', 'administrator', 'GET', widget + 'text-2&context=edit',
                None, None, None, tl))
    out.append(('administrator:widget-text-get-filter-content', 'administrator', 'GET', widget + 'text-2&context=edit',
                None, 'firefox', None, t4))
    out.append(('administrator:widget-text-get-plain', 'administrator', 'GET', widget + 'text-2&context=edit',
                None, None, None, tn))
    out.append(('administrator:widget-text-update', 'administrator', 'PUT', widget + 'text-2',
                {'instance': {'raw': {'title': ' <i>T</i> ', 'text': 'New <em>text</em>', 'filter': True}}},
                None, None, tv))
    out.append(('administrator:widget-text-update-visual-off', 'administrator', 'PUT', widget + 'text-2',
                {'instance': {'raw': {'title': 'T', 'text': 'a', 'visual': False}}}, None, None, tv))
    out.append(('administrator:widget-text-update-upgrade', 'administrator', 'PUT', widget + 'text-2',
                {'instance': {'raw': {'text': 'b'}}}, None, None, t4))
    out.append(('administrator:widget-text-create', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'text', 'sidebar': 'wp_inactive_widgets',
                 'instance': {'raw': {'title': 'New', 'text': 'Body', 'filter': 'content'}}}, None, None, tv))
    out.append(('administrator:widget-text-form-data', 'administrator', 'PUT', widget + 'text-2',
                {'form_data': 'widget-text[2][title]=Posted&widget-text[2][text]=Some+text&widget-text[2][filter]=on&widget-text[2][visual]=on'},
                None, None, tv))
    out.append(('administrator:widget-type-encode-text', 'administrator', 'POST',
                '/?rest_route=/wp/v2/widget-types/text/encode',
                {'form_data': 'widget-text[2][title]=Hi&widget-text[2][text]=A+b&widget-text[2][filter]=on'}))
    # WP_Widget_Media_{Audio,Video,Image,Gallery} form() and update(): instances
    # without media, so the widget renders empty.
    ma = seed_widget('media_audio', "array('title' => 'Au\"d', 'preload' => 'auto', 'loop' => true, 'mp3' => '')")
    mi = seed_widget('media_image', "array('title' => 'Im', 'size' => 'large', 'width' => 20, 'alt' => 'a\"lt', 'link_type' => 'none')")
    mv = seed_widget('media_video', "array('title' => 'Vi', 'content' => '<b>c</b>')")
    mg = seed_widget('media_gallery', "array('title' => 'Ga', 'ids' => array(900001, 900002), 'columns' => 4)")
    out.append(('administrator:widget-media-audio-get', 'administrator', 'GET', widget + 'media_audio-2&context=edit',
                None, None, None, ma))
    out.append(('administrator:widget-media-image-get', 'administrator', 'GET', widget + 'media_image-2&context=edit',
                None, None, None, mi))
    out.append(('administrator:widget-media-video-get', 'administrator', 'GET', widget + 'media_video-2&context=edit',
                None, None, None, mv))
    out.append(('administrator:widget-media-gallery-get', 'administrator', 'GET', widget + 'media_gallery-2&context=edit',
                None, None, None, mg))
    out.append(('administrator:widget-media-audio-update', 'administrator', 'PUT', widget + 'media_audio-2',
                {'instance': {'raw': {'title': ' <i>T</i> ', 'preload': 'bogus', 'loop': '', 'attachment_id': '-3',
                                      'ogg': 'javascript:x', 'extra': 'y'}}}, None, None, ma))
    out.append(('administrator:widget-media-audio-update-valid', 'administrator', 'PUT', widget + 'media_audio-2',
                {'instance': {'raw': {'preload': 'metadata', 'loop': 'false', 'attachment_id': '0', 'wav': ''}}},
                None, None, ma))
    out.append(('administrator:widget-media-video-update', 'administrator', 'PUT', widget + 'media_video-2',
                {'instance': {'raw': {'content': '<script>a()</script><b onclick="x">y</b>', 'title': 'N', 'loop': True,
                                      'preload': 'none'}}}, None, None, mv))
    out.append(('administrator:widget-media-image-update', 'administrator', 'PUT', widget + 'media_image-2',
                {'instance': {'raw': {'size': 'bogus', 'width': '12', 'height': 5, 'caption': '<script>x</script><b>c</b>',
                                      'alt': ' <i>al</i> ', 'link_type': 'file', 'link_url': 'http://example.com/a b',
                                      'image_classes': 'a  b %20c 0 d!', 'link_rel': ' noopener  noreferrer ',
                                      'link_target_blank': True, 'image_title': ' <b>t</b> '}}}, None, None, mi))
    out.append(('administrator:widget-media-image-update-invalid', 'administrator', 'PUT', widget + 'media_image-2',
                {'instance': {'raw': {'width': -4, 'height': 'abc', 'size': 'full', 'link_target_blank': 'maybe'}}},
                None, None, mi))
    out.append(('administrator:widget-media-gallery-update', 'administrator', 'PUT', widget + 'media_gallery-2',
                {'instance': {'raw': {'ids': [900005, 900005, '900006'], 'columns': 12, 'link_type': 'file',
                                      'orderby_random': 1, 'size': 'thumbnail'}}}, None, None, mg))
    out.append(('administrator:widget-media-gallery-update-columns', 'administrator', 'PUT', widget + 'media_gallery-2',
                {'instance': {'raw': {'ids': '900007, 900008', 'columns': '5', 'title': ' <u>G</u> '}}},
                None, None, mg))
    out.append(('administrator:widget-media-create', 'administrator', 'POST', '/?rest_route=/wp/v2/widgets',
                {'id_base': 'media_gallery', 'sidebar': 'wp_inactive_widgets',
                 'instance': {'raw': {'title': 'New', 'ids': [900009], 'columns': 2}}}, None, None, mg))
    out.append(('administrator:widget-media-form-data', 'administrator', 'PUT', widget + 'media_image-2',
                {'form_data': 'widget-media_image[2][title]=Posted&widget-media_image[2][alt]=Alt&widget-media_image[2][width]=30&widget-media_image[2][link_target_blank]=1'},
                None, None, mi))
    out.append(('administrator:widget-type-encode-media-audio', 'administrator', 'POST',
                '/?rest_route=/wp/v2/widget-types/media_audio/encode',
                {'form_data': 'widget-media_audio[2][title]=Hi&widget-media_audio[2][preload]=none&widget-media_audio[2][loop]=1'}))
    out.append(('administrator:widget-type-encode-media-gallery', 'administrator', 'POST',
                '/?rest_route=/wp/v2/widget-types/media_gallery/encode',
                {'form_data': 'widget-media_gallery[2][ids]=900001,900002&widget-media_gallery[2][columns]=3'}))
    # WP_REST_Widget_Types_Controller::encode_form_data().
    encode = '/?rest_route=/wp/v2/widget-types/'
    for name, id, body in [
            ('search-empty', 'search', {}),
            ('search-form-data', 'search', {'form_data': 'widget-search[2][title]=Hello <b>x</b>'}),
            ('archives-form-data', 'archives', {'form_data': 'widget-archives[3][title]=A&widget-archives[3][count]=1'}),
            ('categories-form-data', 'categories', {'form_data': 'widget-categories[1][title]=C&widget-categories[1][hierarchical]=on'}),
            ('recent-posts-form-data', 'recent-posts', {'form_data': 'widget-recent-posts[1][title]=RP&widget-recent-posts[1][number]=2'}),
            ('pages-form-data', 'pages', {'form_data': 'widget-pages[1][title]=P&widget-pages[1][sortby]=ID'}),
            ('meta-number', 'meta', {'number': 5, 'form_data': 'widget-meta[5][title]=M'}),
            ('block-form-data', 'block', {'form_data': 'widget-block[1][content]=<p>Block</p>'}),
            ('bad-hash', 'search', {'instance': {'encoded': 'YTowOnt9', 'hash': 'bad'}}),
            ('unknown', 'nonexistent', {}),
            ('bad-types', 'search', {'instance': 'x', 'form_data': 5})]:
        out.append((f'administrator:widget-type-encode-{name}', 'administrator', 'POST', f'{encode}{id}/encode', body))
    out.append(('editor:widget-type-encode-search', 'editor', 'POST', encode + 'search/encode',
                {'form_data': 'widget-search[2][title]=Hello'}))
    out.append(('anonymous:widget-type-encode-search', 'anonymous', 'POST', encode + 'search/encode',
                {'form_data': 'widget-search[2][title]=Hello'}))
    # Legacy widget preview page (WP_REST_Widget_Types_Controller::render).
    for name, id, body in [
            ('search', 'search', {}),
            ('search-instance', 'search', {'instance': {'encoded': 'YToxOntzOjU6InRpdGxlIjtzOjU6IkhlbGxvIjt9',
                                                        'hash': 'bad'}}),
            ('unknown', 'nonexistent', {}),
            ('bad-instance', 'search', {'instance': 'x'}),
            ('calendar', 'calendar', {}),
            ('archives', 'archives', {}),
            ('meta', 'meta', {}),
            ('pages', 'pages', {}),
            ('recent-posts', 'recent-posts', {}),
            ('tag-cloud', 'tag_cloud', {}),
            ('custom-html', 'custom_html', {}),
            ('block', 'block', {})]:
        out.append((f'administrator:widget-type-render-{name}', 'administrator', 'POST',
                    f'{encode}{id}/render', body))
    out.append(('editor:widget-type-render-search', 'editor', 'POST', encode + 'search/render', {}))
    out.append(('anonymous:widget-type-render-search', 'anonymous', 'POST', encode + 'search/render', {}))
    # Sidebar updates (WP_REST_Sidebars_Controller::update_item): widgets
    # moved into a sidebar leave the others; omitted ones go inactive.
    sidebar = '/?rest_route=/wp/v2/sidebars/'
    for role in ['administrator', 'editor', 'anonymous']:
        out.append((f'{role}:sidebar-update-inactive', role, 'PUT', sidebar + 'wp_inactive_widgets',
                    {'widgets': ['block-6', 'block-2']}))
    out.append(('administrator:sidebar-update-empty', 'administrator', 'PUT', sidebar + 'wp_inactive_widgets', {}))
    out.append(('administrator:sidebar-update-unknown-widgets', 'administrator', 'POST', sidebar + 'wp_inactive_widgets',
                {'widgets': ['block-99', 'nonexistent-3']}))
    out.append(('administrator:sidebar-update-list-string', 'administrator', 'PUT', sidebar + 'wp_inactive_widgets',
                {'widgets': 'block-6, block-2'}))
    out.append(('administrator:sidebar-update-fields', 'administrator', 'PUT',
                sidebar + 'wp_inactive_widgets&_fields=id,widgets', {'widgets': ['block-5']}))
    out.append(('administrator:batch-delete-widgets', 'administrator', 'POST', batch,
                {'requests': [{'method': 'DELETE', 'path': f'/wp/v2/widgets/block-{n}?force=true'} for n in (2, 5, 6)],
                 'validation': 'require-all-validate'}))
    # Settings writes (WP_REST_Settings_Controller::update_item): valid
    # updates, schema validation errors, null resets and the permission.
    settings = '/?rest_route=/wp/v2/settings'
    for role in ['administrator', 'editor', 'anonymous']:
        out.append((f'{role}:settings-update', role, 'POST', settings,
                    {'title': 'Saved title', 'posts_per_page': 7, 'use_smilies': False,
                     'default_comment_status': 'closed', 'default_post_format': 'aside',
                     'email': 'new-admin@example.org'}))
    out.append(('administrator:settings-update-strings', 'administrator', 'PUT', settings,
                {'posts_per_page': '12', 'use_smilies': 'false', 'start_of_week': '2.0'}))
    out.append(('administrator:settings-update-invalid-types', 'administrator', 'POST', settings,
                {'title': 5, 'posts_per_page': 'ten', 'use_smilies': '', 'start_of_week': 1.5,
                 'date_format': ['a'], 'page_on_front': True}))
    out.append(('administrator:settings-update-invalid-enum', 'administrator', 'POST', settings,
                {'default_ping_status': 'maybe', 'default_comment_status': 5}))
    out.append(('administrator:settings-update-invalid-email', 'administrator', 'POST', settings,
                {'email': 'not-an-email'}))
    out.append(('administrator:settings-update-null', 'administrator', 'POST', settings,
                {'title': None, 'posts_per_page': None, 'use_smilies': None}))
    out.append(('administrator:settings-update-null-unset', 'administrator', 'POST', settings,
                {'timezone': None}))
    out.append(('administrator:settings-update-fields', 'administrator', 'POST',
                settings + '&_fields=title,posts_per_page', {'description': 'Fields tagline'}))
    # Pattern category items (WP_REST_Terms_Controller).
    category = '/?rest_route=/wp/v2/wp_pattern_category/990101'
    for role in ['administrator', 'subscriber']:
        out.append((f'{role}:pattern-category-update', role, 'POST', category,
                    {'name': 'Renamed cat', 'description': 'About'}, None, None, [['eval', term]]))
        out.append((f'{role}:pattern-category-delete', role, 'DELETE', category + '&force=true', None, None, None,
                    [['eval', term]]))
    for role in ['administrator', 'anonymous']:
        get(f'{role}:pattern-category-get-missing', role, category)
    out.append(('administrator:sideload-not-registered', 'administrator', 'POST',
                f'/?rest_route=/wp/v2/media/{published}/sideload', {'image_size': 'thumbnail'}))
    for role in ['administrator', 'author', 'contributor']:
        out.append((f'{role}:localhost-screen-post-new', role, 'GET', '/wp-admin/post-new.php', None, None, 'localhost'))
        out.append((f'{role}:localhost-screen-post-new-chrome', role, 'GET', '/wp-admin/post-new.php', None, 'chrome', 'localhost'))
    out.append(('administrator:localhost-screen-edit-published-chrome', 'administrator', 'GET',
                f'/wp-admin/post.php?post={published}&action=edit', None, 'chrome', 'localhost'))
    out.append(('editor:localhost-screen-edit-page-chrome', 'editor', 'GET',
                f'/wp-admin/post.php?post={page}&action=edit', None, 'chrome', 'localhost'))
    out.append(('administrator:localhost-screen-post-new-chrome-136', 'administrator', 'GET', '/wp-admin/post-new.php', None,
                'chrome136', 'localhost'))
    out.append(('administrator:localhost-screen-post-new-firefox', 'administrator', 'GET', '/wp-admin/post-new.php', None,
                'firefox', 'localhost'))
    out.append(('subscriber:localhost-screen-post-new-chrome', 'subscriber', 'GET', '/wp-admin/post-new.php', None,
                'chrome', 'localhost'))
    # REST ISO8601 dates with timezone/fractional seconds and null date reset
    # (rest_parse_date / rest_get_date_with_gmt).
    out.append(('administrator:post-date-iso-z-ms', 'administrator', 'POST', '/?rest_route=/wp/v2/posts',
                {'title': 'Scheduled Z ms', 'status': 'future', 'date_gmt': '2030-06-15T12:34:56.789Z'}))
    out.append(('administrator:post-date-offset-tz', 'administrator', 'POST', '/?rest_route=/wp/v2/posts',
                {'title': 'Offset post', 'status': 'publish', 'date': '2026-05-01T14:30:00+02:00'},
                None, None, [['option', 'update', 'timezone_string', 'America/New_York']]))
    out.append(('administrator:flow-switch-scheduled-to-draft', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}',
         {'id': '{id}', 'title': 'Scheduled post', 'status': 'future', 'date_gmt': '2030-06-15T12:34:56.789Z'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}',
         {'id': '{id}', 'status': 'draft', 'date': None}),
        ('GET', '/?rest_route=/wp/v2/posts/{id}&context=edit', None),
    ]))
    out.append(('administrator:comment-date-iso-z-ms', 'administrator', 'POST', '/?rest_route=/wp/v2/comments',
                {'post': published, 'content': 'Dated comment', 'date_gmt': '2026-05-01T12:34:56.789Z'}))
    # Note mention notifications (wp_get_note_mentioned_user_ids, wp_notify_note_mentions,
    # wp_send_note_notification) and post-author note notifications, with captured mail checked.
    admin_id = data['users']['administrator']['id']
    editor_id = data['users']['editor']['id']
    author_id = data['users']['author']['id']
    subscriber_id = data['users']['subscriber']['id']
    out.append(('administrator:note-mention-editor', 'administrator', 'POST', '/?rest_route=/wp/v2/comments',
                {'post': published, 'type': 'note',
                 'content': f'Please check <span class="wp-note-mention user-{editor_id}">@wprs_editor</span> &amp; confirm.'}))
    out.append(('editor:note-mention-multi-and-postauthor', 'editor', 'POST', '/?rest_route=/wp/v2/comments',
                {'post': published, 'type': 'note',
                 'content': (f'Looping in <span class="wp-note-mention user-{admin_id}">@admin</span> '
                             f'<span class="wp-note-mention user-{editor_id}">@self</span> '
                             f'<span class="wp-note-mention user-{author_id}">@author</span> '
                             f'<span class="wp-note-mention user-{subscriber_id}">@sub</span>')}))
    out.append(('administrator:note-mention-notify-off', 'administrator', 'POST', '/?rest_route=/wp/v2/comments',
                {'post': published, 'type': 'note',
                 'content': f'Muted <span class="wp-note-mention user-{editor_id}">@wprs_editor</span>'},
                None, None, [['option', 'update', 'wp_notes_notify', '0']]))
    # post-new.php initial edits (post_title, content, excerpt) and
    # default_post_format / REST post format writes.
    get('administrator:screen-post-new-initial-edits', 'administrator',
        '/wp-admin/post-new.php?post_title=Hello+%26+%3Cb%3EWorld%3C%2Fb%3E&content=My+%22content%22&excerpt=My+excerpt')
    get('administrator:screen-page-new-initial-edits', 'administrator',
        '/wp-admin/post-new.php?post_type=page&post_title=My+Page&content=Page+body&excerpt=Ignored+excerpt')
    get('administrator:screen-post-new-zero-title', 'administrator',
        '/wp-admin/post-new.php?post_title=0&content=0&excerpt=0')
    out.append(('administrator:screen-post-new-default-format-image', 'administrator', 'GET',
                '/wp-admin/post-new.php', None, None, None,
                [['option', 'update', 'default_post_format', 'image']]))
    out.append(('administrator:screen-post-new-default-format-aside', 'administrator', 'GET',
                '/wp-admin/post-new.php', None, None, None,
                [['option', 'update', 'default_post_format', 'aside']]))
    out.append(('administrator:screen-page-new-default-format-image', 'administrator', 'GET',
                '/wp-admin/post-new.php?post_type=page', None, None, None,
                [['option', 'update', 'default_post_format', 'image']]))
    out.append(('administrator:flow-post-format-write', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}',
         {'id': '{id}', 'title': 'Image format post', 'status': 'publish', 'format': 'image'}),
        ('POST', '/?rest_route=/wp/v2/posts/{id}',
         {'id': '{id}', 'format': 'standard'}),
        ('GET', '/?rest_route=/wp/v2/posts/{id}&context=edit', None),
    ]))
    out.append(('administrator:flow-aside-post-list', 'administrator', 'FLOW', '/wp-admin/post-new.php', [
        ('POST', '/?rest_route=/wp/v2/posts/{id}',
         {'id': '{id}', 'title': 'Aside in All Posts', 'status': 'publish'}),
        ('GET', '/wp-admin/edit.php', None),
    ], None, None, [['option', 'update', 'default_post_format', 'aside']]))
    # REST widgets on a block theme (wp_render_widget + _wp_block_theme_register_classic_sidebars).
    out.append(('administrator:widgets-get-block-theme', 'administrator', 'GET',
                '/?rest_route=/wp/v2/widgets&context=edit', None))
    out.append(('administrator:widget-get-block-theme', 'administrator', 'GET',
                '/?rest_route=/wp/v2/widgets/block-2', None))
    classic_sidebars = (
        "set_theme_mod('wp_classic_sidebars', array("
        "'sidebar-1' => array("
        "'name' => 'Footer', 'id' => 'sidebar-1', 'description' => '', 'class' => '', "
        "'before_widget' => '<section id=\"%1$s\" class=\"widget %2$s\">', 'after_widget' => '</section>', "
        "'before_title' => '<h2 class=\"widget-title\">', 'after_title' => '</h2>', "
        "'before_sidebar' => '', 'after_sidebar' => '', 'show_in_rest' => false"
        ")));"
    )
    out.append(('administrator:widgets-get-block-theme-classic-sidebars', 'administrator', 'GET',
                '/?rest_route=/wp/v2/widgets&context=edit', None, None, None,
                [['eval', classic_sidebars]]))
    out.append(('administrator:widget-get-block-theme-classic-sidebars', 'administrator', 'GET',
                '/?rest_route=/wp/v2/widgets/block-2', None, None, None,
                [['eval', classic_sidebars]]))
    # Page single revision, single autosave, autosave creation, and revision
    # delete routes (WP_REST_Revisions_Controller and WP_REST_Autosaves_Controller).
    page_revision = data['revisions'][0] - 1 if data['revisions'] else 0
    get('administrator:page-revision', 'administrator',
        f'/?rest_route=/wp/v2/pages/{page}/revisions/{page_revision}&context=edit')
    get('administrator:page-revision-missing', 'administrator',
        f'/?rest_route=/wp/v2/pages/{page}/revisions/999999')
    get('administrator:page-autosave', 'administrator',
        f'/?rest_route=/wp/v2/pages/{page}/autosaves/{page_revision}&context=edit')
    out.append(('administrator:page-autosave-create', 'administrator', 'POST',
                f'/?rest_route=/wp/v2/pages/{page}/autosaves',
                {'id': page, 'title': 'Page autosave title', 'content': '<p>Page autosave</p>'}))
    for role in ['administrator', 'editor', 'subscriber', 'anonymous']:
        out.append((f'{role}:post-revision-delete', role, 'DELETE',
                    f'/?rest_route=/wp/v2/posts/{published}/revisions/{revision}&force=true', None))
    out.append(('administrator:post-revision-delete-missing-parent', 'administrator', 'DELETE',
                f'/?rest_route=/wp/v2/posts/999999/revisions/{revision}&force=true', None))
    out.append(('administrator:post-revision-delete-missing-revision', 'administrator', 'DELETE',
                f'/?rest_route=/wp/v2/posts/{published}/revisions/999999&force=true', None))
    out.append(('administrator:page-revision-delete', 'administrator', 'DELETE',
                f'/?rest_route=/wp/v2/pages/{page}/revisions/{page_revision}&force=true', None))
    out.append(('administrator:page-revision-delete-missing', 'administrator', 'DELETE',
                f'/?rest_route=/wp/v2/pages/{page}/revisions/999999&force=true', None))
    # Menu item PUT/PATCH updates and menu-items autosave routes
    # (WP_REST_Menu_Items_Controller + WP_REST_Autosaves_Controller).
    out.append(('administrator:menu-item-put', 'administrator', 'PUT',
                '/?rest_route=/wp/v2/menu-items/990312', {'title': 'Put title'},
                None, None, delete_setup))
    out.append(('administrator:menu-item-patch', 'administrator', 'PATCH',
                '/?rest_route=/wp/v2/menu-items/990312', {'title': 'Patch title'},
                None, None, delete_setup))
    menu_item_autosave = (
        "wp_set_current_user(1); "
        "_wp_put_post_revision(['ID' => 990312, 'post_title' => 'Saved menu autosave', "
        "'post_content' => '', 'post_excerpt' => ''], true);"
    )
    menu_autosave_setup = delete_setup + [['eval', menu_item_autosave]]
    out.append(('administrator:menu-item-autosaves-view', 'administrator', 'GET',
                '/?rest_route=/wp/v2/menu-items/990312/autosaves', None,
                None, None, menu_autosave_setup))
    out.append(('administrator:menu-item-autosaves-edit', 'administrator', 'GET',
                '/?rest_route=/wp/v2/menu-items/990312/autosaves&context=edit', None,
                None, None, menu_autosave_setup))
    out.append(('administrator:menu-item-autosave-item-edit', 'administrator', 'GET',
                '/?rest_route=/wp/v2/menu-items/990312/autosaves/1&context=edit', None,
                None, None, menu_autosave_setup))
    out.append(('administrator:menu-item-autosave-item-none', 'administrator', 'GET',
                '/?rest_route=/wp/v2/menu-items/990311/autosaves/1', None,
                None, None, delete_setup))
    out.append(('administrator:menu-item-autosave-create', 'administrator', 'POST',
                '/?rest_route=/wp/v2/menu-items/990311/autosaves', {'title': 'Autosaved link'},
                None, None, delete_setup))
    out.append(('administrator:menu-item-autosave-repeat', 'administrator', 'POST',
                '/?rest_route=/wp/v2/menu-items/990312/autosaves', {'title': 'Repeated link'},
                None, None, menu_autosave_setup))
    out.append(('administrator:menu-item-autosave-draft', 'administrator', 'POST',
                '/?rest_route=/wp/v2/menu-items/990314/autosaves', {'title': 'Draft link'},
                None, None, delete_setup))
    out.append(('administrator:menu-item-autosave-missing', 'administrator', 'POST',
                '/?rest_route=/wp/v2/menu-items/999999/autosaves', {'title': 'Missing'},
                None, None, delete_setup))
    out.append(('editor:menu-item-autosave-denied', 'editor', 'POST',
                '/?rest_route=/wp/v2/menu-items/990312/autosaves', {'title': 'Denied'},
                None, None, delete_setup))
    # WP_oEmbed_Controller (/oembed/1.0/embed and /oembed/1.0/proxy):
    # local posts, pages, static front page, password-protected posts,
    # featured images, image and video attachments, transient cache hits,
    # audio and video embed handlers, and offline/unmatched 404s.
    from urllib.parse import quote
    ref_base = instance.reference_base()
    oembed_media_setup = [['eval', (
        "wp_insert_post(['import_id' => 990341, 'post_type' => 'attachment', 'post_status' => 'inherit', "
        "'post_title' => 'Embed image', 'post_name' => 'embed-image', 'post_mime_type' => 'image/jpeg', "
        "'post_author' => 1, 'guid' => '" + ref_base + "/wp-content/uploads/2024/02/embed.jpg']); "
        "update_post_meta(990341, '_wp_attached_file', '2024/02/embed.jpg'); "
        "update_post_meta(990341, '_wp_attachment_metadata', ['width' => 800, 'height' => 600, "
        "'file' => '2024/02/embed.jpg', 'sizes' => ['medium' => ['file' => 'embed-300x225.jpg', "
        "'width' => 300, 'height' => 225, 'mime-type' => 'image/jpeg']]]); "
        "wp_insert_post(['import_id' => 990342, 'post_type' => 'attachment', 'post_status' => 'inherit', "
        "'post_title' => 'Embed video', 'post_name' => 'embed-video', 'post_mime_type' => 'video/mp4', "
        "'post_author' => 1, 'guid' => '" + ref_base + "/wp-content/uploads/2024/02/clip.mp4']); "
        "update_post_meta(990342, '_wp_attached_file', '2024/02/clip.mp4'); "
        "update_post_meta(990342, '_thumbnail_id', 990341); "
        f"update_post_meta({published}, '_thumbnail_id', 990341);"
    )]]
    oembed_embed = '/?rest_route=/oembed/1.0/embed&url='
    oembed_proxy = '/?rest_route=/oembed/1.0/proxy&url='
    get('anonymous:oembed-embed-post', 'anonymous',
        oembed_embed + quote(f'{ref_base}/?p={published}', safe=''))
    get('anonymous:oembed-embed-xml', 'anonymous',
        '/?rest_route=/oembed/1.0/embed&format=xml&url=' + quote(f'{ref_base}/?p={published}', safe=''))
    get('anonymous:oembed-embed-password', 'anonymous',
        oembed_embed + quote(f'{ref_base}/?p={ids["password"]}', safe=''))
    get('anonymous:oembed-embed-draft', 'anonymous',
        oembed_embed + quote(f'{ref_base}/?p={draft}', safe=''))
    get('anonymous:oembed-embed-non-embeddable', 'anonymous',
        oembed_embed + quote(f'{ref_base}/?p={styles}', safe=''))
    out.append(('anonymous:oembed-embed-front-page', 'anonymous', 'GET',
                oembed_embed + quote(f'{ref_base}/', safe=''), None, None, None,
                [['option', 'update', 'show_on_front', 'page'],
                 ['option', 'update', 'page_on_front', str(page)]]))
    out.append(('anonymous:oembed-embed-thumbnail', 'anonymous', 'GET',
                '/?rest_route=/oembed/1.0/embed&maxwidth=400&url=' + quote(f'{ref_base}/?p={published}', safe=''),
                None, None, None, oembed_media_setup))
    out.append(('anonymous:oembed-embed-image-attachment', 'anonymous', 'GET',
                oembed_embed + quote(f'{ref_base}/?attachment_id=990341', safe=''),
                None, None, None, oembed_media_setup))
    out.append(('anonymous:oembed-embed-video-attachment', 'anonymous', 'GET',
                oembed_embed + quote(f'{ref_base}/?attachment_id=990342', safe=''),
                None, None, None, oembed_media_setup))
    out.append(('administrator:oembed-proxy-thumbnail', 'administrator', 'GET',
                oembed_proxy + quote(f'{ref_base}/?p={published}', safe=''),
                None, None, None, oembed_media_setup))
    cached_proxy = (
        "$args = ['format' => 'json', 'maxwidth' => 600, 'discover' => true, "
        "'url' => 'https://example.org/cached-video']; "
        "set_transient('oembed_' . md5(serialize($args)), "
        "(object) ['type' => 'video', 'provider_name' => 'Cached Provider', "
        "'html' => '<iframe src=\"https://example.org/embed\"></iframe>'], DAY_IN_SECONDS);"
    )
    out.append(('administrator:oembed-proxy-cached', 'administrator', 'GET',
                oembed_proxy + quote('https://example.org/cached-video', safe=''),
                None, None, None, [['eval', cached_proxy]]))
    get('administrator:oembed-proxy-local-missing-no-discover', 'administrator',
        '/?rest_route=/oembed/1.0/proxy&discover=false&url=' + quote(f'{ref_base}/?p=999999', safe=''))
    get('administrator:oembed-proxy-external-not-found', 'administrator',
        oembed_proxy + quote('https://example.org/watch?v=1', safe=''))
    oembed_pretty_setup = [
        ['option', 'update', 'permalink_structure', '/%postname%/'],
        ['rewrite', 'flush'],
        ['eval', (
            "wp_insert_post(['import_id' => 990343, 'post_type' => 'post', 'post_status' => 'publish', "
            "'post_title' => 'Pretty oEmbed Post', 'post_name' => 'oembed-pretty-post', 'post_author' => 1]); "
            "wp_insert_post(['import_id' => 990344, 'post_type' => 'page', 'post_status' => 'publish', "
            "'post_title' => 'Pretty oEmbed Page', 'post_name' => 'oembed-pretty-page', 'post_author' => 1]);"
        )],
    ]
    out.append(('anonymous:oembed-embed-pretty-post', 'anonymous', 'GET',
                oembed_embed + quote(f'{ref_base}/oembed-pretty-post/', safe=''),
                None, None, None, oembed_pretty_setup))
    out.append(('anonymous:oembed-embed-pretty-page', 'anonymous', 'GET',
                oembed_embed + quote(f'{ref_base}/oembed-pretty-page/', safe=''),
                None, None, None, oembed_pretty_setup))
    out.append(('anonymous:oembed-embed-pretty-missing', 'anonymous', 'GET',
                oembed_embed + quote(f'{ref_base}/no-such-pretty-post/', safe=''),
                None, None, None, oembed_pretty_setup))
    # Content REST route coverage (posts, pages, categories, tags, comments,
    # users, block-types, block-renderer, plugins, icons).
    out.append(('administrator:post-put', 'administrator', 'PUT',
                f'/?rest_route=/wp/v2/posts/{published}', {'title': 'Put post title'}))
    out.append(('administrator:post-patch', 'administrator', 'PATCH',
                f'/?rest_route=/wp/v2/posts/{published}', {'title': 'Patch post title'}))
    out.append(('administrator:page-create', 'administrator', 'POST',
                '/?rest_route=/wp/v2/pages', {'title': 'Created page', 'status': 'draft'}))
    out.append(('administrator:page-post-update', 'administrator', 'POST',
                f'/?rest_route=/wp/v2/pages/{page}', {'title': 'Updated page'}))
    out.append(('administrator:page-put', 'administrator', 'PUT',
                f'/?rest_route=/wp/v2/pages/{page}', {'title': 'Put page title'}))
    out.append(('administrator:page-patch', 'administrator', 'PATCH',
                f'/?rest_route=/wp/v2/pages/{page}', {'title': 'Patch page title'}))
    cat_setup = [['eval', (
        "global $wpdb; $wpdb->insert($wpdb->terms, ['term_id' => 990351, 'name' => 'Temp cat', 'slug' => 'temp-cat']); "
        "$wpdb->insert($wpdb->term_taxonomy, ['term_taxonomy_id' => 990351, 'term_id' => 990351, "
        "'taxonomy' => 'category', 'description' => '', 'parent' => 0, 'count' => 0]); "
        "$wpdb->insert($wpdb->terms, ['term_id' => 990352, 'name' => 'Temp tag', 'slug' => 'temp-tag']); "
        "$wpdb->insert($wpdb->term_taxonomy, ['term_taxonomy_id' => 990352, 'term_id' => 990352, "
        "'taxonomy' => 'post_tag', 'description' => '', 'parent' => 0, 'count' => 0]); "
        "clean_term_cache([990351, 990352]);"
    )]]
    out.append(('administrator:category-create', 'administrator', 'POST',
                '/?rest_route=/wp/v2/categories', {'name': 'Created category'}))
    out.append(('administrator:category-post-update', 'administrator', 'POST',
                '/?rest_route=/wp/v2/categories/990351', {'name': 'Post cat'}, None, None, cat_setup))
    out.append(('administrator:category-put', 'administrator', 'PUT',
                '/?rest_route=/wp/v2/categories/990351', {'name': 'Put cat'}, None, None, cat_setup))
    out.append(('administrator:category-patch', 'administrator', 'PATCH',
                '/?rest_route=/wp/v2/categories/990351', {'name': 'Patch cat'}, None, None, cat_setup))
    out.append(('administrator:category-delete', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/categories/990351&force=true', None, None, None, cat_setup))
    out.append(('administrator:tag-create', 'administrator', 'POST',
                '/?rest_route=/wp/v2/tags', {'name': 'Created tag'}))
    out.append(('administrator:tag-post-update', 'administrator', 'POST',
                '/?rest_route=/wp/v2/tags/990352', {'name': 'Post tag'}, None, None, cat_setup))
    out.append(('administrator:tag-put', 'administrator', 'PUT',
                '/?rest_route=/wp/v2/tags/990352', {'name': 'Put tag'}, None, None, cat_setup))
    out.append(('administrator:tag-patch', 'administrator', 'PATCH',
                '/?rest_route=/wp/v2/tags/990352', {'name': 'Patch tag'}, None, None, cat_setup))
    out.append(('administrator:tag-delete', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/tags/990352&force=true', None, None, None, cat_setup))
    out.append(('administrator:comment-post-update', 'administrator', 'POST',
                '/?rest_route=/wp/v2/comments/1', {'content': 'Post updated comment'}))
    out.append(('administrator:comment-put', 'administrator', 'PUT',
                '/?rest_route=/wp/v2/comments/1', {'content': 'Put updated comment'}))
    out.append(('administrator:comment-patch', 'administrator', 'PATCH',
                '/?rest_route=/wp/v2/comments/1', {'content': 'Patch updated comment'}))
    out.append(('administrator:comment-delete', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/comments/1&force=true', None))
    sub_id = data['users']['subscriber']['id']
    out.append(('administrator:user-post-update', 'administrator', 'POST',
                f'/?rest_route=/wp/v2/users/{sub_id}', {'name': 'Post subscriber'}))
    out.append(('administrator:user-put', 'administrator', 'PUT',
                f'/?rest_route=/wp/v2/users/{sub_id}', {'name': 'Put subscriber'}))
    out.append(('administrator:user-patch', 'administrator', 'PATCH',
                f'/?rest_route=/wp/v2/users/{sub_id}', {'name': 'Patch subscriber'}))
    out.append(('administrator:user-delete', 'administrator', 'DELETE',
                f'/?rest_route=/wp/v2/users/{sub_id}&force=true&reassign=1', None))
    out.append(('administrator:users-me-post', 'administrator', 'POST',
                me, {'meta': {'persisted_preferences': {}}}))
    out.append(('administrator:users-me-patch', 'administrator', 'PATCH',
                me, {'meta': {'persisted_preferences': {}}}))
    out.append(('subscriber:users-me-delete', 'subscriber', 'DELETE',
                '/?rest_route=/wp/v2/users/me&force=true&reassign=1', None))
    get('administrator:block-types', 'administrator', '/?rest_route=/wp/v2/block-types&_fields=name')
    get('administrator:block-types-namespace', 'administrator', '/?rest_route=/wp/v2/block-types/core&_fields=name')
    get('administrator:block-type-item', 'administrator', '/?rest_route=/wp/v2/block-types/core/archives')
    get('administrator:block-renderer-get', 'administrator',
        f'/?rest_route=/wp/v2/block-renderer/core/archives&context=edit&post_id={published}')
    out.append(('administrator:block-renderer-post', 'administrator', 'POST',
                f'/?rest_route=/wp/v2/block-renderer/core/archives&context=edit',
                {'post_id': published, 'attributes': {'showPostCounts': True}}))
    get('subscriber:plugins-get', 'subscriber', '/?rest_route=/wp/v2/plugins')
    out.append(('administrator:plugins-create', 'administrator', 'POST',
                '/?rest_route=/wp/v2/plugins', {'slug': 'akismet'}))
    get('administrator:plugin-get', 'administrator', '/?rest_route=/wp/v2/plugins/missing/missing')
    out.append(('administrator:plugin-post', 'administrator', 'POST',
                '/?rest_route=/wp/v2/plugins/missing/missing', {'status': 'active'}))
    out.append(('administrator:plugin-put', 'administrator', 'PUT',
                '/?rest_route=/wp/v2/plugins/missing/missing', {'status': 'active'}))
    out.append(('administrator:plugin-patch', 'administrator', 'PATCH',
                '/?rest_route=/wp/v2/plugins/missing/missing', {'status': 'active'}))
    out.append(('administrator:plugin-delete', 'administrator', 'DELETE',
                '/?rest_route=/wp/v2/plugins/missing/missing', None))
    get('administrator:icons-all', 'administrator', '/?rest_route=/wp/v2/icons&_fields=name')
    get('administrator:icons-collection', 'administrator', '/?rest_route=/wp/v2/icons/core&_fields=name')
    get('administrator:icon-item', 'administrator', '/?rest_route=/wp/v2/icons/core/archive')
    get('administrator:icon-collections', 'administrator', '/?rest_route=/wp/v2/icon-collections')
    get('administrator:icon-collection-item', 'administrator', '/?rest_route=/wp/v2/icon-collections/core')
    out.append(('administrator:post-create', 'administrator', 'POST',
                '/?rest_route=/wp/v2/posts', {'title': 'Created post', 'status': 'draft'}))
    out.append(('administrator:post-post-update', 'administrator', 'POST',
                f'/?rest_route=/wp/v2/posts/{published}', {'title': 'Updated post'}))
    out.append(('administrator:post-delete', 'administrator', 'DELETE',
                f'/?rest_route=/wp/v2/posts/{published}&force=true', None))
    out.append(('administrator:page-delete', 'administrator', 'DELETE',
                f'/?rest_route=/wp/v2/pages/{page}&force=true', None))
    out.append(('administrator:media-put', 'administrator', 'PUT',
                '/?rest_route=/wp/v2/media/990341', {'title': 'Put media title'},
                None, None, oembed_media_setup))
    out.append(('administrator:media-patch', 'administrator', 'PATCH',
                '/?rest_route=/wp/v2/media/990341', {'title': 'Patch media title'},
                None, None, oembed_media_setup))
    # Permission matrix (SPEC M5): every role against the site-building routes.
    # Reads run for all six roles; writes run for the roles whose success path
    # is not covered above (a write that succeeds is proven by its own case).
    roles = ['administrator', 'editor', 'author', 'contributor', 'subscriber', 'anonymous']
    rr = '/?rest_route='
    tt, tp = 'twentytwentyfive//index', 'twentytwentyfive//header'
    reads = [
        ('templates', '/wp/v2/templates'), ('template', f'/wp/v2/templates/{tt}'),
        ('template-edit', f'/wp/v2/templates/{tt}&context=edit'),
        ('template-revisions', f'/wp/v2/templates/{tt}/revisions'),
        ('template-autosaves', f'/wp/v2/templates/{tt}/autosaves'),
        ('template-parts', '/wp/v2/template-parts'), ('template-part', f'/wp/v2/template-parts/{tp}'),
        ('template-part-revisions', f'/wp/v2/template-parts/{tp}/revisions'),
        ('navigation', '/wp/v2/navigation'), ('navigation-edit', '/wp/v2/navigation&context=edit'),
        ('navigation-item', '/wp/v2/navigation/999999'),
        ('menus', '/wp/v2/menus'), ('menu', '/wp/v2/menus/999999'), ('menu-items', '/wp/v2/menu-items'),
        ('menu-item', '/wp/v2/menu-items/999999'), ('menu-locations', '/wp/v2/menu-locations'),
        ('menu-location', '/wp/v2/menu-locations/primary'),
        ('sidebars', '/wp/v2/sidebars'), ('sidebar', '/wp/v2/sidebars/sidebar-1'),
        ('widgets', '/wp/v2/widgets'), ('widget', '/wp/v2/widgets/block-2'),
        ('widget-types', '/wp/v2/widget-types'), ('widget-type', '/wp/v2/widget-types/search'),
        ('settings', '/wp/v2/settings'), ('block-patterns', '/wp/v2/block-patterns/patterns'),
        ('block-pattern-categories', '/wp/v2/block-patterns/categories'),
        ('pattern-category', '/wp/v2/wp_pattern_category/999999'),
        ('blocks-item', '/wp/v2/blocks/999999'), ('block-types', '/wp/v2/block-types'),
        ('block-type', '/wp/v2/block-types/core/paragraph'),
        ('font-families', '/wp/v2/font-families'), ('font-family', '/wp/v2/font-families/999999'),
        ('font-faces', '/wp/v2/font-families/999999/font-faces'),
        ('font-collections', '/wp/v2/font-collections'),
        ('font-collection', '/wp/v2/font-collections/google-fonts'),
        ('global-styles-revisions', f'/wp/v2/global-styles/{styles}/revisions'),
        ('app-passwords', '/wp/v2/users/me/application-passwords'),
        ('app-passwords-user-1', '/wp/v2/users/1/application-passwords'),
        ('app-passwords-introspect', '/wp/v2/users/me/application-passwords/introspect'),
        ('plugins', '/wp/v2/plugins'), ('themes', '/wp/v2/themes'),
        ('navigation-fallback', '/wp-block-editor/v1/navigation-fallback'),
        ('site-health-background', '/wp-site-health/v1/tests/background-updates'),
        ('site-health-sizes', '/wp-site-health/v1/directory-sizes'),
        ('abilities', '/wp-abilities/v1/abilities'), ('icons', '/wp/v2/icons'),
        # context=edit on the collections and items that ignore or restrict it.
        ('template-parts-edit', '/wp/v2/template-parts&context=edit'),
        ('template-part-edit', f'/wp/v2/template-parts/{tp}&context=edit'),
        ('template-revisions-edit', f'/wp/v2/templates/{tt}/revisions&context=edit'),
        ('menus-edit', '/wp/v2/menus&context=edit'), ('menu-items-edit', '/wp/v2/menu-items&context=edit'),
        ('menu-location-edit', '/wp/v2/menu-locations/primary&context=edit'),
        ('sidebars-edit', '/wp/v2/sidebars&context=edit'), ('sidebar-edit', '/wp/v2/sidebars/sidebar-1&context=edit'),
        ('widgets-edit', '/wp/v2/widgets&context=edit'), ('widget-edit', '/wp/v2/widgets/block-2&context=edit'),
        ('widget-types-edit', '/wp/v2/widget-types&context=edit'),
        ('block-types-edit', '/wp/v2/block-types&context=edit'),
        ('block-type-edit', '/wp/v2/block-types/core/paragraph&context=edit'),
        ('pattern-categories-edit', '/wp/v2/wp_pattern_category&context=edit'),
        ('blocks-edit', '/wp/v2/blocks&context=edit'),
        ('font-families-edit', '/wp/v2/font-families&context=edit'),
        ('font-collections-edit', '/wp/v2/font-collections&context=edit'),
        ('themes-edit', '/wp/v2/themes&context=edit'),
        ('block-pattern-categories-edit', '/wp/v2/block-patterns/categories&context=edit'),
    ]
    for role in roles:
        for slug, path in reads:
            # The administrator's plugin list reads PHP plugin files (not ported).
            if slug == 'plugins' and role == 'administrator':
                continue
            get(f'{role}:matrix-{slug}', role, rr + path)
    # Routes that reach the network for a role that passes the check.
    for role in roles[1:]:
        # The administrator gets a ZIP (not ported; the harness decodes UTF-8).
        get(f'{role}:matrix-export', role, rr + '/wp-block-editor/v1/export')
        get(f'{role}:matrix-url-details', role, rr + '/wp-block-editor/v1/url-details&url=http%3A%2F%2Fexample.com')
        get(f'{role}:matrix-block-directory', role, rr + '/wp/v2/block-directory/search&term=x')
        # edit_posts roles reach wordpress.org (a 500 offline): only the denial is proven.
        if role in ('subscriber', 'anonymous'):
            get(f'{role}:matrix-pattern-directory', role, rr + '/wp/v2/pattern-directory/patterns')
    writes = [
        ('template-create', 'POST', '/wp/v2/templates',
         {'slug': 'matrix-template', 'theme': 'twentytwentyfive', 'title': 'T', 'status': 'publish'}),
        ('template-update', 'POST', f'/wp/v2/templates/{tt}', {'title': 'Matrix'}),
        ('template-autosave', 'POST', f'/wp/v2/templates/{tt}/autosaves', {'title': 'Matrix', 'content': 'x'}),
        ('template-part-autosave', 'POST', f'/wp/v2/template-parts/{tp}/autosaves', {'title': 'Matrix', 'content': 'x'}),
        ('template-delete', 'DELETE', f'/wp/v2/templates/{tt}&force=true', None),
        ('template-part-create', 'POST', '/wp/v2/template-parts',
         {'slug': 'matrix-part', 'theme': 'twentytwentyfive', 'title': 'P', 'area': 'header', 'status': 'publish'}),
        ('template-part-update', 'PUT', f'/wp/v2/template-parts/{tp}', {'title': 'Matrix'}),
        ('navigation-create', 'POST', '/wp/v2/navigation', {'title': 'Nav', 'status': 'publish'}),
        ('navigation-delete', 'DELETE', '/wp/v2/navigation/999999&force=true', None),
        ('menu-create', 'POST', '/wp/v2/menus', {'name': 'Matrix menu'}),
        ('menu-update', 'POST', '/wp/v2/menus/999999', {'name': 'Matrix menu'}),
        ('menu-delete', 'DELETE', '/wp/v2/menus/999999&force=true', None),
        ('menu-item-create', 'POST', '/wp/v2/menu-items', {'title': 'Item', 'status': 'publish', 'url': 'http://example.com'}),
        ('menu-item-delete', 'DELETE', '/wp/v2/menu-items/999999&force=true', None),
        ('widget-create', 'POST', '/wp/v2/widgets', {'id_base': 'block', 'sidebar': 'sidebar-1',
                                                      'instance': {'raw': {'content': '<p>M</p>'}}}),
        ('widget-delete', 'DELETE', '/wp/v2/widgets/block-2&force=true', None),
        ('sidebar-update', 'PUT', '/wp/v2/sidebars/sidebar-1', {'widgets': []}),
        ('settings-update', 'POST', '/wp/v2/settings', {'title': 'Matrix title'}),
        ('block-create', 'POST', '/wp/v2/blocks', {'title': 'B', 'content': '<p>x</p>', 'status': 'publish'}),
        ('block-delete', 'DELETE', '/wp/v2/blocks/999999&force=true', None),
        ('pattern-category-create', 'POST', '/wp/v2/wp_pattern_category', {'name': 'Matrix cat'}),
        ('pattern-category-delete', 'DELETE', '/wp/v2/wp_pattern_category/999999&force=true', None),
        ('font-family-create', 'POST', '/wp/v2/font-families', {'font_family_settings': '{}'}),
        ('font-family-delete', 'DELETE', '/wp/v2/font-families/999999&force=true', None),
        ('global-styles-update', 'POST', f'/wp/v2/global-styles/{styles}', {'title': 'Matrix'}),
        ('app-password-create', 'POST', '/wp/v2/users/1/application-passwords', {'name': 'Matrix'}),
        ('app-password-delete', 'DELETE', '/wp/v2/users/1/application-passwords', None),
    ]
    # The reads above can leave transients (the theme pattern cache) in the
    # reference; a setup step makes the first write carry them to the target.
    sync = [['option', 'get', 'blogname']]
    for role in roles[1:]:
        for slug, method, path, body in writes:
            first = role == roles[1] and slug == writes[0][0]
            out.append((f'{role}:matrix-{slug}', role, method, rr + path, body, None, None, sync if first else None))
    # Real-id matrix: the item routes against rows that exist (the 999999 rows
    # above only prove not-found), read and written by every role.
    real_setup = [['eval', (
        "foreach ([[990401, 'wp_block', 'Matrix block', '<!-- wp:paragraph --><p>M</p><!-- /wp:paragraph -->'], "
        "[990402, 'wp_navigation', 'Matrix navigation', '<!-- wp:page-list /-->'], "
        "[990404, 'wp_font_family', 'matrix', json_encode(['name' => 'Matrix', 'slug' => 'matrix', "
        "'fontFamily' => 'Matrix, sans-serif'])]] as $r) { "
        "wp_insert_post(['import_id' => $r[0], 'post_type' => $r[1], 'post_status' => 'publish', "
        "'post_title' => $r[2], 'post_name' => sanitize_title($r[2]), 'post_content' => $r[3], 'post_author' => 1]); } "
        "wp_insert_post(['import_id' => 990405, 'post_type' => 'wp_font_face', 'post_status' => 'publish', "
        "'post_parent' => 990404, 'post_title' => 'matrix-face', 'post_author' => 1, 'post_content' => "
        "json_encode(['fontFamily' => 'Matrix', 'fontStyle' => 'normal', 'fontWeight' => '400', "
        "'src' => 'https://example.org/matrix.woff2'])]); "
        "wp_insert_post(['import_id' => 990406, 'post_type' => 'wp_template', 'post_status' => 'publish', "
        "'post_title' => 'Matrix user', 'post_name' => 'matrix-user', 'post_content' => '<!-- wp:paragraph --><p>T</p><!-- /wp:paragraph -->', "
        "'post_author' => 1, 'tax_input' => ['wp_theme' => ['twentytwentyfive']]]);")],
        ['eval', menu], ['eval', item_php(990311, 990301, 'Matrix item', 1)], ['eval', term]]
    real_items = [
        ('block', '/wp/v2/blocks/990401', {'title': 'Edited'}),
        ('navigation', '/wp/v2/navigation/990402', {'title': 'Edited'}),
        ('menu', '/wp/v2/menus/990301', {'name': 'Edited'}),
        ('menu-item', '/wp/v2/menu-items/990311', {'title': 'Edited'}),
        ('pattern-category', '/wp/v2/wp_pattern_category/990101', {'name': 'Edited'}),
        ('font-family', '/wp/v2/font-families/990404', {'font_family_settings': json.dumps(
            {'name': 'Matrix', 'slug': 'matrix', 'fontFamily': 'Matrix, serif'})}),
        ('font-face', '/wp/v2/font-families/990404/font-faces/990405', None),
        ('user-template', '/wp/v2/templates/twentytwentyfive//matrix-user', {'title': 'Edited'}),
    ]
    for role in roles:
        for slug, path, update in real_items:
            for suffix, query in (('', ''), ('-edit', '&context=edit')):
                out.append((f'{role}:matrix-real-{slug}{suffix}', role, 'GET', rr + path + query, None,
                            None, None, real_setup))
            if role == 'anonymous':
                continue
            if update is not None:
                out.append((f'{role}:matrix-real-{slug}-update', role, 'POST', rr + path, update,
                            None, None, real_setup))
            out.append((f'{role}:matrix-real-{slug}-delete', role, 'DELETE', rr + path + '&force=true', None,
                        None, None, real_setup))
    return out


CHROME = ('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) '
          'Chrome/140.0.0.0 Safari/537.36')
FIREFOX = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:140.0) Gecko/20100101 Firefox/140.0'
SAFARI = ('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) '
          'Version/18.0 Safari/605.1.15')
CHROME_136 = CHROME.replace('Chrome/140.', 'Chrome/136.')
USER_AGENTS = {'chrome': CHROME, 'firefox': FIREFOX, 'safari': SAFARI, 'chrome136': CHROME_136}


def fetch_as(fetch, base, path, user, method, body, agent=None, host=None):
    headers = {}
    if agent:
        headers['User-Agent'] = USER_AGENTS[agent]
    if host:
        headers['Host'] = host
    if path.startswith('/wp-admin/'):
        # wp-admin screens authenticate with the `auth` cookie.
        if user.get('admin_cookie'):
            headers['Cookie'] = user['admin_cookie']
        return fetch(base, path, headers)
    if user['cookie']:
        headers['Cookie'] = user['cookie']
        headers['X-WP-Nonce'] = user['nonce']
    data = None
    if body is not None:
        data = json.dumps(body, ensure_ascii=False).encode()
        headers['Content-Type'] = 'application/json'
    if method == 'GET' and data is None:
        return fetch(base, path, headers)
    return fetch(base, path, headers, method, data)


def flow(fetch, origins, data, user, steps):
    """An editing session: open post-new.php on both sides at once, then
    send each REST save for the new auto-draft and fetch the front end.
    Returns the differences of every step and the last responses."""
    import re
    with ThreadPoolExecutor(2) as pool:
        futures = {side: pool.submit(fetch_as, fetch, origins[side], '/wp-admin/post-new.php', user, 'GET', None)
                   for side in origins}
        responses = {side: future.result() for side, future in futures.items()}
    diffs = [dict(d, step='post-new.php') for d in differences(*(normalized(align_post_lock(responses)[side]) for side in ('reference', 'wprs')))]
    found = re.search(r"id='post_ID' name='post_ID' value='(\d+)'", responses['reference']['body'])
    if not found:
        return diffs + [{'field': 'flow', 'diff': 'no auto-draft ID in the reference editor screen'}], responses
    post_id = found.group(1)
    for method, path, body in steps:
        path = path.replace('{id}', post_id)
        body = json.loads(json.dumps(body).replace('"{id}"', post_id).replace('{id}', post_id)) if body is not None else None
        actor = user if path.startswith(('/?rest_route=', '/wp-admin/')) else data['users']['anonymous']
        # Writes stamp the current time: both start on a later fixed second
        # (harness/fixed_clock.py). A front-end or REST GET writes nothing
        # dated and may share the previous step's second.
        fixed_clock.step(distinct=method != 'GET' or path.startswith('/wp-admin/'))
        with ThreadPoolExecutor(2) as pool:
            futures = {side: pool.submit(fetch_as, fetch, origins[side], path, actor, method, body) for side in origins}
            responses = {side: future.result() for side, future in futures.items()}
        diffs += [dict(d, step=f'{method} {path}') for d in differences(*(normalized(mask_lightbox_ids(align_post_lock(responses))[side]) for side in ('reference', 'wprs')))]
    return diffs, responses


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and not selected.startswith(PREFIX):
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / 'editor-fixture-checkpoint.json'
    prepared = local / 'editor-prepared-checkpoint.json'
    payload = local / 'editor-contract-private.json'
    admin_payload = local / 'editor-admin-private.json'
    state = local / 'editor-state-check.json'
    base = f'http://127.0.0.1:{port}'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')

    def snapshot(mode):
        native.wp('eval-file', str(root / 'harness/php/snapshot.php'), mode, str(state))
        return json.loads(state.read_text())

    for stale in (pristine, prepared, payload, admin_payload):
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
        # wp-admin sessions, and the state that keeps admin screens from
        # writing or calling remote services (admin_screens_check).
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        admin = json.loads(admin_payload.read_text())
        for role, user in admin['users'].items():
            data['users'][role]['admin_cookie'] = user['cookie']
        data['users']['anonymous']['admin_cookie'] = ''
        if not snapshot('transfer')['passed']:
            raise RuntimeError('Editor fixture transfer differs')
        with (local / 'editor-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError('Editor target exited; inspect editor-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Editor target did not become ready')
            origins = {'reference': instance.reference_base(), 'wprs': base}
            for request in requests(data):
                name, role, method, path, body = request[:5]
                agent = request[5] if len(request) > 5 else None
                host = request[6] if len(request) > 6 else None
                setup = request[7] if len(request) > 7 else None
                case_id = PREFIX + name
                if selected not in (None, PREFIX, case_id) and not (
                        selected.endswith('*') and case_id.startswith(selected[:-1])):
                    continue
                user = data['users'][role]
                # Editor screens write (auto-drafts, edit locks) and embed the
                # current time, so both sides start on a later fixed second
                # (harness/fixed_clock.py), as admin_screens_check does.
                screen = path.startswith('/wp-admin/')
                # A read with setup steps needs the same checkpoint and
                # transfer as a write.
                write = screen or method not in ('GET', 'OPTIONS') or bool(setup)
                diffs = []
                if write:
                    native.wp('eval-file', checkpoint_php, 'save', str(prepared))
                    if setup:
                        # WP-CLI steps on the reference, then carried to the
                        # target; the checkpoint restore below undoes both.
                        for step in setup:
                            native.wp(*step)
                        if not snapshot('transfer')['passed']:
                            raise RuntimeError('Editor case setup differs')
                    fixed_clock.step()
                    if ':note-mention-' in case_id:
                        mail_capture.reset()
                else:
                    # Read requests can still lazily populate timed transients
                    # (e.g. _site_transient_theme_roots on /wp/v2/themes), so
                    # keep both servers on the same whole second without
                    # waiting for a new one.
                    fixed_clock.step(distinct=False)
                try:
                    if method == 'FLOW':
                        diffs, responses = flow(fetch, origins, data, user, body)
                    elif screen or write:
                        with ThreadPoolExecutor(2) as pool:
                            futures = {side: pool.submit(fetch_as, fetch, origins[side], path, user, method, body, agent, host)
                                       for side in origins}
                            responses = {side: future.result() for side, future in futures.items()}
                    else:
                        responses = {side: fetch_as(fetch, origins[side], path, user, method, body, agent, host)
                                     for side in origins}
                    if method != 'FLOW':
                        diffs = differences(*(normalized(align_post_lock(responses)[side]) for side in ('reference', 'wprs')))
                        # The cross-origin isolation header is outside the
                        # shared header set; the editor screens must agree on it.
                        policy = {side: [v for k, v in responses[side]['headers'] if k.lower() == 'document-isolation-policy']
                                  for side in responses}
                        if policy['reference'] != policy['wprs']:
                            diffs.append({'field': 'document-isolation-policy', 'reference': policy['reference'],
                                          'wprs': policy['wprs']})
                    if write:
                        if ':note-mention-' in case_id:
                            diffs.extend(mail_capture.compare())
                        align_edit_locks(native)
                        after = snapshot('compare')
                        if not after['passed']:
                            diffs.append({'field': 'database-state', 'differences': after['differences']})
                finally:
                    if write:
                        native.wp('eval-file', checkpoint_php, 'restore', str(prepared))
                        if not snapshot('transfer')['passed']:
                            raise RuntimeError('Editor state restore differs')
                results.append({'id': case_id, 'kind': 'editor', 'path': path, 'passed': not diffs,
                                'differences': diffs, 'reference_status': responses['reference']['status'],
                                'wprs_status': responses['wprs']['status'],
                                **({'method': method} if method != 'GET' else {})})
        if not snapshot('compare')['passed']:
            raise RuntimeError('Editor reads changed the database state')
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
    return results


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case editor:<name>')
