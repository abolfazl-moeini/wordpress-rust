"""REST permission matrix (SPEC M5 exit) across every content route, method and role."""
from concurrent.futures import ThreadPoolExecutor
import json
import subprocess
import time

from compare import differences, normalized
import instance


SUITE = 'rest:permission-matrix'
ROLES = ('anonymous', 'subscriber', 'contributor', 'author', 'editor', 'administrator')

SETUP_PHP = r"""
$roles = ['administrator', 'editor', 'author', 'contributor', 'subscriber'];
$auth = [];
foreach ($roles as $role) {
    $user = $role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $role);
    if (!$user) { throw new RuntimeException('Missing role user: ' . $role); }
    $token = 'wprs-perm-matrix-' . $role . '-token-00000000';
    $tokens = get_user_meta($user->ID, 'session_tokens', true);
    if (!is_array($tokens)) { $tokens = []; }
    $tokens[hash('sha256', $token)] = [
        'expiration' => 2000000000,
        'ip' => '127.0.0.1',
        'ua' => 'wprs-harness',
        'login' => 1700000000,
    ];
    update_user_meta($user->ID, 'session_tokens', $tokens);
    $cookie_val = wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token);
    $cookie = LOGGED_IN_COOKIE . '=' . rawurlencode($cookie_val);
    wp_set_current_user($user->ID);
    $_COOKIE[LOGGED_IN_COOKIE] = $cookie_val;
    $nonce = wp_create_nonce('wp_rest');
    $auth[$role] = ['id' => (int)$user->ID, 'cookie' => $cookie, 'nonce' => $nonce];
}
$ids = get_option('wprs_fixture_ids', []);
$post_id = (int)$ids['second'];
$page_id = (int)$ids['page'];
$post_revs = wp_get_post_revisions($post_id, ['posts_per_page' => 1]);
$post_rev_id = $post_revs ? (int)reset($post_revs)->ID : 0;
if (!$post_rev_id) {
    $post_rev_id = (int)wp_save_post_revision($post_id);
}
$page_revs = wp_get_post_revisions($page_id, ['posts_per_page' => 1]);
$page_rev_id = $page_revs ? (int)reset($page_revs)->ID : 0;
if (!$page_rev_id) {
    $page_rev_id = (int)wp_save_post_revision($page_id);
}
$att_id = (int)$GLOBALS['wpdb']->get_var(
    "SELECT p.ID FROM {$GLOBALS['wpdb']->posts} p
     INNER JOIN {$GLOBALS['wpdb']->postmeta} pm ON pm.post_id = p.ID AND pm.meta_key = '_wp_attachment_metadata'
     WHERE p.post_type='attachment' ORDER BY p.ID LIMIT 1"
);
$att_url = $att_id ? wp_get_attachment_url($att_id) : 'http://example.test/x.png';
$comment_id = (int)$GLOBALS['wpdb']->get_var("SELECT comment_ID FROM {$GLOBALS['wpdb']->comments} WHERE comment_approved='1' ORDER BY comment_ID LIMIT 1");
$cat = term_exists('wprs-category', 'category');
$tag = term_exists('wprs-tag', 'post_tag');
$menu_item_id = (int)$GLOBALS['wpdb']->get_var("SELECT ID FROM {$GLOBALS['wpdb']->posts} WHERE post_type='nav_menu_item' ORDER BY ID LIMIT 1");
if (!$menu_item_id) {
    $menu = wp_get_nav_menus(['number' => 1]);
    $menu_id = $menu ? (int)$menu[0]->term_id : (int)wp_create_nav_menu('wprs-perm-menu');
    $menu_item_id = (int)wp_update_nav_menu_item($menu_id, 0, [
        'menu-item-title' => 'Perm Matrix Item',
        'menu-item-url' => home_url('/'),
        'menu-item-status' => 'publish',
    ]);
}
echo json_encode([
    'auth' => $auth,
    'ids' => [
        'post' => $post_id,
        'post_url' => get_permalink($post_id),
        'post_rev' => $post_rev_id,
        'page' => $page_id,
        'page_rev' => $page_rev_id,
        'media' => $att_id,
        'media_url' => $att_url,
        'comment' => $comment_id,
        'category' => (int)$cat['term_id'],
        'tag' => (int)$tag['term_id'],
        'menu_item' => $menu_item_id,
        'editor' => $auth['editor']['id'],
    ],
]);
"""


def route_specs(ids):
    post = ids['post']
    post_rev = ids['post_rev']
    page = ids['page']
    page_rev = ids['page_rev']
    media = ids['media']
    media_url = ids['media_url']
    comment = ids['comment']
    cat = ids['category']
    tag = ids['tag']
    menu_item = ids['menu_item']
    editor = ids['editor']
    post_url = ids['post_url']

    return [
        # Discovery, index, batch, oembed
        ('root', '/', [('GET', None)]),
        ('wp-v2', '/wp/v2', [('GET', None)]),
        ('batch', '/batch/v1', [('POST', {'requests': [{'method': 'GET', 'path': '/wp/v2/posts'}]})]),
        ('oembed-index', '/oembed/1.0', [('GET', None)]),
        ('oembed-embed', f'/oembed/1.0/embed&url={post_url}', [('GET', None)]),
        ('oembed-proxy', '/oembed/1.0/proxy&url=https://example.test/', [('GET', None)]),
        # Posts
        ('posts', '/wp/v2/posts', [('GET', None), ('POST', {})]),
        ('post-item', f'/wp/v2/posts/{post}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', None),
        ]),
        ('post-revisions', f'/wp/v2/posts/{post}/revisions', [('GET', None)]),
        ('post-revision-item', f'/wp/v2/posts/{post}/revisions/{post_rev}', [('GET', None), ('DELETE', {'force': True})]),
        ('post-autosaves', f'/wp/v2/posts/{post}/autosaves', [('GET', None), ('POST', {})]),
        ('post-autosave-item', f'/wp/v2/posts/{post}/autosaves/{post_rev}', [('GET', None)]),
        # Pages
        ('pages', '/wp/v2/pages', [('GET', None), ('POST', {})]),
        ('page-item', f'/wp/v2/pages/{page}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', None),
        ]),
        ('page-revisions', f'/wp/v2/pages/{page}/revisions', [('GET', None)]),
        ('page-revision-item', f'/wp/v2/pages/{page}/revisions/{page_rev}', [('GET', None), ('DELETE', {'force': True})]),
        ('page-autosaves', f'/wp/v2/pages/{page}/autosaves', [('GET', None), ('POST', {})]),
        ('page-autosave-item', f'/wp/v2/pages/{page}/autosaves/{page_rev}', [('GET', None)]),
        # Media
        ('media', f'/wp/v2/media&include={media}', [('GET', None), ('POST', {})]),
        ('media-item', f'/wp/v2/media/{media}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', {'force': True}),
        ]),
        ('media-post-process', f'/wp/v2/media/{media}/post-process', [('POST', {'action': 'create-image-subsizes'})]),
        ('media-edit', f'/wp/v2/media/{media}/edit', [
            ('POST', {'src': media_url, 'modifiers': [{'type': 'rotate', 'args': {'angle': 90}}]}),
        ]),
        # Menu items
        ('menu-items', '/wp/v2/menu-items', [('GET', None), ('POST', {'title': 'Perm Test'})]),
        ('menu-item', f'/wp/v2/menu-items/{menu_item}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', {'force': True}),
        ]),
        ('menu-item-autosaves', f'/wp/v2/menu-items/{menu_item}/autosaves', [('GET', None), ('POST', {})]),
        ('menu-item-autosave-item', f'/wp/v2/menu-items/{menu_item}/autosaves/{menu_item}', [('GET', None)]),
        # Types, statuses, taxonomies
        ('types', '/wp/v2/types', [('GET', None)]),
        ('type-item', '/wp/v2/types/post', [('GET', None)]),
        ('statuses', '/wp/v2/statuses', [('GET', None)]),
        ('status-item', '/wp/v2/statuses/publish', [('GET', None)]),
        ('taxonomies', '/wp/v2/taxonomies', [('GET', None)]),
        ('taxonomy-item', '/wp/v2/taxonomies/category', [('GET', None)]),
        # Terms
        ('categories', '/wp/v2/categories', [('GET', None), ('POST', {})]),
        ('category-item', f'/wp/v2/categories/{cat}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', {'force': True}),
        ]),
        ('tags', '/wp/v2/tags', [('GET', None), ('POST', {})]),
        ('tag-item', f'/wp/v2/tags/{tag}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', {'force': True}),
        ]),
        # Users
        ('users', '/wp/v2/users', [('GET', None), ('POST', {})]),
        ('user-item', f'/wp/v2/users/{editor}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', {'force': True, 'reassign': 1}),
        ]),
        ('user-me', '/wp/v2/users/me', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', {'force': True, 'reassign': 1}),
        ]),
        # Comments
        ('comments', '/wp/v2/comments', [('GET', None), ('POST', {})]),
        ('comment-item', f'/wp/v2/comments/{comment}', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', None),
        ]),
        # Search
        ('search', '/wp/v2/search', [('GET', None)]),
        # Block renderer, block types, themes, plugins, icons
        ('block-renderer', '/wp/v2/block-renderer/core/latest-posts', [('GET', None), ('POST', {})]),
        ('block-types', '/wp/v2/block-types', [('GET', None)]),
        ('block-types-ns', '/wp/v2/block-types/core', [('GET', None)]),
        ('block-type-item', '/wp/v2/block-types/core/paragraph', [('GET', None)]),
        ('themes', '/wp/v2/themes', [('GET', None)]),
        ('theme-item', '/wp/v2/themes/twentytwentyfive', [('GET', None)]),
        ('plugins', '/wp/v2/plugins', [('GET', None), ('POST', {})]),
        ('plugin-item', '/wp/v2/plugins/wprs-missing/main', [
            ('GET', None), ('POST', {}), ('PUT', {}), ('PATCH', {}), ('DELETE', None),
        ]),
        ('icons', '/wp/v2/icons', [('GET', None)]),
        ('icons-ns', '/wp/v2/icons/core', [('GET', None)]),
        ('icon-item', '/wp/v2/icons/core/archive', [('GET', None)]),
        ('icon-collections', '/wp/v2/icons/collections', [('GET', None)]),
        ('icon-collection-item', '/wp/v2/icons/collections/core', [('GET', None)]),
    ]


def cases(native, root, local, binary, config, selected, fetch):
    if selected is not None and selected != SUITE and not selected.startswith(f'{SUITE}:'):
        return []

    checkpoint = local / 'rest-perm-matrix-fixture-checkpoint.json'
    state = local / 'rest-perm-matrix-state.json'

    def wp_check(script, mode, file):
        native.wp('eval-file', str(root / 'harness/php' / script), mode, str(file))

    info = json.loads(native.wp('eval', SETUP_PHP))
    auth = info['auth']
    specs = route_specs(info['ids'])
    programs = []
    for route_name, route_path, methods in specs:
        case_id = f'{SUITE}:{route_name}'
        if selected in (None, SUITE, case_id):
            programs.append((route_name, route_path, methods))
    if not programs:
        return []

    wp_check('rest-write-state.php', 'save', checkpoint)
    wp_check('snapshot.php', 'transfer', state)
    if not json.loads(state.read_text())['passed']:
        raise RuntimeError('REST permission matrix initial transfer differs')

    target = instance.wprs_base()
    reference = instance.reference_base()
    native.available(instance.ports()[1])
    results = []
    dirty = False

    with (local / 'rest-perm-matrix-server.log').open('w') as log:
        server = subprocess.Popen([str(binary), 'serve', '--config', str(config),
                                   '--listen', instance.wprs_listen()], cwd=root, stdout=log, stderr=log)
        try:
            for _ in range(100):
                if server.poll() is not None:
                    break
                try:
                    if fetch(target, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            if server.poll() is not None or fetch(target, '/__wprs/health')['status'] != 200:
                raise RuntimeError('REST permission matrix target did not start; inspect rest-perm-matrix-server.log')

            for route_name, route_path, methods in programs:
                errors = []
                for method, payload in methods:
                    for role in ROLES:
                        headers = {}
                        if role != 'anonymous':
                            headers = {
                                'Cookie': auth[role]['cookie'],
                                'X-WP-Nonce': auth[role]['nonce'],
                            }
                        body = None
                        if payload is not None:
                            headers['Content-Type'] = 'application/json'
                            body = json.dumps(payload).encode('utf-8')
                        path = f'/?rest_route={route_path}'
                        if method != 'GET':
                            # Both servers answer at once. Matching replies are a pass as
                            # they are; only a mismatch (a second boundary falling between
                            # the two answers, say) is repeated on a fresh state with both
                            # requests aligned to the start of a second.
                            for aligned in (False, True):
                                with ThreadPoolExecutor(2) as pool:
                                    if aligned:
                                        time.sleep(1.05 - time.time() % 1)
                                    replies = [pool.submit(fetch, base, path, headers, method, body)
                                               for base in (reference, target)]
                                    raw_expected, raw_actual = [reply.result() for reply in replies]
                                if aligned:
                                    break
                                try:
                                    first = not differences(normalized(raw_expected), normalized(raw_actual))
                                except Exception:
                                    first = False
                                if first:
                                    break
                                if raw_expected['status'] < 400 or raw_actual['status'] < 400:
                                    dirty = True
                                    wp_check('rest-write-state.php', 'restore', checkpoint)
                                    wp_check('rest-write-state.php', 'save', checkpoint)
                                    wp_check('snapshot.php', 'transfer', state)
                                    dirty = False
                        else:
                            raw_expected = fetch(reference, path, headers, method, body)
                            raw_actual = fetch(target, path, headers, method, body)
                        try:
                            expected = normalized(raw_expected)
                            actual = normalized(raw_actual)
                        except Exception as exc:
                            errors.append({
                                'method': method,
                                'role': role,
                                'error': f'{type(exc).__name__}: {exc}',
                                'expected_status': raw_expected['status'],
                                'expected_body_prefix': raw_expected['body'][:200],
                                'actual_status': raw_actual['status'],
                                'actual_body_prefix': raw_actual['body'][:200],
                            })
                            continue
                        if route_name == 'plugins' and method == 'GET' and expected['status'] == 200 and actual['status'] == 200:
                            # wprs intentionally ignores PHP plugin files and returns an empty compiled-in catalog.
                            diffs = [] if isinstance(actual['body'], list) else [{'field': 'body', 'diff': 'expected list'}]
                        else:
                            diffs = differences(expected, actual)
                        if diffs:
                            errors.append({
                                'method': method,
                                'role': role,
                                'expected_status': expected['status'],
                                'actual_status': actual['status'],
                                'differences': diffs[:5],
                            })
                        if method != 'GET' and (expected['status'] < 400 or actual['status'] < 400):
                            dirty = True
                            wp_check('rest-write-state.php', 'restore', checkpoint)
                            wp_check('rest-write-state.php', 'save', checkpoint)
                            wp_check('snapshot.php', 'transfer', state)
                            dirty = False
                results.append({
                    'id': f'{SUITE}:{route_name}',
                    'kind': 'state',
                    'passed': not errors,
                    'differences': errors,
                })
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()
            if dirty:
                wp_check('rest-write-state.php', 'restore', checkpoint)
                wp_check('snapshot.php', 'transfer', state)
            checkpoint.unlink(missing_ok=True)
    return results
