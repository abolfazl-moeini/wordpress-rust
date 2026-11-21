"""Classic nav-menus.php action refusals against the pinned PHP core."""
import json
import os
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


def cases(native, root, local, binary, config, selected, fetch):
    wanted = [(f'admin:nav-menus:{name}', query, form) for name, query, form in CASES
              if selected is None or selected == f'admin:nav-menus:{name}']
    if not wanted:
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
    # The smoke fixture needs only classic menu support before wp_die().
    # Use Twenty Twenty-One when installed, or supply that support offline.
    theme = native.SITE / 'wp-content/themes/twentytwentyone'
    temporary_theme = not theme.exists()
    native.wp('eval-file', str(restore), 'save', str(checkpoint))
    try:
        if temporary_theme:
            theme.mkdir()
            (theme / 'style.css').write_text('/* Theme Name: Twenty Twenty-One */\n')
            (theme / 'index.php').touch()
            (theme / 'functions.php').write_text(
                "<?php add_action('after_setup_theme', function () { "
                "register_nav_menus(['primary' => 'Primary menu', 'footer' => 'Secondary menu']); });\n")
        native.wp('theme', 'activate', theme.name)
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(payload))
        cookie = json.loads(payload.read_text())['users']['administrator']['cookie']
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
