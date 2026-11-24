"""Classic nav-menus.php actions against the pinned PHP core."""
import html
import json
import os
import re
import subprocess
import time
from urllib.parse import unquote, urlencode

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
SAVE_CASE = 'admin:nav-menus:save-existing-menu'
CREATE_CASE = 'admin:nav-menus:create-menu'
BULK_DELETE_CASE = 'admin:nav-menus:bulk-delete-menus'
ADD_CASE = 'admin:nav-menus:add-menu-items-form'
MOVE_CASE = 'admin:nav-menus:move-items-without-javascript'
UPDATE_WIDGET_CASE = 'admin:nav-menus:ajax-update-widget'


def cases(native, root, local, binary, config, selected, fetch):
    wanted = [(f'admin:nav-menus:{name}', query, form) for name, query, form in CASES
              if selected is None or selected == f'admin:nav-menus:{name}']
    item_writes = [(f'admin:nav-menus:{name}', method) for name, method in ITEM_CASES.items()
              if selected is None or selected == f'admin:nav-menus:{name}']
    menu_writes = [(f'admin:nav-menus:{name}', method) for name, method in (
        ('remove-menu-link', 'GET'), ('remove-menu-form', 'POST'), ('remove-last-menu', 'GET'),
    ) if selected is None or selected == f'admin:nav-menus:{name}']
    save = selected is None or selected == SAVE_CASE
    create = selected is None or selected == CREATE_CASE
    bulk_delete = selected is None or selected == BULK_DELETE_CASE
    add = selected is None or selected == ADD_CASE
    move = selected is None or selected == MOVE_CASE
    update_widget = selected is None or selected == UPDATE_WIDGET_CASE
    if not (wanted or item_writes or menu_writes or save or create or bulk_delete or add or move or update_widget):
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
        administrator = json.loads(payload.read_text())['users']['administrator']
        cookie = administrator['cookie']
        if selected == CREATE_CASE:
            native.wp('eval', 'foreach (wp_get_nav_menus() as $menu) { wp_delete_nav_menu($menu); }')
        write_menus = {}
        for name, enabled in [('Removal test menu', bool(item_writes)), ('Save test menu', save),
                              ('Add test menu', add), ('Move test menu', move)]:
            if not enabled:
                continue
            menu_id = int(native.wp('eval', f'$name = {json.dumps(name)};' + """
                $menu = wp_create_nav_menu($name);
                if (is_wp_error($menu)) { throw new RuntimeException($menu->get_error_message()); }
                if ('Removal test menu' === $name) {
                    update_user_meta(1, 'nav_menu_recently_edited', $menu);
                }
                $titles = ['First link', 'Second link'];
                if ('Move test menu' === $name) {
                    $titles[] = 'Third link';
                }
                foreach ($titles as $title) {
                    $item = wp_update_nav_menu_item($menu, 0, [
                        'menu-item-title' => $title, 'menu-item-url' => 'https://example.test/',
                        'menu-item-type' => 'custom', 'menu-item-status' => 'publish',
                    ]);
                    if (is_wp_error($item)) { throw new RuntimeException($item->get_error_message()); }
                }
                echo $menu;
            """))
            write_menus[name] = menu_id
        menu_ids = {}
        bulk_names = ['Bulk menu primary', 'Bulk menu footer', 'Bulk menu retired'] if bulk_delete else []
        fixtures = ([(case_id, 'retired-menu-location' if case_id.endswith(':remove-last-menu')
                      else 'primary' if method == 'GET' else 'footer') for case_id, method in menu_writes]
                    + list(zip(bulk_names, ('bulk-primary', 'bulk-footer', 'bulk-retired-location'))))
        for name, location in fixtures:
            menu_id = native.wp('eval', f"""
                $menu = wp_create_nav_menu('{name}');
                if (is_wp_error($menu)) {{ throw new RuntimeException($menu->get_error_message()); }}
                if ('Bulk menu retired' === '{name}') {{
                    $updated = wp_update_term($menu, 'nav_menu', ['slug' => 'custom-retired-slug']);
                    if (is_wp_error($updated)) {{ throw new RuntimeException($updated->get_error_message()); }}
                }}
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
            menu_ids[name] = int(menu_id)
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
                if save:
                    results.append(save_menu(fetch, base, local, cookie, write_menus['Save test menu']))
                    native.wp('eval-file', str(snapshot), 'compare', str(state))
                    snapshot_result = json.loads(state.read_text())
                    if not snapshot_result['passed']:
                        raise RuntimeError(f"Nav menu save state differs: {snapshot_result['differences']}")
                if bulk_delete:
                    results.append(bulk_remove_menus(
                        fetch, base, local, native, administrator, [menu_ids[name] for name in bulk_names],
                    ))
                if add:
                    results.append(add_menu_items(fetch, base, local, cookie, native,
                                                  write_menus['Add test menu']))
                    native.wp('eval-file', str(snapshot), 'compare', str(state))
                    snapshot_result = json.loads(state.read_text())
                    if not snapshot_result['passed']:
                        raise RuntimeError(f"Nav menu add state differs: {snapshot_result['differences']}")
                if move:
                    results.append(move_menu_items(fetch, base, local, cookie,
                                                   write_menus['Move test menu']))
                    native.wp('eval-file', str(snapshot), 'compare', str(state))
                    snapshot_result = json.loads(state.read_text())
                    if not snapshot_result['passed']:
                        raise RuntimeError(f"Nav menu move state differs: {snapshot_result['differences']}")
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
                if item_writes or menu_writes or bulk_delete:
                    native.wp('eval-file', str(snapshot), 'compare', str(state))
                    snapshot_result = json.loads(state.read_text())
                    if not snapshot_result['passed']:
                        raise RuntimeError(f"Nav menu deletion state differs: {snapshot_result['differences']}")
                if create:
                    results.append(create_menus(fetch, base, local, cookie, native))
                    native.wp('eval-file', str(snapshot), 'compare', str(state))
                    snapshot_result = json.loads(state.read_text())
                    if not snapshot_result['passed']:
                        raise RuntimeError(f"Nav menu creation state differs: {snapshot_result['differences']}")
                if update_widget:
                    results.append(check_update_widget(fetch, base, cookie, native, administrator))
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


def bulk_remove_menus(fetch, base, local, native, administrator, ids):
    cookie = administrator['cookie']
    logged_in = next(unquote(entry.split('=', 1)[1]) for entry in cookie.split('; ')
                     if entry.startswith('wordpress_logged_in_'))
    nonce = native.wp('eval', f"""
        wp_set_current_user({administrator['id']});
        $_COOKIE[LOGGED_IN_COOKIE] = {json.dumps(logged_in)};
        echo wp_create_nonce('nav_menus_bulk_actions');
    """).strip()
    first, second, last = ids
    query = urlencode({'action': 'delete_menus', '_wpnonce': nonce, 'menu': str(first),
                       'delete_menus[]': [str(first), 'bulk-menu-footer', 'absent-menu', str(second)]},
                      doseq=True)
    form = urlencode({'action': 'delete_menus', '_wpnonce': nonce,
                      'delete_menus[]': ['Bulk menu retired']}, doseq=True).encode()
    headers = {'Cookie': cookie}
    errors = []
    for step, path, method, body in (
        ('prime', f'{SCREEN}?menu={first}', 'GET', None),
        ('query', f'{SCREEN}?{query}', 'GET', None),
        ('locations', f'{SCREEN}?action=locations', 'GET', None),
        ('post', f'{SCREEN}?action=edit&menu={last}', 'POST', form),
        ('repeat', SCREEN, 'POST', form),
    ):
        dump = local / f'nav-menus-bulk-delete-{step}'
        request_headers = ({**headers, 'Content-Type': 'application/x-www-form-urlencoded'}
                           if body is not None else headers)
        diff, _ = send(fetch, base, path, request_headers, method, body, dump=dump,
                       distinct=False, same_second=False)
        errors.extend({**error, 'diff': f"{step}: {error['diff']}"} for error in diff)
    return {'id': BULK_DELETE_CASE, 'kind': 'admin', 'passed': not errors,
            'path': SCREEN, 'differences': errors}


def save_menu(fetch, base, local, cookie, menu_id):
    headers = {'Cookie': cookie}
    dump = local / 'nav-menus-save'
    path = f'{SCREEN}?action=edit&menu={menu_id}'
    errors, _ = send(fetch, base, path, headers, dump=dump,
                     distinct=False, same_second=False)
    body = dump.with_suffix('.reference.html').read_text()
    nonce = re.search(r'id="update-nav-menu-nonce" name="update-nav-menu-nonce" value="([^"]+)"', body)[1]
    item_id = re.search(r'name="menu-item-db-id\[(\d+)\]"', body)[1]
    fields = {
        'menu': str(menu_id),
        'action': 'update',
        'update-nav-menu-nonce': nonce,
    }
    item = {
        f'menu-item-db-id[{item_id}]': item_id,
        f'menu-item-object-id[{item_id}]': item_id,
        f'menu-item-object[{item_id}]': 'custom',
        f'menu-item-parent-id[{item_id}]': '0',
        f'menu-item-position[{item_id}]': '1',
        f'menu-item-type[{item_id}]': 'custom',
        f'menu-item-title[{item_id}]': "A visitor's link",
        f'menu-item-url[{item_id}]': 'https://example.test/edited?a=1&b=2',
    }
    boundary = 'wprs-nav-menu-save'
    headers['Content-Type'] = f'multipart/form-data; boundary={boundary}'

    def submit(label, values):
        payload = ''.join(
            f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n{value}\r\n'
            for name, value in values.items()
        ) + f'--{boundary}--\r\n'
        step = local / f'{dump.name}-{label}'
        diffs, stable = send(fetch, base, path, headers, 'POST', payload.encode(), dump=step)
        if not stable:
            raise RuntimeError('Nav menu save crossed a second boundary')
        errors.extend({**error, 'diff': f"{label}: {error['diff']}"} for error in diffs)

    # Exercise bracketed multipart fields, and discard the item missing from the form.
    submit('multipart', {**fields, **item, 'menu-name': 'Renamed menu',
                         'auto-add-pages': '1', 'menu-locations[primary]': menu_id})
    # The client sends a serialized list to recover fields PHP did not parse.
    data = [{'name': name, 'value': value} for name, value in item.items()]
    data.append({'name': 'menu-name', 'value': 'Saved from JSON'})
    submit('json', {**fields, 'nav-menu-data': json.dumps(data)})
    return {'id': SAVE_CASE, 'kind': 'admin', 'passed': not errors,
            'path': SCREEN, 'differences': errors}


def add_menu_items(fetch, base, local, cookie, native, menu_id):
    headers = {'Cookie': cookie}
    path = f'{SCREEN}?menu={menu_id}'
    dump = local / 'nav-menus-add-form'
    errors, _ = send(fetch, base, path, headers, dump=dump, same_second=False)
    body = dump.with_suffix('.reference.html').read_text()
    nonce = re.search(r'name="menu-settings-column-nonce" value="([^"]+)"', body)[1]
    fields = {'action': 'add-menu-item', 'menu': str(menu_id), 'menu-settings-column-nonce': nonce}
    page_id = native.wp('post', 'list', '--post_type=page', '--post_status=publish',
                        '--posts_per_page=1', '--field=ID').strip()

    def submit(label, method, data):
        values = {**fields, **data}
        target, payload, form_headers = path, None, headers.copy()
        if method == 'GET':
            target = f'{SCREEN}?{urlencode(values)}'
        else:
            boundary = 'wprs-nav-menu-add'
            form_headers['Content-Type'] = f'multipart/form-data; boundary={boundary}'
            payload = (''.join(
                f'--{boundary}\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n{value}\r\n'
                for name, value in values.items()
            ) + f'--{boundary}--\r\n').encode()
        diffs, _ = send(fetch, base, target, form_headers, method, payload,
                        dump=local / f'nav-menus-add-{label}', same_second=False)
        errors.extend({**error, 'diff': f"{label}: {error['diff']}"} for error in diffs)

    submit('candidates', 'POST', {
        'menu-item[-1][menu-item-type]': 'custom',
        'menu-item[-1][menu-item-title]': "What's New",
        'menu-item[-1][menu-item-url]': 'https://example.test/new/?a=1&b=2',
        'menu-item[-2][menu-item-type]': 'post_type',
        'menu-item[-2][menu-item-object]': 'page',
        'menu-item[-2][menu-item-object-id]': page_id,
        'menu-item[-3][menu-item-type]': 'taxonomy',
        'menu-item[-3][menu-item-object]': 'category',
        'menu-item[-3][menu-item-db-id]': '0',
        'menu-item[-3][menu-item-url]': '',
        'menu-item[-4][menu-item-type]': 'custom',
        'menu-item[-4][menu-item-url]': 'https://',
    })
    submit('query', 'GET', {
        'menu-item[-1][menu-item-type]': 'custom',
        'menu-item[-1][menu-item-title]': 'From query',
        'menu-item[-1][menu-item-url]': '/query/',
    })
    submit('no-menu', 'POST', {
        'menu': '0',
        'menu-item[-1][menu-item-type]': 'custom',
        'menu-item[-1][menu-item-title]': 'Unassigned',
        'menu-item[-1][menu-item-url]': '/unassigned/',
    })
    submit('locations', 'POST', {
        'nav-menu-locations': 'Save Changes',
        'menu-locations[footer]': f'-{menu_id}',
    })
    return {'id': ADD_CASE, 'kind': 'admin', 'passed': not errors,
            'path': SCREEN, 'differences': errors}


def move_menu_items(fetch, base, local, cookie, menu_id):
    headers = {'Cookie': cookie}
    path = f'{SCREEN}?menu={menu_id}'
    dump = local / 'nav-menus-move-form'
    errors, _ = send(fetch, base, path, headers, dump=dump, same_second=False)
    body = dump.with_suffix('.reference.html').read_text()
    links = [html.unescape(query) for query in
             re.findall(r'href="[^"]*nav-menus\.php\?(action=move-up-menu-item[^"]+)"', body)]
    first, second, third = links
    steps = [
        ('first-up', first, 'GET', False),
        ('nest-second', second, 'GET', False),
        ('nest-third', third, 'GET', True),
        ('promote-third-up', third, 'GET', False),
        ('promote-third-down', third.replace('move-up', 'move-down'), 'GET', True),
        ('nest-third-down', third.replace('move-up', 'move-down'), 'GET', True),
        ('promote-last-down', third.replace('move-up', 'move-down'), 'GET', True),
        ('nest-third-post', third, 'POST', True),
    ]
    for label, query, method, explicit_menu in steps:
        if explicit_menu:
            query += f'&menu={menu_id}'
        target, form, request_headers = f'{SCREEN}?{query}', None, headers
        if method == 'POST':
            target, form = SCREEN + '?action=edit', query.encode()
            request_headers = {**headers, 'Content-Type': 'application/x-www-form-urlencoded'}
        diff, _ = send(fetch, base, target, request_headers, method, form,
                       dump=local / f'nav-menus-move-{label}', same_second=False)
        errors.extend({**error, 'diff': f"{label}: {error['diff']}"} for error in diff)
    return {'id': MOVE_CASE, 'kind': 'admin', 'passed': not errors,
            'path': SCREEN, 'differences': errors}


def create_menus(fetch, base, local, cookie, native):
    headers = {'Cookie': cookie}
    errors = []

    def request(label, path, fields=None):
        dump = local / f'nav-menus-create-{label}'
        if fields is None:
            diffs, _ = send(fetch, base, path, headers, dump=dump, same_second=False)
        else:
            form_headers = {**headers, 'Content-Type': 'application/x-www-form-urlencoded'}
            diffs, _ = send(fetch, base, path, form_headers, 'POST',
                            urlencode(fields).encode(), dump=dump, same_second=False)
        errors.extend({**error, 'diff': f"{label}: {error['diff']}"} for error in diffs)
        return dump.with_suffix('.reference.html').read_text()

    def fields(body, name):
        nonce = re.search(r'name="update-nav-menu-nonce" value="([^"]+)"', body)[1]
        return {'action': 'update', 'menu': '0', 'menu-name': name,
                'update-nav-menu-nonce': nonce}

    path = f'{SCREEN}?action=edit&menu=0'
    request('empty-redirect', SCREEN)
    request('empty-locations-redirect', f'{SCREEN}?action=locations')
    body = request('first-form', path)
    request('blank-name', path, fields(body, '  '))
    request('first-save', path, {**fields(body, '  First & Main  '),
                                 'menu-locations[primary]': '0', 'auto-add-pages': '1',
                                 'menu-item-db-id[-1]': '0', 'menu-item-type[-1]': 'custom',
                                 'menu-item-object[-1]': 'custom', 'menu-item-title[-1]': 'Home',
                                 'menu-item-url[-1]': 'https://example.test/'})
    location_path = f'{path}&use-location=footer'
    body = request('location-form', location_path)
    request('second-save', location_path, {**fields(body, 'Footer menu'), 'use-location': 'footer'})
    body = request('multiple-menus-form', path)
    request('duplicate-name', path, fields(body, 'Footer menu'))
    menu_id = native.wp('eval', 'echo wp_get_nav_menu_object("Footer menu")->term_id;').strip()
    request('saved-menu', f'{SCREEN}?menu={menu_id}')
    return {'id': CREATE_CASE, 'kind': 'admin', 'passed': not errors,
            'path': SCREEN, 'differences': errors}


def check_update_widget(fetch, base, cookie, native, administrator):
    """POST admin-ajax.php?action=update-widget on a classic theme."""
    uid = administrator['id']
    nonce = native.wp('eval', f"wp_set_current_user({uid}); echo wp_create_nonce('update-widget');").strip()
    ajax = '/wp-admin/admin-ajax.php'
    headers = {'Cookie': cookie, 'Content-Type': 'application/x-www-form-urlencoded'}
    steps = [
        ('search', [('action', 'update-widget'), ('wp_customize', 'on'), ('nonce', nonce),
                    ('widget-id', 'search-2'), ('widget-search[2][title]', 'Find Posts')]),
        ('missing-id', [('action', 'update-widget'), ('wp_customize', 'on'), ('nonce', nonce)]),
        ('template', [('action', 'update-widget'), ('wp_customize', 'on'), ('nonce', nonce),
                      ('widget-id', 'search-2'), ('widget-search[__i__][title]', 'Tpl')]),
        ('bad-nonce', [('action', 'update-widget'), ('wp_customize', 'on'), ('nonce', BAD_NONCE),
                       ('widget-id', 'search-2')]),
    ]
    errors = []
    for label, form in steps:
        diff, stable = send(fetch, base, ajax, headers, 'POST', urlencode(form).encode(),
                            distinct=False, same_second=False)
        if not stable:
            errors.append({'step': label, 'field': 'stability', 'diff': 'reference differed'})
        errors.extend({'step': label, **item} for item in diff)
    return {'id': UPDATE_WIDGET_CASE, 'kind': 'admin', 'passed': not errors,
            'path': ajax, 'differences': errors}
