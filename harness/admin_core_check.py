"""Core wp-admin screens outside users/settings/terms/media: the Dashboard's
saved layout, its screen-preference Ajax actions and the Quick Draft post.
PHP-vs-Rust responses, with full database state after each write.

Runs on the users suite's runner (admin_users_check.run): role sessions
from admin-screens-check.php, extra state written with WP-CLI's own
commands, form nonces read from the reference's pages. No PHP oracle
changes. All mutation is restricted to the named disposable fixture
databases.
"""
import os
import json
import re

import admin_users_check
from admin_users_check import instance

SCREEN_SUITE = 'admin:core'
WRITE_SUITE = 'admin:core-writes'
ROLES = ['administrator', 'editor', 'author', 'contributor', 'subscriber']

SCREENS = [
    ('dashboard', 'administrator', '/wp-admin/'),
    ('dashboard-author', 'author', '/wp-admin/index.php'),
    ('themes', 'administrator', '/wp-admin/themes.php'),
    ('themes-editor', 'editor', '/wp-admin/themes.php'),
    ('themes-author', 'author', '/wp-admin/themes.php'),
    ('themes-activated', 'administrator', '/wp-admin/themes.php?activated=true'),
    ('themes-previewed', 'administrator', '/wp-admin/themes.php?activated=1&previewed=1'),
    ('themes-deleted', 'administrator', '/wp-admin/themes.php?deleted=true'),
    ('themes-active-child', 'administrator', '/wp-admin/themes.php?delete-active-child=true'),
    ('themes-resumed', 'editor', '/wp-admin/themes.php?resumed=true'),
    ('themes-resume-error', 'administrator', '/wp-admin/themes.php?error=resuming'),
    ('themes-search', 'administrator', '/wp-admin/themes.php?search=four'),
    ('themes-theme', 'administrator', '/wp-admin/themes.php?theme=twentytwentyfour'),
]

# Compared after option_setup stored each user's dashboard layout.
OPTION_SCREENS = [
    ('dashboard-sorted', 'administrator', '/wp-admin/'),
    ('dashboard-closed-hidden', 'editor', '/wp-admin/'),
    ('dashboard-author-sorted', 'author', '/wp-admin/'),
]


def user_id(users, role):
    return str(users[role]['id']) if users else '1'


def layouts(native, users=None):
    """Saved dashboard layouts: the meta-box-order, closed and hidden boxes
    the Ajax actions store (plain user meta keys)."""
    admin = user_id(users, 'administrator')
    native.wp('user', 'meta', 'update', admin, 'meta-box-order_dashboard',
              '{"normal":"dashboard_activity,dashboard_quick_press,0,,dashboard_browser_nag",'
              '"side":"dashboard_right_now,dashboard_site_health,dashboard_site_health",'
              '"column3":"dashboard_primary,dashboard_missing","nowhere":"dashboard_right_now"}', '--format=json')
    native.wp('user', 'meta', 'update', admin, 'show_welcome_panel', '0')


def switched(native, users=None):
    """Twenty Twenty-Four active. WP-CLI's own load (and the transfer's)
    already ran check_theme_switched(), so this is the settled state."""
    native.wp('theme', 'activate', 'twentytwentyfour')


def switched_with_sidebars(native, users=None):
    """Twenty Twenty-Four active after a switch that saved Twenty Twenty-Five's
    sidebars, as an activation from themes.php leaves them."""
    native.wp('theme', 'activate', 'twentytwentyfour')
    native.wp('option', 'patch', 'insert', 'theme_mods_twentytwentyfive', 'sidebars_widgets',
              '{"time":1700000000,"data":{"wp_inactive_widgets":[],"sidebar-1":["block-2","block-3","block-4"],'
              '"sidebar-2":["block-5","block-6"]}}', '--format=json')


def mirror_pattern_caches(native):
    """docs/DEVIATIONS.md, "Theme pattern file caches": the reference's
    `wp_theme_files_patterns-<md5(theme path)>` site transients, which the
    first load after a theme switch (and every WP-CLI load) re-creates, are
    copied to the target where it has no row of that name. wprs compiles
    patterns in and keeps no such cache; every other row is compared."""
    native.wp('eval-file', str(instance.ROOT / 'harness/php/admin-core-check.php'), 'mirror-pattern-caches')


# An activation, then the next load's check_theme_switched() on both servers.
SWITCH = {'after': [('administrator', '/wp-admin/themes.php?activated=true')],
          'before_compare': mirror_pattern_caches}


def option_layouts(native):
    layouts(native)
    # Users other than the administrator are looked up by login.
    for login, key, value in [
            ('editor', 'closedpostboxes_dashboard', '["dashboard_activity","dashboard_primary"]'),
            ('editor', 'metaboxhidden_dashboard', '{"0":"dashboard_right_now","3":"dashboard_quick_press"}'),
            ('author', 'meta-box-order_dashboard', '{"side":"dashboard_activity,dashboard_activity","normal":""}')]:
        user = native.wp('user', 'list', f'--role={login}', '--field=ID', check_missing=True).split()[0]
        native.wp('user', 'meta', 'update', user, key, value, '--format=json')


def seed_updates(native, root):
    native.wp('eval-file', str(root / 'harness/php/admin-core-check.php'), 'seed-updates')


# Nonces made by the reference for actions no page prints: (key, action).
MADE_NONCES = [('switchmissing', 'switch-theme_nothemehere'), ('deletemissing', 'delete-theme_nothemehere'),
               ('deleteempty', 'delete-theme_'), ('switchempty', 'switch-theme_'),
               ('switchtwentytwentyfive', 'switch-theme_twentytwentyfive')]


def made_nonces(native, root, users, nonces):
    from urllib.parse import unquote
    cookie = dict(part.split('=', 1) for part in users['administrator']['cookie'].split('; '))
    logged_in = unquote(next(v for k, v in cookie.items() if k.startswith('wordpress_logged_in_')))
    out = native.wp('eval-file', str(root / 'harness/php/admin-core-check.php'), 'nonces',
                    str(users['administrator']['id']), logged_in, *[a for _, a in MADE_NONCES], check_missing=True)
    made = json.loads(out.splitlines()[-1])
    for key, action in MADE_NONCES:
        nonces[key] = made[action]


def core_nonces(fetch, users, nonces):
    """Each role's dashboard nonces and Quick Draft post ID."""
    for role in ROLES:
        page = fetch(instance.reference_base(), '/wp-admin/', {'Cookie': users[role]['cookie']})['body']
        for name, field in [('closed', 'closedpostboxesnonce'), ('order', 'meta-box-order-nonce'),
                            ('welcome', 'welcomepanelnonce'), ('screen', 'screenoptionnonce')]:
            found = re.search(r'name="%s" value="([0-9a-f]+)"' % field, page)
            nonces[name + role] = found.group(1) if found else '0123456789'
        found = re.search(r'name="post_ID" value="(\d+)".*?name="_wpnonce" value="([0-9a-f]+)"', page, re.S)
        nonces['draft' + role], nonces['add' + role] = found.groups() if found else ('0', '0123456789')
    themes = fetch(instance.reference_base(), '/wp-admin/themes.php',
                   {'Cookie': users['administrator']['cookie']})['body']
    for slug in ('twentytwentyfour', 'twentytwentythree'):
        nonces['switch' + slug] = re.search(r'stylesheet=%s&#038;_wpnonce=([0-9a-f]+)' % slug, themes).group(1)
        nonces['delete' + slug] = re.search(r'action=delete&amp;stylesheet=%s&amp;_wpnonce=([0-9a-f]+)' % slug,
                                            themes).group(1)


def ajax(action, role, fields, nonce_field='_ajax_nonce', nonce=None):
    key = {'closed-postboxes': 'closed', 'meta-box-order': 'order', 'update-welcome-panel': 'welcome',
           'hidden-columns': 'screen'}[action]
    return [('action', action), (nonce_field, nonce or '{nonce:%s%s}' % (key, role)), *fields]


def quick_draft(role, title, content, nonce=None):
    return [('post_title', title), ('content', content), ('action', 'post-quickdraft-save'),
            ('post_ID', '{nonce:draft%s}' % role), ('post_type', 'post'),
            ('_wpnonce', nonce or '{nonce:add%s}' % role), ('_wp_http_referer', '/wp-admin/'), ('save', 'Save Draft')]


AJAX = '/wp-admin/admin-ajax.php'
PROGRAMS = [
    ('closed-postboxes', 'administrator', 'POST', AJAX,
     ajax('closed-postboxes', 'administrator', [('closed', 'dashboard_activity,,0,dashboard_right_now'),
                                                ('hidden', 'dashboard_primary,submitdiv,manage-menu'),
                                                ('page', 'dashboard')], 'closedpostboxesnonce')),
    ('closed-postboxes-quotes', 'editor', 'POST', AJAX,
     ajax('closed-postboxes', 'editor', [('closed', 'a"b,c\'d'), ('page', 'dashboard')], 'closedpostboxesnonce')),
    ('closed-postboxes-bad-page', 'administrator', 'POST', AJAX,
     ajax('closed-postboxes', 'administrator', [('closed', 'x'), ('page', 'Dash Board')], 'closedpostboxesnonce')),
    ('closed-postboxes-bad-nonce', 'administrator', 'POST', AJAX,
     ajax('closed-postboxes', 'administrator', [('closed', 'x'), ('page', 'dashboard')], 'closedpostboxesnonce',
          '0123456789')),
    ('hidden-columns', 'administrator', 'POST', AJAX,
     ajax('hidden-columns', 'administrator', [('hidden', 'author,tags'), ('page', 'edit-post')], 'screenoptionnonce')),
    ('hidden-columns-empty', 'author', 'POST', AJAX,
     ajax('hidden-columns', 'author', [('hidden', ''), ('page', 'edit-post')], 'screenoptionnonce')),
    ('meta-box-order', 'administrator', 'POST', AJAX,
     ajax('meta-box-order', 'administrator', [('order[normal]', 'dashboard_activity,dashboard_right_now'),
                                              ('order[side]', 'dashboard_quick_press'), ('order[column3]', ''),
                                              ('page_columns', '0'), ('page', 'dashboard')])),
    ('meta-box-order-columns', 'contributor', 'POST', AJAX,
     ajax('meta-box-order', 'contributor', [('order[side]', 'dashboard_activity'), ('page_columns', '2'),
                                            ('page', 'dashboard')], '_wpnonce')),
    ('meta-box-order-auto', 'subscriber', 'POST', AJAX,
     ajax('meta-box-order', 'subscriber', [('page', 'dashboard')])),
    ('meta-box-order-bad-nonce', 'administrator', 'POST', AJAX,
     ajax('meta-box-order', 'administrator', [('page', 'dashboard')], nonce='0123456789')),
    ('welcome-hide', 'administrator', 'POST', AJAX,
     ajax('update-welcome-panel', 'administrator', [('visible', '0')], 'welcomepanelnonce')),
    ('welcome-show', 'administrator', 'POST', AJAX,
     ajax('update-welcome-panel', 'administrator', [('visible', '1')], 'welcomepanelnonce')),
    ('welcome-editor-bad-nonce', 'editor', 'POST', AJAX,
     ajax('update-welcome-panel', 'editor', [('visible', '1')], 'welcomepanelnonce',
          '{nonce:closededitor}')),
    ('quick-draft', 'administrator', 'POST', '/wp-admin/post.php',
     quick_draft('administrator', ' A "quick" draft ', 'Line one\r\nline <b>two</b>\n\nthree ')),
    ('quick-draft-title-only', 'author', 'POST', '/wp-admin/post.php', quick_draft('author', 'Only a title', '')),
    ('quick-draft-paragraph', 'editor', 'POST', '/wp-admin/post.php',
     quick_draft('editor', '', '<!-- wp:paragraph --><p>Kept</p><!-- /wp:paragraph -->')),
    ('quick-draft-contributor', 'contributor', 'POST', '/wp-admin/post.php',
     quick_draft('contributor', 'Contributor <i>idea</i>', 'Some <script>x</script> text')),
    ('quick-draft-empty', 'administrator', 'POST', '/wp-admin/post.php', quick_draft('administrator', ' ', '0')),
    ('quick-draft-bad-nonce', 'author', 'POST', '/wp-admin/post.php',
     quick_draft('author', 'Title', 'Body', '0123456789')),
    ('quick-draft-subscriber', 'subscriber', 'POST', '/wp-admin/post.php',
     quick_draft('subscriber', 'Title', 'Body', '0123456789')),
    # themes.php actions.
    ('theme-activate', 'administrator', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=twentytwentyfour&_wpnonce={nonce:switchtwentytwentyfour}', None,
     SWITCH),
    ('theme-activate-three', 'administrator', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=twentytwentythree&_wpnonce={nonce:switchtwentytwentythree}',
     None, {**SWITCH, 'after': [('author', '/wp-admin/')]}),
    # Back to Twenty Twenty-Five: its saved sidebars are restored.
    ('theme-activate-back', 'administrator', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=twentytwentyfive&_wpnonce={nonce:switchtwentytwentyfive}', None,
     {**SWITCH, 'setup': switched_with_sidebars}),
    ('theme-activate-bad-nonce', 'administrator', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=twentytwentyfour&_wpnonce=0123456789', None),
    ('theme-activate-missing', 'administrator', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=nothemehere&_wpnonce={nonce:switchmissing}', None),
    ('theme-delete-missing', 'administrator', 'GET',
     '/wp-admin/themes.php?action=delete&stylesheet=nothemehere&_wpnonce={nonce:deletemissing}', None),
    ('theme-delete-empty', 'administrator', 'GET',
     '/wp-admin/themes.php?action=delete&stylesheet=&_wpnonce={nonce:deleteempty}', None),
    ('theme-delete-bad-nonce', 'administrator', 'GET',
     '/wp-admin/themes.php?action=delete&stylesheet=twentytwentythree&_wpnonce=0123456789', None),
    ('theme-auto-update', 'administrator', 'GET',
     '/wp-admin/themes.php?action=enable-auto-update&stylesheet=twentytwentyfour&_wpnonce=0123456789', None),
    ('theme-auto-update-off', 'administrator', 'GET',
     '/wp-admin/themes.php?action=disable-auto-update&stylesheet=twentytwentyfour', None),
    ('theme-unknown-action', 'administrator', 'GET', '/wp-admin/themes.php?action=frob', None),
    ('theme-editor-activate', 'editor', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=twentytwentyfour&_wpnonce={nonce:switchtwentytwentyfour}', None),
    # Screens with another compiled-in theme active.
    ('themes-twentytwentyfour-active', 'administrator', 'GET', '/wp-admin/themes.php', None, switched),
    ('dashboard-twentytwentyfour-active', 'author', 'GET', '/wp-admin/', None, switched),
    # Saved layouts read back by the dashboard.
    ('dashboard-layout', 'administrator', 'GET', '/wp-admin/', None, layouts),
]


def cases(native, root, local, binary, config, selected, fetch):
    # WPRS_CORE_ONLY=a,b runs only the named write programs (local debugging).
    only = os.environ.get('WPRS_CORE_ONLY')
    programs = [p for p in PROGRAMS if p[0] in only.split(',')] if only else PROGRAMS

    def nonce_setup(fetch, users, nonces):
        # The transfer that follows copies the seeded transients.
        seed_updates(native, root)
        core_nonces(fetch, users, nonces)
        made_nonces(native, root, users, nonces)

    return admin_users_check.run(
        native, root, local, binary, config, selected, fetch, name='core', screen_suite=SCREEN_SUITE,
        write_suite=WRITE_SUITE, screen_list=SCREENS, option_screens=OPTION_SCREENS, option_setup=option_layouts,
        programs=programs, nonce_setup=nonce_setup)


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SCREEN_SUITE)
