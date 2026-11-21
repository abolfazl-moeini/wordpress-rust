"""Classic nav-menus.php actions against the pinned PHP core."""
import html
import json
import os
import re
import subprocess
import time
from urllib.parse import urlencode

import fixed_clock
import instance
from admin_terms_check import send


SCREEN = '/wp-admin/nav-menus.php'
REFERRER = '/wp-admin/nav-menus.php?updated=1'
BAD_NONCE = '0123456789'
CASES = [
    ('add-menu-item', '', {'action': 'add-menu-item', 'menu': '12',
                          'menu-item[-1][menu-item-type]': 'custom',
                          'menu-settings-column-nonce': BAD_NONCE,
                          '_wp_http_referer': REFERRER}),
    ('move-up-menu-item', '?action=move-up-menu-item&menu=12&menu-item=42', None),
    ('move-down-menu-item', '?action=move-down-menu-item&menu=12&menu-item=42'
                            '&_wpnonce=' + BAD_NONCE, None),
    ('delete-menu-item', '?action=delete-menu-item&menu-item=42&_wpnonce=' + BAD_NONCE, None),
    ('delete', '?action=delete&menu=12', None),
    ('delete_menus', '', {'action': 'delete_menus', 'delete_menus[]': '12', '_wpnonce': BAD_NONCE}),
    ('delete_menus-query', '?action=delete_menus&delete_menus%5B%5D=12', None),
    ('update', '', {'action': 'update', 'menu': '0', 'menu-name': 'Example',
                    'update-nav-menu-nonce': BAD_NONCE}),
    ('post-overrides-get', '?action=edit&menu=12',
     {'action': 'update', 'menu': '31', 'update-nav-menu-nonce': BAD_NONCE}),
]
ITEM_CASES = {'remove-item-link': 'GET', 'remove-item-form': 'POST'}


def cases(native, root, local, binary, config, selected, fetch):
    wanted = [(f'admin:nav-menus:{name}', query, form) for name, query, form in CASES
              if selected is None or selected == f'admin:nav-menus:{name}']
    item_writes = [(f'admin:nav-menus:{name}', method) for name, method in ITEM_CASES.items()
              if selected is None or selected == f'admin:nav-menus:{name}']
    menu_writes = [(f'admin:nav-menus:{name}', method) for name, method in (
        ('remove-menu-link', 'GET'), ('remove-menu-form', 'POST'), ('remove-last-menu', 'GET'),
    ) if selected is None or selected == f'admin:nav-menus:{name}']
    if not wanted and not item_writes and not menu_writes:
        return []

    port = instance.ports()[1]
    native.available(port)
    base = f'http://127.0.0.1:{port}'
    checkpoint = local / 'nav-menus-fixture-checkpoint.json'
    payload = local / 'nav-menus-private.json'
    state = local / 'nav-menus-state.json'
    classic_config = local / 'nav-menus-config-private.json'
    restore = root / 'harness/php/rest-write-state.php'
    snapshot = root / 'harness/php/snapshot.php'
    # The smoke fixture needs classic menu support.
    # Use Twenty Twenty-One when installed, or supply that support offline.
    theme = native.SITE / 'wp-content/themes/twentytwentyone'
    temporary_theme = not theme.exists()
    native.wp('eval-file', str(restore), 'save', str(checkpoint))
    try:
        if temporary_theme:
            theme.mkdir()
            (theme / 'style.css').write_text('/* Theme Name: Twenty Twenty-One */\n')
            (theme / 'index.php').touch()
            (theme / 'functions.php').write_text("""<?php
                add_action('after_setup_theme', function () {
                    register_nav_menus(['primary' => 'Primary menu', 'footer' => 'Secondary menu']);
                    add_theme_support('post-formats', ['link', 'aside', 'gallery', 'image',
                        'quote', 'status', 'video', 'audio', 'chat']);
                    add_theme_support('custom-background', ['default-color' => 'd1e4dd']);
                    add_theme_support('editor-styles');
                });
                add_action('widgets_init', function () {
                    register_sidebar(['id' => 'sidebar-1', 'name' => 'Footer']);
                });
            """)
        native.wp('theme', 'activate', theme.name)
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(payload))
        cookie = json.loads(payload.read_text())['users']['administrator']['cookie']
        if item_writes:
            native.wp('eval', """
                $menu = wp_create_nav_menu('Removal test menu');
                if (is_wp_error($menu)) { throw new RuntimeException($menu->get_error_message()); }
                update_user_meta(1, 'nav_menu_recently_edited', $menu);
                foreach (['First link', 'Second link'] as $title) {
                    $item = wp_update_nav_menu_item($menu, 0, [
                        'menu-item-title' => $title, 'menu-item-url' => 'https://example.test/',
                        'menu-item-type' => 'custom', 'menu-item-status' => 'publish',
                    ]);
                    if (is_wp_error($item)) { throw new RuntimeException($item->get_error_message()); }
                }
            """)
        menu_ids = {}
        for case_id, method in menu_writes:
            if case_id.endswith(':remove-last-menu'):
                location = 'retired-menu-location'
            else:
                location = 'primary' if method == 'GET' else 'footer'
            menu_id = native.wp('eval', f"""
                $menu = wp_create_nav_menu('{case_id}');
                if (is_wp_error($menu)) {{ throw new RuntimeException($menu->get_error_message()); }}
                $item = wp_update_nav_menu_item($menu, 0, [
                    'menu-item-title' => 'Link removed with its menu',
                    'menu-item-url' => 'https://example.test/',
                    'menu-item-type' => 'custom', 'menu-item-status' => 'publish',
                ]);
                if (is_wp_error($item)) {{ throw new RuntimeException($item->get_error_message()); }}
                $locations = get_nav_menu_locations();
                $locations['{location}'] = $menu;
                set_theme_mod('nav_menu_locations', $locations);
                echo $menu;
            """)
            menu_ids[case_id] = int(menu_id)
        native.wp('eval-file', str(snapshot), 'transfer', str(state))
        if not json.loads(state.read_text())['passed']:
            raise RuntimeError('Nav menus fixture transfer differs')

        native.private_file(classic_config,
                            '[themes]\ninstalled = ["twentytwentyone"]\n' + config.read_text())
        with (local / 'nav-menus-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(classic_config),
                                       '--root', str(root), '--listen', f'127.0.0.1:{port}'],
                                      cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            try:
                for _ in range(100):
                    if server.poll() is not None:
                        raise RuntimeError('Nav menus target exited; inspect nav-menus-server.log')
                    try:
                        if fetch(base, '/__wprs/health')['status'] == 200:
                            break
                    except OSError:
                        pass
                    time.sleep(.05)
                else:
                    raise RuntimeError('Nav menus target did not become ready')
                results = []
                for case_id, query, form in wanted:
                    headers = {'Cookie': cookie}
                    method, body = 'GET', None
                    if form is not None:
                        method, body = 'POST', urlencode(form).encode()
                        headers['Content-Type'] = 'application/x-www-form-urlencoded'
                    errors, stable = send(fetch, base, SCREEN + query, headers, method, body,
                                          distinct=False, same_second=False)
                    results.append({'id': case_id, 'kind': 'admin', 'passed': stable and not errors,
                                    'path': SCREEN, 'differences': errors})
                native.wp('eval-file', str(snapshot), 'compare', str(state))
                if not json.loads(state.read_text())['passed']:
                    raise RuntimeError('Nav menus refusal state differs')
                for case_id, method in item_writes:
                    results.append(remove_item(fetch, base, local, cookie, case_id, method))
                for case_id, method in menu_writes:
                    target = menu_ids[case_id]
                    if case_id.endswith(':remove-last-menu'):
                        existing = native.wp(
                            'eval', 'echo implode(" ", wp_list_pluck(wp_get_nav_menus(), "term_id"));',
                        ).split()
                        ids = [int(menu) for menu in existing if int(menu) != target] + [target]
                    else:
                        ids = [target]
                    results.append(remove_menus(fetch, base, local, cookie, case_id, method, ids))
                if item_writes or menu_writes:
                    native.wp('eval-file', str(snapshot), 'compare', str(state))
                    snapshot_result = json.loads(state.read_text())
                    if not snapshot_result['passed']:
                        raise RuntimeError(f"Nav menu deletion state differs: {snapshot_result['differences']}")
                return results
            finally:
                server.terminate()
                server.wait(timeout=10)
    finally:
        native.wp('eval-file', str(restore), 'restore', str(checkpoint))
        native.wp('eval-file', str(snapshot), 'transfer', str(state))
        payload.unlink(missing_ok=True)
        classic_config.unlink(missing_ok=True)
        if temporary_theme:
            for name in ('style.css', 'index.php', 'functions.php'):
                (theme / name).unlink(missing_ok=True)
            theme.rmdir()


def remove_item(fetch, base, local, cookie, case_id, method):
    headers = {'Cookie': cookie}
    dump = local / case_id.replace(':', '-')
    errors, _ = send(fetch, base, SCREEN, headers, dump=dump,
                     distinct=False, same_second=False)
    body = dump.with_suffix('.reference.html').read_text()
    link = re.search(r'<a [^>]*href="[^"]*nav-menus\.php\?(action=delete-menu-item[^"]+)"', body)
    if link is None:
        raise RuntimeError('Reference menu item has no Remove link')
    query = html.unescape(link[1])
    target = SCREEN + '?' + query
    form = None
    if method == 'POST':
        headers['Content-Type'] = 'application/x-www-form-urlencoded'
        target = SCREEN + '?action=edit'
        form = query.encode()
    for step, path, verb, data in (
        ('delete', target, method, form),
        ('repeat', target, method, form),
        ('reopen', SCREEN, 'GET', None),
    ):
        diff, _ = send(fetch, base, path, headers, verb, data, dump=local / (dump.name + '-' + step),
                       distinct=False, same_second=False)
        errors.extend({**error, 'diff': f"{step}: {error['diff']}"} for error in diff)
    return {'id': case_id, 'kind': 'admin', 'passed': not errors,
            'path': SCREEN, 'differences': errors}


def remove_menus(fetch, base, local, cookie, case_id, method, ids):
    headers = {'Cookie': cookie}
    if method == 'POST':
        headers['Content-Type'] = 'application/x-www-form-urlencoded'
    errors = []
    for menu in ids:
        dump = local / f"{case_id.replace(':', '-')}-{menu}"
        diff, _ = send(fetch, base, f'{SCREEN}?action=edit&menu={menu}', headers, dump=dump,
                       distinct=False, same_second=False)
        errors.extend(diff)
        body = dump.with_suffix('.reference.html').read_text()
        link = re.search(r'<a class="submitdelete deletion menu-delete" href="[^"]*nav-menus\.php\?(action=delete[^"]+)"', body)
        if link is None:
            raise RuntimeError(f'Reference menu {menu} has no Delete Menu link')
        query = html.unescape(link[1])
        path, form = SCREEN + '?' + query, None
        if method == 'POST':
            path, form = f'{SCREEN}?action=edit&menu={menu + 1}', query.encode()
        for step in ('delete', 'repeat'):
            step_dump = local / f'{dump.name}-{step}'
            diff, _ = send(fetch, base, path, headers, method, form, dump=step_dump,
                           distinct=False, same_second=False)
            errors.extend({**error, 'diff': f"{menu} {step}: {error['diff']}"} for error in diff)
        if not case_id.endswith(':remove-last-menu'):
            diff, _ = send(fetch, base, SCREEN + '?action=locations', headers,
                           distinct=False, same_second=False)
            errors.extend(diff)
    return {'id': case_id, 'kind': 'admin', 'passed': not errors,
            'path': SCREEN, 'differences': errors}
