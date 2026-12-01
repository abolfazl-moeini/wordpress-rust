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
import contextlib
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
    ('font-library', 'administrator', '/wp-admin/font-library.php'),
    ('font-library-editor', 'editor', '/wp-admin/font-library.php'),
    ('connectors', 'administrator', '/wp-admin/options-connectors.php'),
    ('connectors-editor', 'editor', '/wp-admin/options-connectors.php'),
    ('plugins', 'administrator', '/wp-admin/plugins.php'),
    ('plugins-editor', 'editor', '/wp-admin/plugins.php'),
    ('plugins-active', 'administrator', '/wp-admin/plugins.php?plugin_status=active'),
    ('plugins-search', 'administrator', '/wp-admin/plugins.php?s=hello'),
    ('plugins-search-backslash', 'administrator', '/wp-admin/plugins.php?s=a%5Cb%5C%5Cc'),
    ('plugins-search-quotes', 'administrator', '/wp-admin/plugins.php?s=it%27s%20%22q%22%5C%27'),
    ('plugins-activated', 'administrator', '/wp-admin/plugins.php?activate=true'),
    ('plugins-deactivated-multi', 'administrator', '/wp-admin/plugins.php?deactivate-multi=true'),
    ('plugins-error', 'administrator', '/wp-admin/plugins.php?error=true&charsout=0&plugin=hello.php'),
    ('plugins-error-charsout-one', 'administrator', '/wp-admin/plugins.php?error=true&charsout=1&plugin=hello.php'),
    ('plugins-error-charsout-text', 'administrator', '/wp-admin/plugins.php?error=true&charsout=abc&plugin=hello.php'),
    ('plugins-error-charsout-prefix', 'administrator', '/wp-admin/plugins.php?error=true&charsout=1abc&plugin=hello.php'),
    ('plugins-error-charsout-float', 'administrator', '/wp-admin/plugins.php?error=true&charsout=1.0&plugin=hello.php'),
    ('plugins-error-charsout-empty', 'administrator', '/wp-admin/plugins.php?error=true&charsout=&plugin=hello.php'),
    ('plugins-error-charsout-prefix12', 'administrator', '/wp-admin/plugins.php?error=true&charsout=12abc&plugin=hello.php'),
    ('plugins-deleted', 'administrator', '/wp-admin/plugins.php?deleted=1'),
    ('export', 'administrator', '/wp-admin/export.php'),
    ('export-editor', 'editor', '/wp-admin/export.php'),
    ('export-posts', 'administrator', '/wp-admin/export.php?download=true&content=posts&cat=0&post_author=0'
     '&post_start_date=0&post_end_date=0&post_status=0'),
    ('export-posts-filtered', 'administrator', '/wp-admin/export.php?download=true&content=posts&cat=1'
     '&post_author=1&post_start_date=2024-01&post_end_date=2026-11&post_status=publish'),
    ('export-pages', 'administrator', '/wp-admin/export.php?download=true&content=pages&page_author=0'
     '&page_start_date=0&page_end_date=0&page_status=draft'),
    ('export-pages-filtered', 'administrator', '/wp-admin/export.php?download=true&content=pages&page_author=1'
     '&page_start_date=2024-01&page_end_date=2026-11&page_status=publish'),
    ('export-attachments', 'administrator', '/wp-admin/export.php?download=true&content=attachment'
     '&attachment_start_date=0&attachment_end_date=0'),
    ('export-attachments-dated', 'administrator', '/wp-admin/export.php?download=true&content=attachment'
     '&attachment_start_date=2024-01&attachment_end_date=2026-11'),
    ('export-non-exportable', 'administrator', '/wp-admin/export.php?download=true&content=revision'),
    ('import', 'administrator', '/wp-admin/import.php'),
    ('import-editor', 'editor', '/wp-admin/import.php'),
    ('import-invalid', 'administrator', '/wp-admin/import.php?invalid=%3Cb%3Efoo%3C%2Fb%3E'),
    ('import-invalid-backslash', 'administrator', '/wp-admin/import.php?invalid=a%5Cb%5C%5Cc'),
    ('import-invalid-redirect', 'administrator', '/wp-admin/import.php?invalid=movabletype'),
    ('import-invalid-same', 'administrator', '/wp-admin/import.php?invalid=rss'),
    ('about', 'administrator', '/wp-admin/about.php'),
    ('about-subscriber', 'subscriber', '/wp-admin/about.php'),
    ('credits', 'administrator', '/wp-admin/credits.php'),
    ('freedoms', 'author', '/wp-admin/freedoms.php'),
    ('freedoms-privacy-notice', 'author', '/wp-admin/freedoms.php?privacy-notice=1'),
    ('privacy-about', 'administrator', '/wp-admin/privacy.php'),
    ('contribute', 'editor', '/wp-admin/contribute.php'),
    ('moderation', 'editor', '/wp-admin/moderation.php'),
    ('press-this', 'administrator', '/wp-admin/press-this.php'),
    ('press-this-author', 'author', '/wp-admin/press-this.php'),
    ('moderation-subscriber', 'subscriber', '/wp-admin/moderation.php'),
    ('admin-post-empty', 'administrator', '/wp-admin/admin-post.php'),
    ('upgrade', 'subscriber', '/wp-admin/upgrade.php'),
    ('upgrade-step', 'administrator', '/wp-admin/upgrade.php?step=1'),
    ('admin-post-unknown', 'author', '/wp-admin/admin-post.php?action=frob'),
    ('link-add-editor', 'editor', '/wp-admin/link-add.php'),
    ('link-manager', 'administrator', '/wp-admin/link-manager.php'),
    ('link-manager-author', 'author', '/wp-admin/link-manager.php'),
    ('revision-not-revision', 'administrator', '/wp-admin/revision.php?revision=1'),
    ('revision-missing', 'editor', '/wp-admin/revision.php?action=restore&revision=99999'),
    ('revision-none', 'author', '/wp-admin/revision.php'),    ('export-blocks', 'administrator', '/wp-admin/export.php?download=true&content=wp_block'),
    ('include-admin-header', 'administrator', '/wp-admin/admin-header.php'),
    ('include-menu', 'administrator', '/wp-admin/menu.php'),
    ('tools-privacy-guide-redirect', 'administrator', '/wp-admin/tools.php?wp-privacy-policy-guide'),
    ('tools-export-personal-data-redirect', 'administrator', '/wp-admin/tools.php?page=export_personal_data'),
    ('tools-remove-personal-data-redirect', 'administrator', '/wp-admin/tools.php?page=remove_personal_data'),
    ('my-sites', 'administrator', '/wp-admin/my-sites.php'),
    ('my-sites-subscriber', 'subscriber', '/wp-admin/my-sites.php'),
    ('network', 'administrator', '/wp-admin/network.php'),
    ('network-editor', 'editor', '/wp-admin/network.php'),
    ('media-upload', 'administrator', '/wp-admin/media-upload.php'),
    ('media-upload-subscriber', 'subscriber', '/wp-admin/media-upload.php'),
    ('media-upload-type-image', 'administrator', '/wp-admin/media-upload.php?type=image&tab=type'),
    ('media-upload-chromeless', 'administrator', '/wp-admin/media-upload.php?chromeless=1'),
    ('media-upload-edit-no-id', 'administrator', '/wp-admin/media-upload.php?action=edit'),
    ('media-upload-post-denied', 'contributor', '/wp-admin/media-upload.php?post_id=1'),
    ('include-custom-header', 'administrator', '/wp-admin/custom-header.php'),
    ('include-site-health-info', 'administrator', '/wp-admin/site-health-info.php'),
    ('include-edit-form-advanced', 'administrator', '/wp-admin/edit-form-advanced.php'),
    ('include-widgets-form', 'administrator', '/wp-admin/widgets-form.php'),
    ('include-admin-footer-anonymous', 'subscriber', '/wp-admin/admin-footer.php'),
    ('plugin-editor', 'administrator', '/wp-admin/plugin-editor.php'),
    ('plugin-editor-editor', 'editor', '/wp-admin/plugin-editor.php'),
    ('include-link-parse-opml', 'administrator', '/wp-admin/link-parse-opml.php'),
    ('include-custom-background', 'administrator', '/wp-admin/custom-background.php'),
    ('include-admin-functions', 'administrator', '/wp-admin/admin-functions.php'),
    ('include-menu-header', 'administrator', '/wp-admin/menu-header.php'),
    ('include-edit-form-blocks', 'administrator', '/wp-admin/edit-form-blocks.php'),
    ('include-edit-tag-form', 'administrator', '/wp-admin/edit-tag-form.php'),
    ('include-widgets-form-blocks', 'administrator', '/wp-admin/widgets-form-blocks.php'),
    ('customize', 'administrator', '/wp-admin/customize.php?changeset_uuid=11111111-1111-4111-8111-111111111111'),
    ('customize-editor', 'editor', '/wp-admin/customize.php'),
    ('customize-author', 'author', '/wp-admin/customize.php'),
    ('customize-invalid-uuid', 'administrator', '/wp-admin/customize.php?changeset_uuid=not-a-uuid'),
    ('customize-theme-missing', 'administrator',
     '/wp-admin/customize.php?changeset_uuid=44444444-4444-4444-8444-444444444444&theme=no-such-theme'),
    ('customize-params', 'administrator',
     '/wp-admin/customize.php?changeset_uuid=22222222-2222-4222-8222-222222222222&url=http%3A%2F%2F127.0.0.1%3A8081%2F%3Fp%3D1&return=http%3A%2F%2F127.0.0.1%3A8081%2Fwp-admin%2Fthemes.php&autofocus%5Bsection%5D=title_tagline'),
    ('authorize-application', 'administrator', '/wp-admin/authorize-application.php'),
    ('authorize-application-subscriber', 'subscriber',
     '/wp-admin/authorize-application.php?app_name=Demo&success_url=https%3A%2F%2Fexample.com%2Fcb'),
    ('authorize-application-loopback', 'administrator',
     '/wp-admin/authorize-application.php?success_url=http%3A%2F%2F127.0.0.1%3A8080%2Fcb'
     '&reject_url=http%3A%2F%2F%5B%3A%3A1%5D%2Freject&app_id=550e8400-e29b-41d4-a716-446655440000'),
    ('authorize-application-custom-scheme', 'administrator',
     '/wp-admin/authorize-application.php?success_url=myapp%3A%2F%2Fcallback'),
    ('authorize-application-bad-url', 'administrator',
     '/wp-admin/authorize-application.php?success_url=not-a-url'),
    ('authorize-application-bad-scheme', 'administrator',
     '/wp-admin/authorize-application.php?success_url=http%3A%2F%2Fexample.com%2Fcb'
     '&reject_url=https%3A%2F%2Fexample.com%2Fno'),
    ('authorize-application-js-url', 'administrator',
     '/wp-admin/authorize-application.php?reject_url=javascript%3A%2F%2Fexample.com'),
    ('authorize-application-bad-app-id', 'administrator',
     '/wp-admin/authorize-application.php?app_id=not-a-uuid'),
    ('authorize-application-multi-error', 'administrator',
     '/wp-admin/authorize-application.php?success_url=http%3A%2F%2Fexample.com%2Fcb'
     '&reject_url=data%3A%2F%2Fexample.com&app_id=bad'),
    # Multisite / network / user admin entry points on single-site
    ('ms-admin', 'administrator', '/wp-admin/ms-admin.php'),
    ('ms-delete-site', 'administrator', '/wp-admin/ms-delete-site.php'),
    ('ms-edit', 'administrator', '/wp-admin/ms-edit.php'),
    ('ms-options', 'administrator', '/wp-admin/ms-options.php'),
    ('ms-sites', 'administrator', '/wp-admin/ms-sites.php'),
    ('ms-themes', 'administrator', '/wp-admin/ms-themes.php'),
    ('ms-upgrade-network', 'administrator', '/wp-admin/ms-upgrade-network.php'),
    ('ms-users', 'administrator', '/wp-admin/ms-users.php'),
    ('include-user-menu', 'administrator', '/wp-admin/user/menu.php'),
    ('user-about', 'administrator', '/wp-admin/user/about.php'),
    ('user-admin', 'administrator', '/wp-admin/user/admin.php'),
    ('user-contribute', 'administrator', '/wp-admin/user/contribute.php'),
    ('user-credits', 'administrator', '/wp-admin/user/credits.php'),
    ('user-freedoms', 'administrator', '/wp-admin/user/freedoms.php'),
    ('user-index', 'administrator', '/wp-admin/user/index.php'),
    ('user-index-subscriber', 'subscriber', '/wp-admin/user/index.php'),
    ('user-privacy', 'administrator', '/wp-admin/user/privacy.php'),
    ('user-profile', 'administrator', '/wp-admin/user/profile.php'),
    ('user-user-edit', 'administrator', '/wp-admin/user/user-edit.php'),
    ('include-network-menu', 'administrator', '/wp-admin/network/menu.php'),
    ('network-about', 'administrator', '/wp-admin/network/about.php'),
    ('network-admin', 'administrator', '/wp-admin/network/admin.php'),
    ('network-contribute', 'administrator', '/wp-admin/network/contribute.php'),
    ('network-credits', 'administrator', '/wp-admin/network/credits.php'),
    ('network-edit', 'administrator', '/wp-admin/network/edit.php'),
    ('network-edit-subscriber', 'subscriber', '/wp-admin/network/edit.php'),
    ('network-freedoms', 'administrator', '/wp-admin/network/freedoms.php'),
    ('network-index', 'administrator', '/wp-admin/network/index.php'),
    ('network-index-subscriber', 'subscriber', '/wp-admin/network/index.php'),
    ('network-plugin-editor', 'administrator', '/wp-admin/network/plugin-editor.php'),
    ('network-plugin-install', 'administrator', '/wp-admin/network/plugin-install.php'),
    ('network-plugins', 'administrator', '/wp-admin/network/plugins.php'),
    ('network-privacy', 'administrator', '/wp-admin/network/privacy.php'),
    ('network-profile', 'administrator', '/wp-admin/network/profile.php'),
    ('network-settings', 'administrator', '/wp-admin/network/settings.php'),
    ('network-setup', 'administrator', '/wp-admin/network/setup.php'),
    ('network-site-info', 'administrator', '/wp-admin/network/site-info.php'),
    ('network-site-new', 'administrator', '/wp-admin/network/site-new.php'),
    ('network-site-settings', 'administrator', '/wp-admin/network/site-settings.php'),
    ('network-site-themes', 'administrator', '/wp-admin/network/site-themes.php'),
    ('network-site-users', 'administrator', '/wp-admin/network/site-users.php'),
    ('network-sites', 'administrator', '/wp-admin/network/sites.php'),
    ('network-theme-editor', 'administrator', '/wp-admin/network/theme-editor.php'),
    ('network-theme-install', 'administrator', '/wp-admin/network/theme-install.php'),
    ('network-themes', 'administrator', '/wp-admin/network/themes.php'),
    ('network-update-core', 'administrator', '/wp-admin/network/update-core.php'),
    ('network-update-core-subscriber', 'subscriber', '/wp-admin/network/update-core.php'),
    ('network-update', 'administrator', '/wp-admin/network/update.php'),
    ('network-upgrade', 'administrator', '/wp-admin/network/upgrade.php'),
    ('network-user-edit', 'administrator', '/wp-admin/network/user-edit.php'),
    ('network-user-new', 'administrator', '/wp-admin/network/user-new.php'),
    ('network-users', 'administrator', '/wp-admin/network/users.php'),
]

# Compared after option_setup stored each user's dashboard layout.
# The dashboards render Quick Draft, which saves a dated auto-draft: each keeps
# a second of its own on the fixed clock. Every other screen is a GET that
# writes nothing ordered by date, so it may share the previous step's second
# (harness/NORMALISE.md, "Fixed clock").
DATED_SCREENS = frozenset({'dashboard', 'dashboard-author', 'dashboard-sorted', 'dashboard-closed-hidden',
                           'dashboard-author-sorted'})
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


def unshared_terms(native, users=None):
    """Removes the second taxonomy of each shared term on the reference."""
    db = instance.REFERENCE_DB
    native.sql(f"USE {db}; DELETE tt, tr FROM {db}.wp_term_taxonomy tt LEFT JOIN {db}.wp_term_relationships tr "
               f"ON tr.term_taxonomy_id = tt.term_taxonomy_id WHERE tt.term_taxonomy_id IN "
               f"(SELECT id FROM (SELECT MAX(term_taxonomy_id) AS id FROM {db}.wp_term_taxonomy GROUP BY term_id "
               f"HAVING COUNT(*) > 1) shared)")


def recently(native, users=None):
    """A recently deactivated plugin that is no longer installed, and an
    entry older than a week."""
    import time
    native.wp('option', 'update', 'recently_activated',
              json.dumps({'nope.php': int(time.time()) - 60, 'old.php': int(time.time()) - 8 * 86400}),
              '--format=json', '--autoload=no')


STALE_UPDATES = ("foreach (array('update_core', 'update_plugins', 'update_themes') as $name) {"
                 " $t = get_site_transient($name); $t->last_checked = 1700000000; set_site_transient($name, $t); }")


def health(counts):
    """A setup storing Site Health counts as the status screen's script does."""
    return lambda native, users=None: native.wp('transient', 'set', 'health-check-site-status-result', counts)


def mirror_pattern_caches(native):
    """docs/DEVIATIONS.md, "Theme pattern file caches": the reference's
    `wp_theme_files_patterns-<md5(theme path)>` site transients, which the
    first load after a theme switch (and every WP-CLI load) re-creates, are
    copied to the target where it has no row of that name. wprs compiles
    patterns in and keeps no such cache; every other row is compared."""
    native.wp('eval-file', str(instance.ROOT / 'harness/php/admin-core-check.php'), 'mirror-pattern-caches')


def revisions(native, users=None):
    """Posts with fixed-ID revisions (harness/php/admin-core-check.php)."""
    native.wp('eval-file', str(instance.ROOT / 'harness/php/admin-core-check.php'), 'revisions')


def locked_revisions(native, users=None):
    """The same, with an editor's current edit lock on post 9001."""
    native.wp('eval-file', str(instance.ROOT / 'harness/php/admin-core-check.php'), 'revisions', 'lock')


def revision_diffs(role, post_id, compares):
    return [('action', 'get-revision-diffs'), ('post_id', post_id), *[('compare[]', c) for c in compares]]


REVISION = '/wp-admin/revision.php'
REVISION_PROGRAMS = [
    ('revision-default', 'administrator', 'GET', REVISION + '?revision=9003', None, revisions),
    ('revision-first', 'administrator', 'GET', REVISION + '?revision=9002', None, revisions),
    ('revision-current', 'administrator', 'GET', REVISION + '?revision=9005', None, revisions),
    ('revision-autosave', 'administrator', 'GET', REVISION + '?revision=9004', None, revisions),
    ('revision-compare-two', 'administrator', 'GET', REVISION + '?from=9002&to=9005', None, revisions),
    ('revision-compare-swapped', 'administrator', 'GET', REVISION + '?from=9005&to=9003', None, revisions),
    ('revision-page-single', 'administrator', 'GET', REVISION + '?revision=9011', None, revisions),
    ('revision-no-current', 'administrator', 'GET', REVISION + '?revision=9022', None, revisions),
    ('revision-editor', 'editor', 'GET', REVISION + '?revision=9003&action=view', None, revisions),
    ('revision-author-denied', 'author', 'GET', REVISION + '?revision=9003', None, revisions),
    ('revision-locked', 'administrator', 'GET', REVISION + '?revision=9003', None, locked_revisions),
    ('revision-fixture', 'administrator', 'GET', REVISION + '?revision=36', None),
    ('revision-fixture-author', 'author', 'GET', REVISION + '?revision=36', None),
    ('revision-orphan', 'administrator', 'GET', REVISION + '?revision=38', None),
    ('revision-post-not-revision', 'administrator', 'GET', REVISION + '?revision=13', None),
    ('revision-bad-to', 'administrator', 'GET', REVISION + '?to=abc&from=1', None),
    ('revision-restore', 'administrator', 'GET',
     REVISION + '?revision=9003&action=restore&_wpnonce={nonce:restore9003}', None, revisions),
    ('revision-restore-then-editor', 'administrator', 'GET',
     REVISION + '?revision=9003&action=restore&_wpnonce={nonce:restore9003}', None,
     {'setup': revisions, 'after': [('administrator', '/wp-admin/post.php?post=9001&action=edit&message=5&revision=9003')]}),
    ('revision-restore-autosave', 'administrator', 'GET',
     REVISION + '?revision=9004&action=restore&_wpnonce={nonce:restore9004}', None, revisions),
    ('revision-restore-bad-nonce', 'administrator', 'GET',
     REVISION + '?revision=9003&action=restore&_wpnonce=0123456789', None, revisions),
    ('revision-restore-locked', 'administrator', 'GET',
     REVISION + '?revision=9003&action=restore&_wpnonce={nonce:restore9003}', None, locked_revisions),
    ('revision-restore-fixture', 'administrator', 'GET',
     REVISION + '?revision=36&action=restore&_wpnonce={nonce:restore36}', None),
    ('revision-diffs', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     revision_diffs('administrator', '9001', ['9002:9003', '0:9002', '9005:9001', '9003:9021', 'abc:9003', '9004:9005']),
     revisions),
    ('revision-diffs-page', 'editor', 'POST', '/wp-admin/admin-ajax.php',
     revision_diffs('editor', '9010', ['0:9011', '9011:9010']), revisions),
    ('revision-diffs-missing', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     revision_diffs('administrator', '999999', ['1:2'])),
    ('revision-diffs-denied', 'author', 'POST', '/wp-admin/admin-ajax.php',
     revision_diffs('author', '9001', ['9002:9003']), revisions),
]


def checked_core(native, users=None):
    """update_core with a fixed last_checked time (admin-core-check.php)."""
    native.wp('eval-file', str(instance.ROOT / 'harness/php/admin-core-check.php'), 'update-core')


UPDATE_CORE = '/wp-admin/update-core.php'
MAJOR = UPDATE_CORE + '?action=core-major-auto-updates-settings'


def core_form(*fields, nonce='{nonce:upgradecore}'):
    return [('_wpnonce', nonce), ('_wp_http_referer', '/wp-admin/update-core.php'), *fields]


UPDATE_CORE_PROGRAMS = [
    ('update-core', 'administrator', 'GET', UPDATE_CORE, None),
    ('update-core-checked', 'administrator', 'GET', UPDATE_CORE, None, checked_core),
    ('update-core-force', 'administrator', 'GET', UPDATE_CORE + '?force-check=1', None),
    ('update-core-stale', 'administrator', 'GET', UPDATE_CORE, None,
     lambda native, users=None: native.wp('eval', STALE_UPDATES)),
    ('update-core-editor', 'editor', 'GET', UPDATE_CORE, None, checked_core),
    ('update-core-saved-enabled', 'administrator', 'GET', UPDATE_CORE + '?core-major-auto-updates-saved=enabled',
     None, checked_core),
    ('update-core-saved-disabled', 'administrator', 'GET',
     UPDATE_CORE + '?core-major-auto-updates-saved=disabled', None, checked_core),
    ('update-core-theme-error', 'administrator', 'GET', UPDATE_CORE + '?action=do-theme-upgrade', None,
     checked_core),
    ('update-core-plugin-error', 'administrator', 'GET', UPDATE_CORE + '?action=do-plugin-upgrade', None,
     checked_core),
    ('update-core-custom-action', 'administrator', 'GET', UPDATE_CORE + '?action=nothing-here', None,
     checked_core),
    ('update-core-custom-action-backslash', 'administrator', 'GET', UPDATE_CORE + '?action=a%5Cb%5C%5Cc', None,
     checked_core),
    ('update-core-major-enable', 'administrator', 'GET', MAJOR + '&value=enable&_wpnonce={nonce:coremajor}', None),
    ('update-core-major-disable', 'administrator', 'GET', MAJOR + '&value=disable&_wpnonce={nonce:coremajor}',
     None),
    ('update-core-major-other', 'administrator', 'GET', MAJOR + '&value=other&_wpnonce={nonce:coremajor}', None),
    ('update-core-major-bad-nonce', 'administrator', 'GET', MAJOR + '&value=disable&_wpnonce=0123456789', None),
    ('update-core-major-no-value', 'administrator', 'GET', MAJOR, None),
    ('update-core-upgrade', 'administrator', 'POST', UPDATE_CORE + '?action=do-core-upgrade',
     core_form(('version', '7.1.4'), ('locale', 'en_US'), ('upgrade', 'Update now')), checked_core),
    ('update-core-reinstall', 'administrator', 'POST', UPDATE_CORE + '?action=do-core-reinstall',
     core_form(('version', '7.1.4'), ('locale', 'en_US'), ('upgrade', 'Re-install now')), checked_core),
    ('update-core-dismiss', 'administrator', 'POST', UPDATE_CORE + '?action=do-core-upgrade',
     core_form(('version', '7.1.4'), ('locale', 'en_US'), ('dismiss', 'Hide this update')), checked_core),
    ('update-core-upgrade-bad-nonce', 'administrator', 'POST', UPDATE_CORE + '?action=do-core-upgrade',
     core_form(('upgrade', 'Update now'), nonce='0123456789'), checked_core),
    ('update-core-upgrade-editor', 'editor', 'POST', UPDATE_CORE + '?action=do-core-upgrade',
     core_form(('upgrade', 'Update now')), checked_core),
    ('update-core-plugins-frame', 'administrator', 'POST', UPDATE_CORE + '?action=do-plugin-upgrade',
     core_form(('checked[]', 'one/one.php'), ('checked[]', 'two.php'), ('upgrade', 'Update Plugins')), checked_core),
    ('update-core-plugins-frame-get', 'administrator', 'GET',
     UPDATE_CORE + '?action=do-plugin-upgrade&plugins=a%2Fa.php%2Cb%20c%2Fb.php&_wpnonce={nonce:upgradecore}',
     None, checked_core),
    ('update-core-themes-frame', 'administrator', 'POST', UPDATE_CORE + '?action=do-theme-upgrade',
     core_form(('checked[]', 'twentytwentyfive'), ('checked[]', 'nope'), ('upgrade', 'Update Themes')),
     checked_core),
    ('update-core-plugins-frame-bad-nonce', 'administrator', 'POST', UPDATE_CORE + '?action=do-plugin-upgrade',
     core_form(('checked[]', 'one/one.php'), nonce='0123456789'), checked_core),
    ('update-core-plugins-frame-editor', 'editor', 'POST', UPDATE_CORE + '?action=do-plugin-upgrade',
     core_form(('checked[]', 'one/one.php')), checked_core),
]


SITE_HEALTH = '/wp-admin/site-health.php'
SITE_HEALTH_PROGRAMS = [
    ('site-health', 'administrator', 'GET', SITE_HEALTH, None),
    ('site-health-info', 'administrator', 'GET', SITE_HEALTH + '?tab=debug', None),
    ('site-health-info-switched', 'administrator', 'GET', SITE_HEALTH + '?tab=debug', None, switched),
    ('site-health-info-options', 'administrator', 'GET', SITE_HEALTH + '?tab=debug', None,
     lambda native, users=None: (native.wp('option', 'update', 'users_can_register', '1'),
                                 native.wp('option', 'update', 'blog_public', '0'),
                                 native.wp('option', 'update', 'default_comment_status', 'closed'))),
    ('site-health-editor', 'editor', 'GET', SITE_HEALTH, None),
    ('site-health-counts', 'administrator', 'GET', SITE_HEALTH, None,
     health('{"good":"15","recommended":"3","critical":"1"}')),
    ('site-health-other-tab', 'administrator', 'GET', SITE_HEALTH + '?tab=elsewhere', None),
    ('site-health-version-check', 'administrator', 'GET', SITE_HEALTH + '?health-check-test-wp_version_check=1',
     None),
    ('site-health-https-updated', 'administrator', 'GET', SITE_HEALTH + '?https_updated=1', None),
    ('site-health-https-failed', 'administrator', 'GET', SITE_HEALTH + '?https_updated=0', None),
    ('site-health-closed-registration', 'administrator', 'GET', SITE_HEALTH, None,
     lambda native, users=None: (native.wp('option', 'update', 'users_can_register', '1'),
                                 native.wp('option', 'update', 'default_role', 'editor'),
                                 native.wp('option', 'update', 'blog_public', '0'))),
    ('site-health-switched-theme', 'administrator', 'GET', SITE_HEALTH, None, switched),
    *[('site-health-rest-' + test + ('' if role == 'administrator' else '-' + role), role, 'GET', '/index.php?rest_route=/wp-site-health/v1/tests/' + test, None,
       {'headers': {'X-WP-Nonce': '{nonce:restnonce}', **extra}})
      for test, role, extra in [
          ('loopback-requests', 'administrator', {}),
          ('https-status', 'administrator', {}),
          ('dotorg-communication', 'administrator', {}),
          ('background-updates', 'administrator', {}),
          ('page-cache', 'administrator', {}),
          ('authorization-header', 'administrator', {'Authorization': 'Basic dXNlcjpwd2Q='}),
          ('authorization-header', 'editor', {'Authorization': 'Basic dXNlcjpwd2Q='}),
      ]],
    ('site-health-rest-authorization-missing', 'administrator', 'GET',
     '/index.php?rest_route=/wp-site-health/v1/tests/authorization-header', None,
     {'headers': {'X-WP-Nonce': '{nonce:restnonce}'}}),
    ('site-health-rest-authorization-invalid', 'administrator', 'GET',
     '/index.php?rest_route=/wp-site-health/v1/tests/authorization-header', None,
     {'headers': {'X-WP-Nonce': '{nonce:restnonce}', 'Authorization': 'Basic dXNlcjpvdGhlcg=='}}),
    *[('site-health-ajax-' + test + ('' if role == 'administrator' else '-' + role), role, 'POST', '/wp-admin/admin-ajax.php',
       [('action', 'health-check-' + test), ('_ajax_nonce', nonce)])
      for test, role, nonce in [
          ('dotorg-communication', 'administrator', '{nonce:healthstatusadministrator}'),
          ('background-updates', 'administrator', '{nonce:healthstatusadministrator}'),
          ('loopback-requests', 'administrator', '{nonce:healthstatusadministrator}'),
          ('loopback-requests', 'editor', '{nonce:healthstatuseditor}'),
          ('dotorg-communication', 'author', '0123456789'),
      ]],
    ('site-health-rest-no-nonce', 'administrator', 'GET', '/index.php?rest_route=/wp-site-health/v1/tests/https-status',
     None),
]


PLUGIN_INSTALL = '/wp-admin/plugin-install.php'
PLUGIN_INSTALL_PROGRAMS = [
    ('plugin-install', 'administrator', 'GET', PLUGIN_INSTALL, None),
    ('plugin-install-upload', 'administrator', 'GET', PLUGIN_INSTALL + '?tab=upload', None),
    ('plugin-install-search', 'administrator', 'GET', PLUGIN_INSTALL + '?tab=search&type=term&s=forms', None),
    ('plugin-install-search-backslash', 'administrator', 'GET',
     PLUGIN_INSTALL + '?tab=search&type=term&s=a%5Cb%5C%5Cc', None),
    ('plugin-install-popular', 'administrator', 'GET', PLUGIN_INSTALL + '?tab=popular', None),
    ('plugin-install-recommended', 'administrator', 'GET', PLUGIN_INSTALL + '?tab=recommended', None),
    ('plugin-install-favorites', 'administrator', 'GET', PLUGIN_INSTALL + '?tab=favorites', None),
    ('plugin-install-information', 'administrator', 'GET',
     PLUGIN_INSTALL + '?tab=plugin-information&plugin=akismet', None),
    ('plugin-install-editor', 'editor', 'GET', PLUGIN_INSTALL, None),
]


THEME_INSTALL = '/wp-admin/theme-install.php'
THEME_INSTALL_PROGRAMS = [
    ('theme-install', 'administrator', 'GET', THEME_INSTALL, None),
    ('theme-install-browse', 'administrator', 'GET', THEME_INSTALL + '?browse=popular', None),
    ('theme-install-search', 'administrator', 'GET', THEME_INSTALL + '?search=dark', None),
    ('theme-install-upload', 'administrator', 'GET', THEME_INSTALL + '?upload', None),
    ('theme-install-editor', 'editor', 'GET', THEME_INSTALL, None),
]


def expire_update_screen_caches(native, users=None):
    # The page's load hooks check after one hour, while admin_init waits twelve.
    # An expired theme-roots cache also makes the theme check write fresh rows.
    native.wp('eval', """
        foreach (['update_plugins', 'update_themes'] as $name) {
            $current = get_site_transient($name);
            $current->last_checked = time() - 2 * HOUR_IN_SECONDS;
            set_site_transient($name, $current);
        }
        update_option('_site_transient_timeout_theme_roots', 1);
    """)


UPDATE = '/wp-admin/update.php'
UPDATE_PROGRAMS = [
    ('update-no-action', 'administrator', 'GET', UPDATE, None),
    ('update-no-action-expired-caches', 'administrator', 'GET', UPDATE, None, expire_update_screen_caches),
    ('update-custom-action', 'administrator', 'GET', UPDATE + '?action=nothing-here', None),
    ('update-custom-action-backslash', 'administrator', 'GET', UPDATE + '?action=a%5Cb%5C%5Cc', None),
    ('update-install-plugin', 'administrator', 'GET',
     UPDATE + '?action=install-plugin&plugin=wordpress-importer&_wpnonce={nonce:installimporter}', None),
    ('update-install-plugin-bad-nonce', 'administrator', 'GET',
     UPDATE + '?action=install-plugin&plugin=wordpress-importer&_wpnonce=0123456789', None),
    ('update-install-plugin-editor', 'editor', 'GET',
     UPDATE + '?action=install-plugin&plugin=wordpress-importer&_wpnonce=0123456789', None),
    ('update-install-theme', 'administrator', 'GET',
     UPDATE + '?action=install-theme&theme=twentytwentytwo&_wpnonce={nonce:installtheme}', None),
    ('update-upgrade-plugin', 'administrator', 'GET',
     UPDATE + '?action=upgrade-plugin&plugin=hello.php&_wpnonce={nonce:upgradehello}', None),
    ('update-activate-plugin', 'administrator', 'GET',
     UPDATE + '?action=activate-plugin&plugin=hello.php&_wpnonce={nonce:activatehello}', None),
    ('update-activate-plugin-success', 'administrator', 'GET',
     UPDATE + '?action=activate-plugin&success=true&plugin=hello.php&_wpnonce={nonce:activatehello}', None),
    ('update-activate-plugin-failure', 'administrator', 'GET',
     UPDATE + '?action=activate-plugin&failure=true&plugin=hello.php&_wpnonce={nonce:activatehello}', None),
    ('update-activate-plugin-failure-nope', 'administrator', 'GET',
     UPDATE + '?action=activate-plugin&failure=true&plugin=nope.php&_wpnonce={nonce:activatenope}', None),
    ('update-activate-plugin-failure-success', 'administrator', 'GET',
     UPDATE + '?action=activate-plugin&failure=true&success=true&plugin=hello.php&_wpnonce={nonce:activatehello}', None),
    ('update-activate-plugin-failure-bad-nonce', 'administrator', 'GET',
     UPDATE + '?action=activate-plugin&failure=true&plugin=hello.php&_wpnonce=0123456789', None),
    ('update-activate-plugin-success-editor', 'editor', 'GET',
     UPDATE + '?action=activate-plugin&success=true&plugin=hello.php&_wpnonce=0123456789', None),
    ('update-activate-plugin-success-bad-nonce', 'administrator', 'GET',
     UPDATE + '?action=activate-plugin&success=true&plugin=hello.php&_wpnonce=0123456789', None),
    ('update-upload-plugin', 'administrator', 'POST', UPDATE + '?action=upload-plugin',
     [('_wpnonce', '{nonce:pluginupload}'), ('_wp_http_referer', '/wp-admin/plugin-install.php')]),
    ('update-upgrade-theme', 'administrator', 'GET',
     UPDATE + '?action=upgrade-theme&theme=twentytwentyfour&_wpnonce={nonce:upgradetheme}', None),
    ('update-upgrade-plugin-editor', 'editor', 'GET',
     UPDATE + '?action=upgrade-plugin&plugin=hello.php&_wpnonce=0123456789', None),
    ('update-upgrade-theme-bad-nonce', 'administrator', 'GET',
     UPDATE + '?action=upgrade-theme&theme=twentytwentyfour&_wpnonce=0123456789', None),
    ('update-selected-empty', 'administrator', 'GET',
     UPDATE + '?action=update-selected&_wpnonce={nonce:bulkupdateplugins}', None),
    ('update-selected-themes-empty', 'administrator', 'GET',
     UPDATE + '?action=update-selected-themes&_wpnonce={nonce:bulkupdatethemes}', None,
     {'before_compare': mirror_pattern_caches}),
    ('update-selected-themes-named', 'administrator', 'GET',
     UPDATE + '?action=update-selected-themes&themes=twentytwentyfour%2Ctwentytwentythree&_wpnonce={nonce:bulkupdatethemes}',
     None, {'before_compare': mirror_pattern_caches}),
    ('update-selected-named-missing', 'administrator', 'GET',
     UPDATE + '?action=update-selected&plugins=nope%2Fnope.php&_wpnonce={nonce:bulkupdateplugins}', None),
    ('update-selected-named-missing-two', 'administrator', 'GET',
     UPDATE + '?action=update-selected&plugins=nope%2Fnope.php%2Cgone.php&_wpnonce={nonce:bulkupdateplugins}', None),
    ('update-selected-editor', 'editor', 'GET',
     UPDATE + '?action=update-selected&_wpnonce=0123456789', None),
    ('update-selected-bad-nonce', 'administrator', 'GET',
     UPDATE + '?action=update-selected&_wpnonce=0123456789', None),
    ('update-selected-themes-bad-nonce', 'administrator', 'GET',
     UPDATE + '?action=update-selected-themes&_wpnonce=0123456789', None),
    ('update-cancel-plugin-overwrite', 'administrator', 'GET',
     UPDATE + '?action=upload-plugin-cancel-overwrite&_wpnonce={nonce:cancelplugin}', None),
    ('update-cancel-theme-overwrite', 'administrator', 'GET',
     UPDATE + '?action=upload-theme-cancel-overwrite&_wpnonce={nonce:canceltheme}', None),
    ('update-upload-theme', 'administrator', 'POST', UPDATE + '?action=upload-theme',
     [('_wpnonce', '{nonce:themeupload}'), ('_wp_http_referer', '/wp-admin/theme-install.php')]),
    ('update-install-theme-bad-nonce', 'administrator', 'GET',
     UPDATE + '?action=install-theme&theme=twentytwentytwo&_wpnonce=0123456789', None),
]


def align_recently_edited(native):
    """NORMALISE.md, "Theme file editor tree": recently_edited holds absolute
    paths; the target's install directory reads as the reference's."""
    root = json.dumps(str(instance.ROOT.resolve()))[1:-1]
    site = json.dumps(str(instance.SITE.resolve()))[1:-1]
    db = instance.TARGET_DB
    native.sql(f"USE {db}; UPDATE {db}.wp_options SET option_value = REPLACE(option_value, '{root}', '{site}') "
               f"WHERE option_name = 'recently_edited'")


EDITED = {'before_compare': align_recently_edited}


def mirror_dirsize_cache(native):
    """NORMALISE.md, "Site Health directory sizes"."""
    native.wp('eval-file', str(instance.ROOT / 'harness/php/admin-core-check.php'), 'mirror-dirsize-cache')


# The size walk can end in a later second; the only time-stamped state it
# writes (dirsize_cache's timeout) is mirrored before the comparison.
SIZES = {'headers': {'X-WP-Nonce': '{nonce:restnonce}'}, 'before_compare': mirror_dirsize_cache, 'same_second': False}


ENTRY_PROGRAMS = [
    ('entry-install-helper', 'administrator', 'GET', '/wp-admin/install-helper.php', None),
    ('entry-install-helper-anonymous', 'subscriber', 'GET', '/wp-admin/install-helper.php', None),
    ('entry-upgrade-functions', 'administrator', 'GET', '/wp-admin/upgrade-functions.php', None),
    ('theme-editor', 'administrator', 'GET', '/wp-admin/theme-editor.php', None, EDITED),
    ('theme-editor-file', 'administrator', 'GET', '/wp-admin/theme-editor.php?file=theme.json&theme=twentytwentyfive',
     None, EDITED),
    ('theme-editor-template', 'administrator', 'GET',
     '/wp-admin/theme-editor.php?file=templates%2Fsingle.html&theme=twentytwentyfour', None, EDITED),
    ('theme-editor-inactive', 'administrator', 'GET', '/wp-admin/theme-editor.php?theme=twentytwentythree', None,
     EDITED),
    ('theme-editor-twice', 'administrator', 'GET', '/wp-admin/theme-editor.php?file=theme.json',
     None, {**EDITED, 'setup': lambda native, users=None: native.wp(
         'option', 'update', 'recently_edited', '["/elsewhere/a.css","/elsewhere/b.css"]', '--format=json')}),
    ('theme-editor-missing-file', 'administrator', 'GET', '/wp-admin/theme-editor.php?file=nothing.css', None),
    ('theme-editor-missing-theme', 'administrator', 'GET', '/wp-admin/theme-editor.php?theme=nothemehere', None),
    ('theme-editor-success', 'administrator', 'GET', '/wp-admin/theme-editor.php?a=1&file=theme.json', None, EDITED),
    ('theme-editor-editor', 'editor', 'GET', '/wp-admin/theme-editor.php', None),
    ('theme-editor-referer', 'administrator', 'GET',
     '/wp-admin/theme-editor.php?_wp_http_referer=%2Fwp-admin%2Fthemes.php%3Fpage%3D2', None, EDITED),
    ('theme-editor-referer-self', 'administrator', 'GET',
     '/wp-admin/theme-editor.php?_wp_http_referer=%2Fwp-admin%2Ftheme-editor.php%3Ffile%3Dtheme.json', None, EDITED),
    ('site-health-sizes', 'administrator', 'GET', '/index.php?rest_route=/wp-site-health/v1/directory-sizes', None,
     SIZES),
    ('site-health-sizes-editor', 'editor', 'GET', '/index.php?rest_route=/wp-site-health/v1/directory-sizes', None,
     {'headers': {'X-WP-Nonce': '{nonce:restnonce}'}}),
    ('site-health-ajax-sizes', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'health-check-get-sizes'), ('_ajax_nonce', '{nonce:healthadministrator}')],
     {'before_compare': mirror_dirsize_cache, 'same_second': False}),
    ('site-health-ajax-sizes-bad-nonce', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'health-check-get-sizes'), ('_ajax_nonce', '0123456789')]),
]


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
               ('switchtwentytwentyfive', 'switch-theme_twentytwentyfive'),
               ('activatenope', 'activate-plugin_nope.php'), ('activateindex', 'activate-plugin_index.php'),
               ('activatesub', 'activate-plugin_dir/file.php'), ('activatedots', 'activate-plugin_../nope.php'),
               ('activateback', 'activate-plugin_dir\\file.php'), ('activateabs', 'activate-plugin_/nope.php'),
               ('activatedir', 'activate-plugin_wp-content'), ('activatedrive', 'activate-plugin_c:/nope.php'),
               ('deactivatenope', 'deactivate-plugin_nope.php'), ('bulkplugins', 'bulk-plugins'),
               ('deactivateempty', 'deactivate-plugin_'), ('deactivateslash', 'deactivate-plugin_dir\\file.php'),
               ('deactivatespace', 'deactivate-plugin_ nope.php '),
               ('restore9003', 'restore-post_9003'), ('restore9004', 'restore-post_9004'),
               ('restore36', 'restore-post_36'), ('coremajor', 'core-major-auto-updates-nonce'),
               ('upgradecore', 'upgrade-core'), ('restnonce', 'wp_rest'),
               ('installimporter', 'install-plugin_wordpress-importer'),
               ('installtheme', 'install-theme_twentytwentytwo'),
               ('upgradehello', 'upgrade-plugin_hello.php'),
               ('bulkupdateplugins', 'bulk-update-plugins'), ('bulkupdatethemes', 'bulk-update-themes'),
               ('cancelplugin', 'plugin-upload-cancel-overwrite'), ('canceltheme', 'theme-upload-cancel-overwrite'),
               ('activatehello', 'activate-plugin_hello.php'), ('pluginupload', 'plugin-upload'),
               ('upgradetheme', 'upgrade-theme_twentytwentyfour'),
               ('themeupload', 'theme-upload'),
               ('updatepost1', 'update-post_1'),
               ('imageeditor1', 'image_editor-1'),
               ('updateuser1', 'update-user_1'),
               ('updateuser2', 'update-user_2'),
               ('getpermalink', 'getpermalink'),
               ('compressscripts', 'update_can_compress_scripts'),
               ('deletecomment1', 'delete-comment_1'),
               ('approvecomment1', 'approve-comment_1'),
               ('getcomments', 'get-comments'),
               ('replytocomment', 'replyto-comment'),
               ('unfilteredhtmlcomment', 'unfiltered-html-comment'),
               ('addmeta', 'add-meta'),
               ('deletemeta90001', 'delete-meta_90001'),
               ('deletemeta90002', 'delete-meta_90002'),
               ('deletemeta999999', 'delete-meta_999999'),
               ('internallinking', 'internal-linking'),
               ('findposts', 'find-posts'),
               ('samplepermalink', 'samplepermalink'),
               ('inlineedit', 'inlineeditnonce'),
               ('savewidgets', 'save-sidebar-widgets'),
               ('addmenuitem', 'add-menu_item'),
               ('fetchlistcomments', 'fetch-list-WP_Comments_List_Table'),
               ('fetchlistpostcomments', 'fetch-list-WP_Post_Comments_List_Table'),
               ('fetchlistunknown', 'fetch-list-NonExistent_List_Table'),
               ('savecolorscheme', 'save-color-scheme'),
               ('savewporg1', 'save_wporg_username_1'),
               ('removeinactivewidgets', 'remove-inactive-widgets'),
               ('trashpost90101', 'trash-post_90101'),
               ('trashpost1', 'trash-post_1'), ('untrashpost1', 'untrash-post_1'),
               ('trashpost2', 'trash-post_2'), ('untrashpost2', 'untrash-post_2'),
               ('untrashpost90102', 'untrash-post_90102'),
               ('deletepage90103', 'delete-page_90103'),
               ('deletepage90104', 'delete-page_90104'),
               ('setthumb1', 'set_post_thumbnail-1'),
               ('setattthumb', 'set-attachment-thumbnail'),
               ('updatepost90201', 'update-post_90201'),
               ('mediasend', 'media-send-to-editor'),
               ('deletebookmark90210', 'delete-bookmark_90210'),
               ('deletebookmark999999', 'delete-bookmark_999999'),
               ('addbookmark', 'add-bookmark'),
               ('updatebookmark90210', 'update-bookmark_90210'),
               ('updatecomment1', 'update-comment_1'),
               ('deletecomment1', 'delete-comment_1'),
               ('approvecomment1', 'approve-comment_1'),
               ('deletecomment999999', 'delete-comment_999999'),
               ('bulkbookmarks', 'bulk-bookmarks'),
               ('resetpw2', 'reset-password-for-2'),
               ('resetpw999999', 'reset-password-for-999999'),
               ('updates', 'updates'),
               ('authapp', 'authorize_application_password'),
               ('addlinkcat', 'add-link-category'),
               ('adduser', 'add-user')]


def made_nonces(native, root, users, nonces, *, role='administrator', actions=MADE_NONCES):
    from urllib.parse import unquote
    cookie = dict(part.split('=', 1) for part in users[role]['cookie'].split('; '))
    logged_in = unquote(next(v for k, v in cookie.items() if k.startswith('wordpress_logged_in_')))
    out = native.wp('eval-file', str(root / 'harness/php/admin-core-check.php'), 'nonces',
                    str(users[role]['id']), logged_in, *[a for _, a in actions], check_missing=True)
    made = json.loads(out.splitlines()[-1])
    for key, action in actions:
        nonces[key] = made[action]


def core_nonces(fetch, users, nonces):
    """Each role's dashboard nonces and Quick Draft post ID."""
    for role in ROLES:
        page = fetch(instance.reference_base(), '/wp-admin/', {'Cookie': users[role]['cookie']})['body']
        for name, field in [('closed', 'closedpostboxesnonce'), ('order', 'meta-box-order-nonce'),
                            ('welcome', 'welcomepanelnonce'), ('screen', 'screenoptionnonce')]:
            found = re.search(r'name="%s" value="([0-9a-f]+)"' % field, page)
            nonces[name + role] = found.group(1) if found else '0123456789'
        health = re.search(r'"site_status_result":"([0-9a-f]+)"', page)
        nonces['health' + role] = health.group(1) if health else '0123456789'
        status = re.search(r'"nonce":\{"site_status":"([0-9a-f]+)"', page)
        nonces['healthstatus' + role] = status.group(1) if status else '0123456789'
        events = re.search(r'communityEventsData = \{"nonce":"([0-9a-f]+)"', page)
        nonces['events' + role] = events.group(1) if events else '0123456789'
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
LINK = '/wp-admin/link.php'


COMMENT = '/wp-admin/comment.php'
COMMENT_EDIT = COMMENT + '?action=editcomment&c=1'


def customize_auto_drafts(native, users):
    """Give the Customizer older, dismissed and other-user drafts to filter."""
    administrator = user_id(users, 'administrator')
    editor = user_id(users, 'editor')
    native.wp('eval', f"""
        foreach ([
            [1, {administrator}, false],
            [2, {administrator}, false],
            [3, {administrator}, true],
            [4, {editor}, false],
        ] as [$day, $author, $dismissed]) {{
            $id = wp_insert_post([
                'post_type' => 'customize_changeset',
                'post_status' => 'auto-draft',
                'post_name' => "12345678-1234-4123-8123-00000000000$day",
                'post_date' => "2040-01-0$day 00:00:00",
                'post_author' => $author,
                'post_content' => '{{}}',
            ], true);
            if (is_wp_error($id)) {{
                throw new RuntimeException($id->get_error_message());
            }}
            if ($dismissed) {{
                add_post_meta($id, '_customize_restore_dismissed', true);
            }}
        }}
    """)


def comment_edit_fixture(native, users=None):
    native.wp('eval',
              "update_option('thread_comments', 1); update_option('thread_comments_depth', 3); "
              "update_option('gmt_offset', 5.5); global $wpdb; "
              "$wpdb->update($wpdb->comments, ['comment_date' => '2026-11-15 10:20:30', "
              "'comment_date_gmt' => '2026-11-15 04:50:30', 'comment_type' => 'comment'], ['comment_ID' => 1]); "
              "$post = (int) get_comment(1)->comment_post_ID; "
              "$base = ['comment_post_ID' => $post, 'comment_type' => 'comment', "
              "'comment_approved' => '1', 'comment_date' => '2026-11-14 12:00:00', "
              "'comment_date_gmt' => '2026-11-14 06:30:00']; "
              "$wpdb->insert($wpdb->comments, $base + ['comment_ID' => 90240, "
              "'comment_author' => \"Pat & Friends\", 'comment_content' => '<strong>An older comment.</strong>']); "
              "$wpdb->insert($wpdb->comments, $base + ['comment_ID' => 90241, "
              "'comment_author' => 'Child', 'comment_content' => 'An existing reply.', 'comment_parent' => 1]); "
              "wp_update_comment_count_now($post);")


def comment_edit_form(*fields, nonce='{nonce:updatecomment1}'):
    return [('action', 'editedcomment'), ('comment_ID', '1'), ('comment_post_ID', '1'),
            ('c', '1'), ('p', '1'), ('_wpnonce', nonce), ('_wp_http_referer', COMMENT_EDIT),
            *fields]


def link_fixture(native, users=None):
    native.wp('eval',
              "update_option('link_manager_enabled', 1); update_option('gmt_offset', 5.5); "
              "require_once ABSPATH . 'wp-admin/includes/bookmark.php'; "
              "$cat = wp_insert_term('Friends of the site', 'link_category'); "
              "global $wpdb; $wpdb->insert($wpdb->links, ['link_id' => 90210, "
              "'link_name' => 'Existing Link', 'link_url' => 'https://example.com/old', "
              "'link_notes' => 'Keep this note', 'link_rating' => 3]); "
              "wp_set_link_cats(90210, [$cat['term_id']]);")


def link_list_fixture(native, users=None):
    link_fixture(native)
    native.wp('eval',
              "require_once ABSPATH . 'wp-admin/includes/bookmark.php'; "
              "wp_insert_link(['link_name' => \"Editor's \\\"Private\\\" Link\", "
              "'link_url' => 'https://www.example.com/abcdefghijklmnopqrstuvwxyz/path?a=1&b=2', "
              "'link_rating' => 7, 'link_visible' => 'N', 'link_rel' => 'friend met', "
              "'link_category' => [get_option('default_link_category')]]);")


def link_form_layout_fixture(native, users):
    link_fixture(native)
    uid = user_id(users, 'administrator')
    native.wp('eval',
              f"update_user_option({uid}, 'screen_layout_link', 1, true); "
              f"update_user_option({uid}, 'closedpostboxes_link', ['linkcategorydiv'], true); "
              f"update_user_option({uid}, 'metaboxhidden_link', ['linktargetdiv'], true); "
              f"update_user_option({uid}, 'meta-box-order_link', ['side' => 'linkadvanceddiv,linksubmitdiv', "
              "'normal' => 'linkxfndiv,linkcategorydiv,linktargetdiv'], true);")


PROGRAMS = [
    ('row-trash-post', 'administrator', 'GET',
     '/wp-admin/post.php?post=1&action=trash&_wpnonce={nonce:trashpost1}', None,
     {'headers': {'Referer': '/wp-admin/edit.php?deleted=1&ids=5'}}),
    ('row-trash-page', 'administrator', 'GET',
     '/wp-admin/post.php?post=2&action=trash&_wpnonce={nonce:trashpost2}', None,
     {'headers': {'Referer': '/wp-admin/edit.php?post_type=page'}}),
    ('row-restore-post', 'administrator', 'GET',
     '/wp-admin/post.php?post=1&action=untrash&_wpnonce={nonce:untrashpost1}', None,
     {'setup': lambda native, users: native.wp('eval', 'wp_trash_post(1);'),
      'headers': {'Referer': '/wp-admin/edit.php?post_status=trash'}}),
    ('row-restore-page', 'administrator', 'GET',
     '/wp-admin/post.php?post=2&action=untrash&_wpnonce={nonce:untrashpost2}', None,
     {'setup': lambda native, users: native.wp('eval', 'wp_trash_post(2);'),
      'headers': {'Referer': '/wp-admin/edit.php?post_type=page&post_status=trash'}}),
    ('row-trash-bad-nonce', 'administrator', 'GET',
     '/wp-admin/post.php?post=1&action=trash&_wpnonce=0123456789', None,
     {'headers': {'Referer': '/wp-admin/edit.php'}}),
    ('row-trash-denied', 'author', 'GET',
     '/wp-admin/post.php?post=1&action=trash&_wpnonce={nonce:author_trashpost1}', None),
    ('row-trash-locked', 'administrator', 'GET',
     '/wp-admin/post.php?post=1&action=trash&_wpnonce={nonce:trashpost1}', None,
     {'setup': lambda native, users: native.wp(
         'post', 'meta', 'update', '1', '_edit_lock', f"2000000000:{user_id(users, 'editor')}")}),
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
    ('theme-activate-pretty', 'administrator', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=twentytwentyfour&_wpnonce={nonce:switchtwentytwentyfour}', None,
     {**SWITCH, 'setup': lambda native, users=None: native.wp('rewrite', 'structure', '/%postname%/')}),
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
    ('theme-activate-bad-nonce-referer-backslash', 'administrator', 'GET',
     '/wp-admin/themes.php?action=activate&stylesheet=twentytwentyfour&_wpnonce=0123456789'
     '&_wp_http_referer=%2Fwp-admin%2Fthemes.php%3Fs%3Da%5Cb%5C%5Cc', None),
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
    # plugins.php actions on a site without plugins.
    ('plugin-rest-empty', 'administrator', 'GET', '/?rest_route=/wp/v2/plugins', None,
     {'headers': {'X-WP-Nonce': '{nonce:restnonce}'}}),
    ('plugin-rest-empty-filtered', 'administrator', 'GET',
     '/?rest_route=/wp/v2/plugins&context=edit&status=active&search=example', None,
     {'headers': {'X-WP-Nonce': '{nonce:restnonce}'}}),
    ('plugin-activate-missing', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce={nonce:activatenope}', None),
    ('plugin-activate-no-header', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=index.php&_wpnonce={nonce:activateindex}', None),
    ('plugin-activate-subdir', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=dir%2Ffile.php&_wpnonce={nonce:activatesub}', None),
    ('plugin-activate-dotdot', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=..%2Fnope.php&_wpnonce={nonce:activatedots}', None),
    ('plugin-activate-backslash-path', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=dir%5Cfile.php&_wpnonce={nonce:activateback}', None),
    ('plugin-activate-absolute', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=%2Fnope.php&_wpnonce={nonce:activateabs}', None),
    ('plugin-activate-drive', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=c%3A%2Fnope.php&_wpnonce={nonce:activatedrive}', None),
    ('plugin-activate-bad-nonce', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789', None),
    ('plugin-activate-bad-nonce-referer-backslash', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789'
     '&_wp_http_referer=%2Fwp-admin%2Fplugins.php%3Fs%3Da%5Cb%5C%5Cc', None),
    ('plugin-activate-bad-nonce-referer-other-host', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789'
     '&_wp_http_referer=http%3A%2F%2Fexample.org%2Fwp-admin%2Fplugins.php', None),
    ('plugin-activate-bad-nonce-referer-protocol-relative', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789'
     '&_wp_http_referer=%2F%2Fexample.org%2Fplugins.php', None),
    ('plugin-activate-bad-nonce-referer-relative', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789'
     '&_wp_http_referer=plugins.php%3Fs%3Dabc', None),
    ('plugin-activate-bad-nonce-referer-scheme', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789'
     '&_wp_http_referer=javascript%3Aalert(1)', None),
    ('plugin-activate-bad-nonce-referer-updated', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789'
     '&_wp_http_referer=%2Fwp-admin%2Fplugins.php%3Fupdated%3D1%26s%3Dx', None),
    ('plugin-activate-bad-nonce-referer-chars', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=activate&plugin=nope.php&_wpnonce=0123456789'
     '&_wp_http_referer=%2Fwp-admin%2Fplugins.php%3Fs%3Da%20b%7Bc%7D%23frag', None),
    ('plugin-deactivate', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=deactivate&plugin=nope.php&plugin_status=inactive&paged=2'
     '&_wpnonce={nonce:deactivatenope}', None),
    ('plugin-deactivate-empty', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=deactivate&plugin=&_wpnonce={nonce:deactivateempty}', None),
    ('plugin-deactivate-backslash', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=deactivate&plugin=dir%5Cfile.php&plugin_status=active'
     '&_wpnonce={nonce:deactivateslash}', None),
    ('plugin-deactivate-spaces', 'administrator', 'GET',
     '/wp-admin/plugins.php?action=deactivate&plugin=%20nope.php%20&_wpnonce={nonce:deactivatespace}', None),
    ('plugin-activate-selected', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'activate-selected'), ('checked[]', 'nope.php'), ('checked[]', 'other.php'),
      ('_wpnonce', '{nonce:bulkplugins}'), ('plugin_status', 'all'), ('paged', '1')], recently),
    ('plugin-activate-selected-empty', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'activate-selected'), ('_wpnonce', '{nonce:bulkplugins}')]),
    ('plugin-deactivate-selected', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'deactivate-selected'), ('checked[]', 'nope.php'), ('_wpnonce', '{nonce:bulkplugins}')]),
    ('plugin-delete-selected-empty', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('_wpnonce', '{nonce:bulkplugins}')]),
    ('plugin-delete-selected', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('checked[]', 'nope/nope.php'), ('checked[]', 'other/other.php'),
      ('_wpnonce', '{nonce:bulkplugins}'), ('plugin_status', 'all'), ('paged', '1')]),
    ('plugin-delete-selected-referer', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('checked[]', 'nope/nope.php'), ('_wpnonce', '{nonce:bulkplugins}'),
      ('_wp_http_referer', '/wp-admin/plugins.php?plugin_status=all&paged=2')]),
    ('plugin-delete-selected-referer-self', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('checked[]', 'nope/nope.php'), ('_wpnonce', '{nonce:bulkplugins}'),
      ('_wp_http_referer', '/wp-admin/plugins.php')]),
    ('plugin-delete-verified', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('verify-delete', '1'), ('checked[]', 'nope/nope.php'),
      ('checked[]', 'other/dir/other.php'), ('_wpnonce', '{nonce:bulkplugins}'),
      ('plugin_status', 'all'), ('paged', '1')]),
    ('plugin-delete-verified-one', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('verify-delete', '1'), ('checked[]', 'nope/nope.php'),
      ('_wpnonce', '{nonce:bulkplugins}'), ('plugin_status', 'inactive'), ('paged', '2')]),
    ('plugin-delete-verified-bad-nonce', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('verify-delete', '1'), ('checked[]', 'nope/nope.php'),
      ('_wpnonce', '0123456789')]),
    ('plugin-deleted-notice', 'administrator', 'GET', '/wp-admin/plugins.php?deleted=1', None),
    ('plugin-delete-selected-invalid', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('checked[]', 'nope/nope.php'), ('checked[]', '../x/x.php'),
      ('_wpnonce', '{nonce:bulkplugins}'), ('plugin_status', 'inactive'), ('paged', '2')]),
    ('plugin-delete-selected-drive', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('checked[]', 'c:/x.php'), ('_wpnonce', '{nonce:bulkplugins}')]),
    ('plugin-delete-selected-bad-nonce', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'delete-selected'), ('checked[]', 'nope/nope.php'), ('_wpnonce', '0123456789')]),
    ('plugin-bulk-bad-nonce', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', 'activate-selected'), ('checked[]', 'nope.php'), ('_wpnonce', '0123456789')]),
    ('plugin-clear-recent', 'administrator', 'POST', '/wp-admin/plugins.php',
     [('action', '-1'), ('clear-recent-list', 'Clear List'), ('plugin_status', 'recently_activated')], recently),
    ('plugin-auto-update', 'administrator', 'GET', '/wp-admin/plugins.php?action=enable-auto-update&plugin=nope.php',
     None),
    ('plugins-recently-active', 'administrator', 'GET', '/wp-admin/plugins.php?plugin_status=recently_activated',
     None, recently),
    # The all-content export, once the fixture's shared term IDs (one term in
    # two taxonomies, which WordPress has not created since 4.3) are split
    # off: wprs refuses exports that would list shared terms.
    ('export-all', 'administrator', 'GET', '/wp-admin/export.php?download=true&content=all', None, unshared_terms),
    ('export-default', 'administrator', 'GET', '/wp-admin/export.php?download=1', None, unshared_terms),
    ('export-all-pretty', 'administrator', 'GET', '/wp-admin/export.php?download=true&content=all', None,
     lambda native, users=None: (unshared_terms(native),
                                 native.wp('option', 'update', 'permalink_structure', '/%year%/%monthnum%/%postname%/'))),
    ('export-pages-pretty', 'administrator', 'GET', '/wp-admin/export.php?download=true&content=pages&page_author=0'
     '&page_start_date=0&page_end_date=0&page_status=0', None,
     lambda native, users=None: native.wp('option', 'update', 'permalink_structure', '/index.php/%postname%/')),
    ('export-site-icon', 'administrator', 'GET', '/wp-admin/export.php?download=true&content=posts&cat=0&post_author=0'
     '&post_start_date=0&post_end_date=0&post_status=publish', None,
     lambda native, users=None: native.wp('eval',
         "$id = wp_insert_post(array('post_type'=>'attachment','post_status'=>'inherit',"
         "'post_title'=>'Icon','post_mime_type'=>'image/png','guid'=>'http://example.org/icon.png'));"
         "update_post_meta($id, '_wp_attached_file', '2026/11/icon.png');"
         "update_post_meta($id, '_wp_attachment_metadata', array('width'=>512,'height'=>512,'file'=>'2026/11/icon.png',"
         "'sizes'=>array('thumbnail'=>array('file'=>'icon-150x150.png','width'=>150,'height'=>150,'mime-type'=>'image/png'))));"
         "update_option('site_icon', $id);")),
    # The Events and News widget's Ajax calls, offline.
    ('dashboard-news', 'administrator', 'GET',
     '/wp-admin/admin-ajax.php?action=dashboard-widgets&widget=dashboard_primary&pagenow=dashboard', None),
    ('dashboard-news-editor', 'editor', 'GET',
     '/wp-admin/admin-ajax.php?action=dashboard-widgets&widget=dashboard_primary&pagenow=dashboard', None),
    ('dashboard-news-cached', 'administrator', 'GET', '/wp-admin/', None,
     {'setup': lambda native, users: native.wp('eval', 'set_transient("dash_v2_" . md5("dashboard_primary_en_US"), '
                                               '"<div class=\\"rss-widget\\">cached</div>", 3600);')}),
    ('community-events', 'administrator', 'POST', AJAX,
     [('action', 'get-community-events'), ('_wpnonce', '{nonce:eventsadministrator}'), ('timezone', 'UTC')]),
    ('community-events-search', 'author', 'POST', AJAX,
     [('action', 'get-community-events'), ('_wpnonce', '{nonce:eventsauthor}'), ('location', 'Perth'),
      ('timezone', 'Australia/Perth')]),
    ('community-events-bad-nonce', 'author', 'POST', AJAX,
     [('action', 'get-community-events'), ('_wpnonce', '0123456789')]),
    # Site Health results the status screen reports, and the widget reading them.
    ('site-health-result', 'administrator', 'POST', AJAX,
     [('action', 'health-check-site-status-result'), ('_wpnonce', '{nonce:healthadministrator}'),
      ('counts[good]', '14'), ('counts[recommended]', '2'), ('counts[critical]', '0')]),
    ('site-health-result-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'health-check-site-status-result'), ('_wpnonce', '0123456789'), ('counts[good]', '1')]),
    ('site-health-result-editor', 'editor', 'POST', AJAX,
     [('action', 'health-check-site-status-result'), ('_ajax_nonce', '{nonce:healtheditor}'), ('counts[good]', '1')]),
    ('dashboard-health-good', 'administrator', 'GET', '/wp-admin/', None, health('{"good":"20","recommended":"0","critical":"0"}')),
    ('dashboard-health-one', 'administrator', 'GET', '/wp-admin/', None, health('{"good":"19","recommended":"1","critical":"0"}')),
    ('dashboard-health-some', 'administrator', 'GET', '/wp-admin/', None, health('{"good":"17","recommended":"3","critical":"0"}')),
    ('dashboard-health-critical', 'administrator', 'GET', '/wp-admin/', None, health('{"good":"17","recommended":"2","critical":"1"}')),
    ('dashboard-health-criticals', 'administrator', 'GET', '/wp-admin/', None, health('{"good":"16","recommended":"0","critical":"4"}')),
    # "Remind me later" on the admin email check, just now and long ago.
    ('dashboard-remind-later', 'administrator', 'GET', '/wp-admin/?admin_email_remind_later=1', None,
     lambda native, users=None: native.wp('option', 'update', 'admin_email_lifespan',
                                          str(int(__import__('time').time()) + 3 * 86400))),
    ('dashboard-remind-later-stale', 'administrator', 'GET', '/wp-admin/index.php?admin_email_remind_later=1', None),
    # Update checks that are due on admin_init, with wordpress.org out of
    # reach: each transient's last_checked is stamped.
    ('dashboard-stale-updates', 'administrator', 'GET', '/wp-admin/', None,
     lambda native, users=None: native.wp('eval', STALE_UPDATES)),
    ('dashboard-missing-core-update', 'editor', 'GET', '/wp-admin/', None,
     lambda native, users=None: native.wp('transient', 'delete', 'update_core', '--network')),
    # Saved layouts read back by the dashboard.
    ('dashboard-layout', 'administrator', 'GET', '/wp-admin/', None, layouts),
    *REVISION_PROGRAMS,
    *UPDATE_CORE_PROGRAMS,
    *SITE_HEALTH_PROGRAMS,
    *PLUGIN_INSTALL_PROGRAMS,
    *THEME_INSTALL_PROGRAMS,
    *UPDATE_PROGRAMS,
    *ENTRY_PROGRAMS,
    # Core utility admin-ajax actions (src/admin/utility_ajax.rs).
    ('ajax-date-format', 'administrator', 'POST', AJAX,
     [('action', 'date_format'), ('date', 'F j, Y')]),
    ('ajax-date-format-tags', 'administrator', 'POST', AJAX,
     [('action', 'date_format'), ('date', '<b>Y-m-d</b>')]),
    ('ajax-time-format', 'administrator', 'POST', AJAX,
     [('action', 'time_format'), ('date', 'g:i a')]),
    ('ajax-time-format-empty', 'administrator', 'POST', AJAX,
     [('action', 'time_format'), ('date', '')]),
    ('ajax-autocomplete-user', 'administrator', 'GET', AJAX + '?action=autocomplete-user&term=ad', None),
    ('ajax-tag-search-cat', 'administrator', 'GET', AJAX + '?action=ajax-tag-search&tax=category&q=Un', None),
    ('ajax-tag-search-comma', 'administrator', 'GET', AJAX + '?action=ajax-tag-search&tax=category&q=foo,+Un', None),
    ('ajax-tag-search-short', 'administrator', 'GET', AJAX + '?action=ajax-tag-search&tax=category&q=U', None),
    ('ajax-tag-search-missing-tax', 'administrator', 'GET', AJAX + '?action=ajax-tag-search&q=Un', None),
    ('ajax-tag-search-bad-tax', 'administrator', 'GET', AJAX + '?action=ajax-tag-search&tax=nope&q=Un', None),
    ('ajax-tag-search-subscriber', 'subscriber', 'GET', AJAX + '?action=ajax-tag-search&tax=category&q=Un', None),
    ('ajax-get-permalink', 'administrator', 'POST', AJAX,
     [('action', 'get-permalink'), ('post_id', '1'), ('getpermalinknonce', '{nonce:getpermalink}')]),
    ('ajax-get-permalink-zero', 'administrator', 'POST', AJAX,
     [('action', 'get-permalink'), ('post_id', '0'), ('getpermalinknonce', '{nonce:getpermalink}')]),
    ('ajax-get-permalink-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'get-permalink'), ('post_id', '1'), ('getpermalinknonce', '0123456789')]),
    ('ajax-remove-post-lock', 'administrator', 'POST', AJAX,
     [('action', 'wp-remove-post-lock'), ('post_ID', '1'), ('active_post_lock', '1700000000:1'),
      ('_wpnonce', '{nonce:updatepost1}')],
     lambda native, users=None: native.wp('post', 'meta', 'update', '1', '_edit_lock', '1700000000:1')),
    ('ajax-remove-post-lock-other-user', 'administrator', 'POST', AJAX,
     [('action', 'wp-remove-post-lock'), ('post_ID', '1'), ('active_post_lock', '1700000000:2'),
      ('_wpnonce', '{nonce:updatepost1}')]),
    ('ajax-remove-post-lock-missing', 'administrator', 'POST', AJAX,
     [('action', 'wp-remove-post-lock'), ('post_ID', '999999'), ('active_post_lock', '1700000000:1'),
      ('_wpnonce', '{nonce:updatepost1}')]),
    ('ajax-remove-post-lock-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'wp-remove-post-lock'), ('post_ID', '1'), ('active_post_lock', '1700000000:1'),
      ('_wpnonce', '0123456789')]),
    ('ajax-destroy-sessions-self', 'administrator', 'POST', AJAX,
     [('action', 'destroy-sessions'), ('user_id', '1'), ('nonce', '{nonce:updateuser1}')]),
    ('ajax-destroy-sessions-other', 'administrator', 'POST', AJAX,
     [('action', 'destroy-sessions'), ('user_id', '2'), ('nonce', '{nonce:updateuser2}')]),
    ('ajax-destroy-sessions-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'destroy-sessions'), ('user_id', '1'), ('nonce', '0123456789')]),
    ('ajax-destroy-sessions-missing', 'administrator', 'POST', AJAX,
     [('action', 'destroy-sessions'), ('user_id', '999999'), ('nonce', '{nonce:updateuser1}')]),
    ('ajax-compression-test-1', 'administrator', 'GET', AJAX + '?action=wp-compression-test&test=1', None),
    ('ajax-compression-test-2-unavailable', 'administrator', 'GET', AJAX + '?action=wp-compression-test&test=2', None,
     {'headers': {'Accept-Encoding': 'identity'}}),
    ('ajax-compression-test-no-param', 'administrator', 'GET', AJAX + '?action=wp-compression-test', None),
    ('ajax-compression-test-yes', 'administrator', 'GET',
     AJAX + '?action=wp-compression-test&test=yes&_wpnonce={nonce:compressscripts}', None),
    ('ajax-compression-test-no', 'administrator', 'GET',
     AJAX + '?action=wp-compression-test&test=no&_wpnonce={nonce:compressscripts}', None),
    ('ajax-compression-test-bad-nonce', 'administrator', 'GET',
     AJAX + '?action=wp-compression-test&test=yes&_wpnonce=0123456789', None),
    ('ajax-compression-test-editor', 'editor', 'GET', AJAX + '?action=wp-compression-test&test=1', None),
    # Comment admin-ajax actions (src/admin/comment_ajax.rs).
    ('ajax-delete-comment-trash', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('trash', '1'), ('_ajax_nonce', '{nonce:deletecomment1}')]),
    ('ajax-delete-comment-trash-paged', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('trash', '1'), ('_ajax_nonce', '{nonce:deletecomment1}'),
      ('_total', '1'), ('_per_page', '20'), ('_page', '1'),
      ('_url', 'http://127.0.0.1/wp-admin/edit-comments.php')]),
    ('ajax-delete-comment-untrash', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('untrash', '1'), ('_ajax_nonce', '{nonce:deletecomment1}')],
     lambda native, users=None: native.wp('comment', 'delete', '1')),
    ('ajax-delete-comment-spam', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('spam', '1'), ('_ajax_nonce', '{nonce:deletecomment1}')]),
    ('ajax-delete-comment-unspam', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('unspam', '1'), ('_ajax_nonce', '{nonce:deletecomment1}')],
     lambda native, users=None: native.wp('comment', 'spam', '1')),
    ('ajax-delete-comment-delete', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('delete', '1'), ('_ajax_nonce', '{nonce:deletecomment1}')],
     lambda native, users=None: native.wp('comment', 'delete', '1')),
    ('ajax-delete-comment-missing', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '999999'), ('trash', '1'), ('_ajax_nonce', '{nonce:deletecomment1}')]),
    ('ajax-delete-comment-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('trash', '1'), ('_ajax_nonce', '0123456789')]),
    ('ajax-delete-comment-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('trash', '1'), ('_ajax_nonce', '0123456789')]),
    ('ajax-delete-comment-no-op', 'administrator', 'POST', AJAX,
     [('action', 'delete-comment'), ('id', '1'), ('_ajax_nonce', '{nonce:deletecomment1}')]),
    ('ajax-dim-comment-unapprove', 'administrator', 'POST', AJAX,
     [('action', 'dim-comment'), ('id', '1'), ('new', 'unapproved'), ('_ajax_nonce', '{nonce:approvecomment1}')]),
    ('ajax-dim-comment-approve', 'administrator', 'POST', AJAX,
     [('action', 'dim-comment'), ('id', '1'), ('new', 'approved'), ('_ajax_nonce', '{nonce:approvecomment1}')],
     lambda native, users=None: native.wp('comment', 'unapprove', '1')),
    ('ajax-dim-comment-same', 'administrator', 'POST', AJAX,
     [('action', 'dim-comment'), ('id', '1'), ('new', 'approved'), ('_ajax_nonce', '{nonce:approvecomment1}')]),
    ('ajax-dim-comment-missing', 'administrator', 'POST', AJAX,
     [('action', 'dim-comment'), ('id', '999999'), ('new', 'approved'), ('_ajax_nonce', '{nonce:approvecomment1}')]),
    ('ajax-dim-comment-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'dim-comment'), ('id', '1'), ('new', 'unapproved'), ('_ajax_nonce', '0123456789')]),
    ('ajax-dim-comment-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'dim-comment'), ('id', '1'), ('new', 'unapproved'), ('_ajax_nonce', '0123456789')]),
    ('ajax-get-comments', 'administrator', 'POST', AJAX,
     [('action', 'get-comments'), ('p', '1'), ('_ajax_nonce', '{nonce:getcomments}')]),
    ('ajax-get-comments-empty', 'administrator', 'POST', AJAX,
     [('action', 'get-comments'), ('p', '2'), ('_ajax_nonce', '{nonce:getcomments}')]),
    ('ajax-get-comments-zero', 'administrator', 'POST', AJAX,
     [('action', 'get-comments'), ('p', '0'), ('_ajax_nonce', '{nonce:getcomments}')]),
    ('ajax-get-comments-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'get-comments'), ('p', '1'), ('_ajax_nonce', '0123456789')]),
    ('ajax-get-comments-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'get-comments'), ('p', '1'), ('_ajax_nonce', '{nonce:getcomments}')]),
    ('ajax-replyto-comment-table', 'administrator', 'POST', AJAX,
     [('action', 'replyto-comment'), ('comment_post_ID', '1'), ('comment_ID', '1'),
      ('content', 'A reply from admin.'), ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}'),
      ('_wp_unfiltered_html_comment', '{nonce:unfilteredhtmlcomment}')]),
    ('ajax-replyto-comment-single', 'administrator', 'POST', AJAX,
     [('action', 'replyto-comment'), ('comment_post_ID', '1'), ('comment_ID', '1'), ('mode', 'single'),
      ('content', 'A single-mode reply.'), ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}'),
      ('_wp_unfiltered_html_comment', '{nonce:unfilteredhtmlcomment}')]),
    ('ajax-replyto-comment-dashboard', 'administrator', 'POST', AJAX,
     [('action', 'replyto-comment'), ('comment_post_ID', '1'), ('comment_ID', '1'), ('mode', 'dashboard'),
      ('content', 'A dashboard reply.'), ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}'),
      ('_wp_unfiltered_html_comment', '{nonce:unfilteredhtmlcomment}')]),
    ('ajax-replyto-comment-approve-parent', 'administrator', 'POST', AJAX,
     [('action', 'replyto-comment'), ('comment_post_ID', '1'), ('comment_ID', '1'), ('approve_parent', '1'),
      ('content', 'Approving parent on reply.'), ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}'),
      ('_wp_unfiltered_html_comment', '{nonce:unfilteredhtmlcomment}')],
     lambda native, users=None: native.wp('comment', 'unapprove', '1')),
    ('ajax-replyto-comment-empty', 'administrator', 'POST', AJAX,
     [('action', 'replyto-comment'), ('comment_post_ID', '1'), ('comment_ID', '1'),
      ('content', '   '), ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}')]),
    ('ajax-replyto-comment-missing-post', 'administrator', 'POST', AJAX,
     [('action', 'replyto-comment'), ('comment_post_ID', '999999'), ('comment_ID', '0'),
      ('content', 'Reply to missing post.'), ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}')]),
    ('ajax-replyto-comment-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'replyto-comment'), ('comment_post_ID', '1'), ('comment_ID', '1'),
      ('content', 'Bad nonce reply.'), ('_ajax_nonce-replyto-comment', '0123456789')]),
    ('ajax-edit-comment-table', 'administrator', 'POST', AJAX,
     [('action', 'edit-comment'), ('comment_ID', '1'), ('checkbox', '1'),
      ('content', 'Edited comment body.'), ('newcomment_author', 'Updated Author'),
      ('newcomment_author_email', 'updated@example.com'), ('newcomment_author_url', 'https://example.org'),
      ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}')]),
    ('ajax-edit-comment-single', 'administrator', 'POST', AJAX,
     [('action', 'edit-comment'), ('comment_ID', '1'), ('checkbox', '0'),
      ('content', 'Edited in single mode.'), ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}')]),
    ('ajax-edit-comment-empty', 'administrator', 'POST', AJAX,
     [('action', 'edit-comment'), ('comment_ID', '1'), ('content', ''),
      ('_ajax_nonce-replyto-comment', '{nonce:replytocomment}')]),
    ('ajax-edit-comment-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'edit-comment'), ('comment_ID', '1'), ('content', 'Bad nonce edit.'),
      ('_ajax_nonce-replyto-comment', '0123456789')]),
    ('ajax-edit-comment-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'edit-comment'), ('comment_ID', '1'), ('content', 'Sub edit.'),
      ('_ajax_nonce-replyto-comment', '0123456789')]),
    # Post Quick Edit & editor admin-ajax actions (src/admin/post_ajax.rs).
    ('ajax-add-meta', 'administrator', 'POST', AJAX,
     [('action', 'add-meta'), ('post_id', '1'), ('metakeyinput', 'custom_key'),
      ('metavalue', 'Custom Value'), ('_ajax_nonce-add-meta', '{nonce:addmeta}')]),
    ('ajax-add-meta-none', 'administrator', 'POST', AJAX,
     [('action', 'add-meta'), ('post_id', '1'), ('metakeyselect', '#NONE#'),
      ('metakeyinput', ''), ('metavalue', 'Val'), ('_ajax_nonce-add-meta', '{nonce:addmeta}')]),
    ('ajax-add-meta-protected', 'administrator', 'POST', AJAX,
     [('action', 'add-meta'), ('post_id', '1'), ('metakeyinput', '_secret_key'),
      ('metavalue', 'Secret'), ('_ajax_nonce-add-meta', '{nonce:addmeta}')]),
    ('ajax-add-meta-update', 'administrator', 'POST', AJAX,
     [('action', 'add-meta'), ('post_id', '1'), ('meta[90001][key]', 'renamed_key'),
      ('meta[90001][value]', 'Updated Value'), ('_ajax_nonce-add-meta', '{nonce:addmeta}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_postmeta (meta_id, post_id, meta_key, meta_value) VALUES (90001, 1, 'orig_key', 'orig_val')")),
    ('ajax-add-meta-update-empty-key', 'administrator', 'POST', AJAX,
     [('action', 'add-meta'), ('post_id', '1'), ('meta[90001][key]', '   '),
      ('meta[90001][value]', 'Val'), ('_ajax_nonce-add-meta', '{nonce:addmeta}')]),
    ('ajax-add-meta-update-missing', 'administrator', 'POST', AJAX,
     [('action', 'add-meta'), ('post_id', '1'), ('meta[999999][key]', 'some_key'),
      ('meta[999999][value]', 'Val'), ('_ajax_nonce-add-meta', '{nonce:addmeta}')]),
    ('ajax-add-meta-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'add-meta'), ('post_id', '1'), ('metakeyinput', 'k'),
      ('metavalue', 'v'), ('_ajax_nonce-add-meta', '0123456789')]),
    ('ajax-delete-meta', 'administrator', 'POST', AJAX,
     [('action', 'delete-meta'), ('id', '90001'), ('_ajax_nonce', '{nonce:deletemeta90001}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_postmeta (meta_id, post_id, meta_key, meta_value) VALUES (90001, 1, 'del_key', 'del_val')")),
    ('ajax-delete-meta-protected', 'administrator', 'POST', AJAX,
     [('action', 'delete-meta'), ('id', '90002'), ('_ajax_nonce', '{nonce:deletemeta90002}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_postmeta (meta_id, post_id, meta_key, meta_value) VALUES (90002, 1, '_protected_key', 'val')")),
    ('ajax-delete-meta-missing', 'administrator', 'POST', AJAX,
     [('action', 'delete-meta'), ('id', '999999'), ('_ajax_nonce', '{nonce:deletemeta999999}')]),
    ('ajax-delete-meta-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'delete-meta'), ('id', '90001'), ('_ajax_nonce', '0123456789')]),
    ('ajax-wp-link-default', 'administrator', 'POST', AJAX,
     [('action', 'wp-link-ajax'), ('page', '1'), ('_ajax_linking_nonce', '{nonce:internallinking}')]),
    ('ajax-wp-link-search', 'administrator', 'POST', AJAX,
     [('action', 'wp-link-ajax'), ('search', 'Hello'), ('page', '1'),
      ('_ajax_linking_nonce', '{nonce:internallinking}')]),
    ('ajax-wp-link-term', 'administrator', 'POST', AJAX,
     [('action', 'wp-link-ajax'), ('term', 'Sample'), ('page', '1'),
      ('_ajax_linking_nonce', '{nonce:internallinking}')]),
    ('ajax-wp-link-empty', 'administrator', 'POST', AJAX,
     [('action', 'wp-link-ajax'), ('search', 'zzznomatch999'), ('page', '1'),
      ('_ajax_linking_nonce', '{nonce:internallinking}')]),
    ('ajax-wp-link-page2', 'administrator', 'POST', AJAX,
     [('action', 'wp-link-ajax'), ('page', '2'),
      ('_ajax_linking_nonce', '{nonce:internallinking}')]),
    ('ajax-wp-link-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'wp-link-ajax'), ('page', '1'), ('_ajax_linking_nonce', '0123456789')]),
    ('ajax-find-posts-all', 'administrator', 'POST', AJAX,
     [('action', 'find_posts'), ('ps', ''), ('_ajax_nonce', '{nonce:findposts}')]),
    ('ajax-find-posts-search', 'administrator', 'POST', AJAX,
     [('action', 'find_posts'), ('ps', 'Hello'), ('_ajax_nonce', '{nonce:findposts}')]),
    ('ajax-find-posts-empty', 'administrator', 'POST', AJAX,
     [('action', 'find_posts'), ('ps', 'zzznomatch999'), ('_ajax_nonce', '{nonce:findposts}')]),
    ('ajax-find-posts-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'find_posts'), ('ps', ''), ('_ajax_nonce', '0123456789')]),
    ('ajax-sample-permalink-plain', 'administrator', 'POST', AJAX,
     [('action', 'sample-permalink'), ('post_id', '1'), ('new_title', 'New Title'),
      ('new_slug', 'custom-slug'), ('samplepermalinknonce', '{nonce:samplepermalink}')]),
    ('ajax-sample-permalink-pretty', 'administrator', 'POST', AJAX,
     [('action', 'sample-permalink'), ('post_id', '1'), ('new_title', 'New Title'),
      ('new_slug', 'custom-slug'), ('samplepermalinknonce', '{nonce:samplepermalink}')],
     lambda native, users=None: native.wp('option', 'update', 'permalink_structure', '/%postname%/')),
    ('ajax-sample-permalink-long-slug', 'administrator', 'POST', AJAX,
     [('action', 'sample-permalink'), ('post_id', '1'), ('new_title', 'Long Title'),
      ('new_slug', 'this-is-a-very-long-post-slug-that-exceeds-thirty-four-characters'),
      ('samplepermalinknonce', '{nonce:samplepermalink}')],
     lambda native, users=None: native.wp('option', 'update', 'permalink_structure', '/%postname%/')),
    ('ajax-sample-permalink-zero', 'administrator', 'POST', AJAX,
     [('action', 'sample-permalink'), ('post_id', '0'),
      ('samplepermalinknonce', '{nonce:samplepermalink}')]),
    ('ajax-sample-permalink-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'sample-permalink'), ('post_id', '1'), ('samplepermalinknonce', '0123456789')]),
    ('ajax-inline-save-post', 'administrator', 'POST', AJAX,
     [('action', 'inline-save'), ('post_ID', '1'), ('post_type', 'post'), ('screen', 'edit-post'),
      ('post_view', 'list'), ('post_title', 'Quick Edited Post'), ('post_name', 'quick-edited-post'),
      ('_status', 'publish'), ('comment_status', 'open'), ('ping_status', 'closed'),
      ('sticky', 'sticky'), ('_inline_edit', '{nonce:inlineedit}')]),
    ('ajax-inline-save-page', 'administrator', 'POST', AJAX,
     [('action', 'inline-save'), ('post_ID', '2'), ('post_type', 'page'), ('screen', 'edit-page'),
      ('post_view', 'list'), ('post_title', 'Quick Edited Page'), ('post_name', 'quick-edited-page'),
      ('_status', 'publish'), ('menu_order', '3'), ('post_parent', '0'),
      ('_inline_edit', '{nonce:inlineedit}')]),
    ('ajax-inline-save-locked', 'administrator', 'POST', AJAX,
     [('action', 'inline-save'), ('post_ID', '1'), ('post_type', 'post'), ('screen', 'edit-post'),
      ('post_view', 'list'), ('post_title', 'Blocked Edit'), ('_inline_edit', '{nonce:inlineedit}')],
     lambda native, users=None: native.wp('post', 'meta', 'update', '1', '_edit_lock', '9999999999:2')),
    ('ajax-inline-save-zero', 'administrator', 'POST', AJAX,
     [('action', 'inline-save'), ('post_ID', '0'), ('post_type', 'post'),
      ('_inline_edit', '{nonce:inlineedit}')]),
    ('ajax-inline-save-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'inline-save'), ('post_ID', '1'), ('post_type', 'post'),
      ('_inline_edit', '0123456789')]),
    # Widgets, nav-menus, query-themes, and fetch-list admin-ajax actions.
    ('ajax-widgets-order', 'administrator', 'POST', AJAX,
     [('action', 'widgets-order'), ('savewidgets', '{nonce:savewidgets}'),
      ('sidebars[sidebar-1]', 'widget-1_search-2,widget-2_block-2'),
      ('sidebars[wp_inactive_widgets]', '')]),
    ('ajax-widgets-order-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'widgets-order'), ('savewidgets', '0123456789'),
      ('sidebars[sidebar-1]', 'widget-1_search-2')]),
    ('ajax-save-widget-search-add', 'administrator', 'POST', AJAX,
     [('action', 'save-widget'), ('savewidgets', '{nonce:savewidgets}'),
      ('id_base', 'search'), ('widget-id', 'search-__i__'),
      ('sidebar', 'sidebar-1'), ('multi_number', '3'), ('add_new', 'multi'),
      ('widget-search[__i__][title]', 'Find it')]),
    ('ajax-save-widget-search-update', 'administrator', 'POST', AJAX,
     [('action', 'save-widget'), ('savewidgets', '{nonce:savewidgets}'),
      ('id_base', 'search'), ('widget-id', 'search-3'),
      ('sidebar', 'sidebar-1'), ('widget-search[3][title]', 'Updated Search')]),
    ('ajax-save-widget-delete', 'administrator', 'POST', AJAX,
     [('action', 'save-widget'), ('savewidgets', '{nonce:savewidgets}'),
      ('id_base', 'search'), ('widget-id', 'search-3'),
      ('sidebar', 'sidebar-1'), ('delete_widget', '1')]),
    ('ajax-save-widget-delete-missing', 'administrator', 'POST', AJAX,
     [('action', 'save-widget'), ('savewidgets', '{nonce:savewidgets}'),
      ('id_base', 'search'), ('widget-id', 'search-99'),
      ('sidebar', 'sidebar-1'), ('delete_widget', '1')]),
    ('ajax-save-widget-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'save-widget'), ('savewidgets', '0123456789'),
      ('id_base', 'search')]),
    ('ajax-menu-locations-save', 'administrator', 'POST', AJAX,
     [('action', 'menu-locations-save'),
      ('menu-settings-column-nonce', '{nonce:addmenuitem}'),
      ('menu-locations[primary]', '12')]),
    ('ajax-menu-locations-save-empty', 'administrator', 'POST', AJAX,
     [('action', 'menu-locations-save'),
      ('menu-settings-column-nonce', '{nonce:addmenuitem}')]),
    ('ajax-menu-locations-save-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'menu-locations-save'),
      ('menu-settings-column-nonce', '0123456789'),
      ('menu-locations[primary]', '12')]),
    ('ajax-add-menu-item-custom', 'administrator', 'POST', AJAX,
     [('action', 'add-menu-item'), ('menu', '0'),
      ('menu-settings-column-nonce', '{nonce:addmenuitem}'),
      ('menu-item[-1][menu-item-type]', 'custom'),
      ('menu-item[-1][menu-item-url]', 'https://example.org/docs'),
      ('menu-item[-1][menu-item-title]', 'Docs')]),
    ('ajax-add-menu-item-post', 'administrator', 'POST', AJAX,
     [('action', 'add-menu-item'), ('menu', '0'),
      ('menu-settings-column-nonce', '{nonce:addmenuitem}'),
      ('menu-item[-1][menu-item-type]', 'post_type'),
      ('menu-item[-1][menu-item-object]', 'post'),
      ('menu-item[-1][menu-item-object-id]', '1'),
      ('menu-item[-1][menu-item-title]', 'Hello world!')]),
    ('ajax-add-menu-item-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'add-menu-item'), ('menu', '0'),
      ('menu-settings-column-nonce', '0123456789')]),
    ('ajax-menu-get-metabox-post', 'administrator', 'POST', AJAX,
     [('action', 'menu-get-metabox'), ('item-type', 'post_type'),
      ('item-object', 'post')]),
    ('ajax-menu-get-metabox-category', 'administrator', 'POST', AJAX,
     [('action', 'menu-get-metabox'), ('item-type', 'taxonomy'),
      ('item-object', 'category')]),
    ('ajax-menu-get-metabox-unknown', 'administrator', 'POST', AJAX,
     [('action', 'menu-get-metabox'), ('item-type', 'post_type'),
      ('item-object', 'nonexistent')]),
    ('ajax-menu-get-metabox-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'menu-get-metabox'), ('item-type', 'post_type'),
      ('item-object', 'post')]),
    ('ajax-menu-quick-search-post-json', 'administrator', 'POST', AJAX,
     [('action', 'menu-quick-search'), ('type', 'quick-search-posttype-post'),
      ('q', 'Hello'), ('response-format', 'json')]),
    ('ajax-menu-quick-search-post-markup', 'administrator', 'POST', AJAX,
     [('action', 'menu-quick-search'), ('type', 'quick-search-posttype-post'),
      ('q', 'Hello'), ('response-format', 'markup')]),
    ('ajax-menu-quick-search-tax-json', 'administrator', 'POST', AJAX,
     [('action', 'menu-quick-search'), ('type', 'quick-search-taxonomy-category'),
      ('q', 'Uncat'), ('response-format', 'json')]),
    ('ajax-menu-quick-search-get-post', 'administrator', 'POST', AJAX,
     [('action', 'menu-quick-search'), ('type', 'get-post-item'),
      ('object_type', 'post'), ('ID', '1'), ('response-format', 'json')]),
    ('ajax-menu-quick-search-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'menu-quick-search'), ('type', 'quick-search-posttype-post'),
      ('q', 'Hello')]),
    ('ajax-query-themes', 'administrator', 'POST', AJAX,
     [('action', 'query-themes'), ('request[browse]', 'popular')]),
    ('ajax-query-themes-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'query-themes'), ('request[browse]', 'popular')]),
    ('ajax-fetch-list-comments', 'administrator', 'GET',
     AJAX + '?action=fetch-list&list_args%5Bclass%5D=WP_Comments_List_Table'
            '&list_args%5Bscreen%5D%5Bid%5D=edit-comments'
            '&_ajax_fetch_list_nonce={nonce:fetchlistcomments}', None),
    ('ajax-fetch-list-post-comments', 'administrator', 'GET',
     AJAX + '?action=fetch-list&list_args%5Bclass%5D=WP_Post_Comments_List_Table'
            '&list_args%5Bscreen%5D%5Bid%5D=post&p=1'
            '&_ajax_fetch_list_nonce={nonce:fetchlistpostcomments}', None),
    ('ajax-fetch-list-unknown', 'administrator', 'GET',
     AJAX + '?action=fetch-list&list_args%5Bclass%5D=NonExistent_List_Table'
            '&list_args%5Bscreen%5D%5Bid%5D=edit-comments'
            '&_ajax_fetch_list_nonce={nonce:fetchlistunknown}', None),
    ('ajax-fetch-list-bad-nonce', 'administrator', 'GET',
     AJAX + '?action=fetch-list&list_args%5Bclass%5D=WP_Comments_List_Table'
            '&list_args%5Bscreen%5D%5Bid%5D=edit-comments'
            '&_ajax_fetch_list_nonce=0123456789', None),
    # Remaining core admin-ajax actions: logged-in, dismiss-wp-pointer,
    # save-user-color-scheme, save-wporg-username, get-tagcloud,
    # delete-inactive-widgets, save-attachment-order, trash-post,
    # untrash-post, delete-page.
    ('ajax-logged-in', 'administrator', 'GET', AJAX + '?action=logged-in', None),
    ('ajax-dismiss-wp-pointer', 'administrator', 'POST', AJAX,
     [('action', 'dismiss-wp-pointer'), ('pointer', 'wprs_test_pointer')]),
    ('ajax-dismiss-wp-pointer-dup', 'administrator', 'POST', AJAX,
     [('action', 'dismiss-wp-pointer'), ('pointer', 'wprs_dup_ptr')],
     lambda native, users=None: native.wp(
         'user', 'meta', 'update', '1', 'dismissed_wp_pointers', 'wprs_dup_ptr')),
    ('ajax-dismiss-wp-pointer-invalid', 'administrator', 'POST', AJAX,
     [('action', 'dismiss-wp-pointer'), ('pointer', 'Bad!Pointer')]),
    ('ajax-save-user-color-scheme', 'administrator', 'POST', AJAX,
     [('action', 'save-user-color-scheme'), ('color_scheme', 'midnight'),
      ('nonce', '{nonce:savecolorscheme}')]),
    ('ajax-save-user-color-scheme-invalid', 'administrator', 'POST', AJAX,
     [('action', 'save-user-color-scheme'), ('color_scheme', 'not-a-scheme'),
      ('nonce', '{nonce:savecolorscheme}')]),
    ('ajax-save-user-color-scheme-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'save-user-color-scheme'), ('color_scheme', 'midnight'),
      ('nonce', '0123456789')]),
    ('ajax-save-wporg-username', 'administrator', 'POST', AJAX,
     [('action', 'save-wporg-username'), ('username', 'wprsuser'),
      ('_wpnonce', '{nonce:savewporg1}')]),
    ('ajax-save-wporg-username-empty', 'administrator', 'POST', AJAX,
     [('action', 'save-wporg-username'), ('username', ''),
      ('_wpnonce', '{nonce:savewporg1}')]),
    ('ajax-save-wporg-username-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'save-wporg-username'), ('username', 'wprsuser'),
      ('_wpnonce', '{nonce:savewporg1}')]),
    ('ajax-save-wporg-username-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'save-wporg-username'), ('username', 'wprsuser'),
      ('_wpnonce', '0123456789')]),
    ('ajax-get-tagcloud-category', 'administrator', 'POST', AJAX,
     [('action', 'get-tagcloud'), ('tax', 'category')]),
    ('ajax-get-tagcloud-empty', 'administrator', 'POST', AJAX,
     [('action', 'get-tagcloud'), ('tax', 'post_tag')]),
    ('ajax-get-tagcloud-unknown', 'administrator', 'POST', AJAX,
     [('action', 'get-tagcloud'), ('tax', 'nonexistent_tax')]),
    ('ajax-get-tagcloud-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'get-tagcloud'), ('tax', 'category')]),
    ('ajax-delete-inactive-widgets', 'administrator', 'POST', AJAX,
     [('action', 'delete-inactive-widgets'),
      ('removeinactivewidgets', '{nonce:removeinactivewidgets}')],
     lambda native, users=None: native.wp(
         'eval',
         "$s = wp_get_sidebars_widgets(); $s['wp_inactive_widgets'] = array('search-99'); "
         "wp_set_sidebars_widgets($s); "
         "update_option('widget_search', array(99 => array('title' => 'Old'), '_multiwidget' => 1));")),
    ('ajax-delete-inactive-widgets-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'delete-inactive-widgets'),
      ('removeinactivewidgets', '0123456789')]),
    ('ajax-delete-inactive-widgets-subscriber', 'subscriber', 'POST', AJAX,
     [('action', 'delete-inactive-widgets'),
      ('removeinactivewidgets', '{nonce:removeinactivewidgets}')]),
    ('ajax-save-attachment-order', 'administrator', 'POST', AJAX,
     [('action', 'save-attachment-order'), ('post_id', '1'),
      ('nonce', '{nonce:updatepost1}'), ('attachments[90105]', '2')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90105, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Att', '', 'inherit', 'open', "
         "'closed', '', 'att-90105', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 1, "
         "'http://example.org/att-90105', 0, 'attachment', 'image/png', 0)")),
    ('ajax-save-attachment-order-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'save-attachment-order'), ('post_id', '1'),
      ('nonce', '0123456789'), ('attachments[90105]', '2')]),
    ('ajax-save-attachment-order-missing', 'administrator', 'POST', AJAX,
     [('action', 'save-attachment-order'), ('nonce', '{nonce:updatepost1}')]),
    ('ajax-trash-post', 'administrator', 'POST', AJAX,
     [('action', 'trash-post'), ('id', '90101'), ('_ajax_nonce', '{nonce:trashpost90101}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90101, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', 'Body', 'Trash Me', '', 'publish', "
         "'open', 'open', '', 'trash-me-90101', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', "
         "'', 0, 'http://example.org/?p=90101', 0, 'post', '', 0)")),
    ('ajax-trash-post-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'trash-post'), ('id', '90101'), ('_ajax_nonce', '0123456789')]),
    ('ajax-untrash-post', 'administrator', 'POST', AJAX,
     [('action', 'untrash-post'), ('id', '90102'), ('_ajax_nonce', '{nonce:untrashpost90102}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90102, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', 'Body', 'Untrash Me', '', 'trash', "
         "'open', 'open', '', 'untrash-me-90102__trashed', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/?p=90102', 0, 'post', '', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90102, '_wp_trash_meta_status', 'publish'), "
         "(90102, '_wp_trash_meta_time', '1700000000'), "
         "(90102, '_wp_desired_post_slug', 'untrash-me-90102')")),
    ('ajax-untrash-post-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'untrash-post'), ('id', '90102'), ('_ajax_nonce', '0123456789')]),
    ('ajax-delete-page-trash', 'administrator', 'POST', AJAX,
     [('action', 'delete-page'), ('id', '90103'), ('_ajax_nonce', '{nonce:deletepage90103}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90103, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', 'Body', 'Trash Page', '', 'publish', "
         "'closed', 'closed', '', 'trash-page-90103', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/?page_id=90103', 0, 'page', '', 0)")),
    ('ajax-delete-page-force', 'administrator', 'POST', AJAX,
     [('action', 'delete-page'), ('id', '90104'), ('_ajax_nonce', '{nonce:deletepage90104}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90104, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', 'Body', 'Force Del Page', '', 'trash', "
         "'closed', 'closed', '', 'force-del-90104__trashed', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/?page_id=90104', 0, 'page', '', 0)")),
    ('ajax-delete-page-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'delete-page'), ('id', '90103'), ('_ajax_nonce', '0123456789')]),
    # --- Thumbnail, editor, attachment-compat, delete-link, send-password-reset ---
    ('ajax-get-post-thumbnail-html-none', 'administrator', 'POST', AJAX,
     [('action', 'get-post-thumbnail-html'), ('post_id', '1'), ('thumbnail_id', '-1'),
      ('_ajax_nonce', '{nonce:updatepost1}')]),
    ('ajax-get-post-thumbnail-html-img', 'administrator', 'POST', AJAX,
     [('action', 'get-post-thumbnail-html'), ('post_id', '1'), ('thumbnail_id', '90201'),
      ('_ajax_nonce', '{nonce:updatepost1}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90201, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Thumb', '', 'inherit', "
         "'open', 'closed', '', 'thumb-90201', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/thumb.png', 0, "
         "'attachment', 'image/png', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90201, '_wp_attached_file', '2026/01/thumb.png'), "
         "(90201, '_wp_attachment_metadata', 'a:3:{s:5:\"width\";i:200;s:6:\"height\";i:100;s:4:\"file\";s:17:\"2026/01/thumb.png\";}')")),
    ('ajax-get-post-thumbnail-html-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'get-post-thumbnail-html'), ('post_id', '1'), ('thumbnail_id', '-1'),
      ('_ajax_nonce', '0123456789')]),
    ('ajax-set-post-thumbnail-json', 'administrator', 'POST', AJAX,
     [('action', 'set-post-thumbnail'), ('post_id', '1'), ('thumbnail_id', '90201'), ('json', '1'),
      ('_ajax_nonce', '{nonce:updatepost1}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90201, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Thumb', '', 'inherit', "
         "'open', 'closed', '', 'thumb-90201', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/thumb.png', 0, "
         "'attachment', 'image/png', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90201, '_wp_attached_file', '2026/01/thumb.png'), "
         "(90201, '_wp_attachment_metadata', 'a:3:{s:5:\"width\";i:200;s:6:\"height\";i:100;s:4:\"file\";s:17:\"2026/01/thumb.png\";}')")),
    ('ajax-set-post-thumbnail-remove', 'administrator', 'POST', AJAX,
     [('action', 'set-post-thumbnail'), ('post_id', '1'), ('thumbnail_id', '-1'), ('json', '1'),
      ('_ajax_nonce', '{nonce:updatepost1}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES (1, '_thumbnail_id', '90201')")),
    ('ajax-set-post-thumbnail-legacy', 'administrator', 'POST', AJAX,
     [('action', 'set-post-thumbnail'), ('post_id', '1'), ('thumbnail_id', '90201'),
      ('_ajax_nonce', '{nonce:setthumb1}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90201, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Thumb', '', 'inherit', "
         "'open', 'closed', '', 'thumb-90201', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/thumb.png', 0, "
         "'attachment', 'image/png', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90201, '_wp_attached_file', '2026/01/thumb.png'), "
         "(90201, '_wp_attachment_metadata', 'a:3:{s:5:\"width\";i:200;s:6:\"height\";i:100;s:4:\"file\";s:17:\"2026/01/thumb.png\";}')")),
    ('ajax-set-post-thumbnail-missing', 'administrator', 'POST', AJAX,
     [('action', 'set-post-thumbnail'), ('post_id', '1'), ('thumbnail_id', '999999'), ('json', '1'),
      ('_ajax_nonce', '{nonce:updatepost1}')]),
    ('ajax-set-attachment-thumbnail-ok', 'administrator', 'POST', AJAX,
     [('action', 'set-attachment-thumbnail'), ('urls[]', '2026/01/vid.mp4'),
      ('thumbnail_id', '90201'), ('_ajax_nonce', '{nonce:setattthumb}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90201, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Thumb', '', 'inherit', "
         "'open', 'closed', '', 'thumb-90201', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/thumb.png', 0, "
         "'attachment', 'image/png', 0), "
         "(90202, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Video', '', 'inherit', "
         "'open', 'closed', '', 'vid-90202', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/vid.mp4', 0, "
         "'attachment', 'video/mp4', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90201, '_wp_attached_file', '2026/01/thumb.png'), "
         "(90201, '_wp_attachment_metadata', 'a:3:{s:5:\"width\";i:200;s:6:\"height\";i:100;s:4:\"file\";s:17:\"2026/01/thumb.png\";}'), "
         "(90202, '_wp_attached_file', '2026/01/vid.mp4')")),
    ('ajax-set-attachment-thumbnail-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'set-attachment-thumbnail'), ('urls[]', '2026/01/vid.mp4'),
      ('thumbnail_id', '90201'), ('_ajax_nonce', '0123456789')]),
    ('ajax-save-attachment-compat-ok', 'administrator', 'POST', AJAX,
     [('action', 'save-attachment-compat'), ('id', '90201'),
      ('attachments[90201][foo]', 'bar'), ('nonce', '{nonce:updatepost90201}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90201, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Thumb', '', 'inherit', "
         "'open', 'closed', '', 'thumb-90201', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/thumb.png', 0, "
         "'attachment', 'image/png', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90201, '_wp_attached_file', '2026/01/thumb.png'), "
         "(90201, '_wp_attachment_metadata', 'a:3:{s:5:\"width\";i:200;s:6:\"height\";i:100;s:4:\"file\";s:17:\"2026/01/thumb.png\";}')")),
    ('ajax-save-attachment-compat-missing', 'administrator', 'POST', AJAX,
     [('action', 'save-attachment-compat'), ('id', '0')]),
    ('ajax-send-attachment-to-editor-img', 'administrator', 'POST', AJAX,
     [('action', 'send-attachment-to-editor'), ('nonce', '{nonce:mediasend}'), ('post_id', '1'),
      ('attachment[id]', '90201'), ('attachment[url]', 'http://example.org/img.png'),
      ('attachment[align]', 'center'), ('attachment[image-size]', 'full'),
      ('attachment[image_alt]', 'Alt text'), ('attachment[post_excerpt]', 'My caption')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90201, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Thumb', '', 'inherit', "
         "'open', 'closed', '', 'thumb-90201', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/thumb.png', 0, "
         "'attachment', 'image/png', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90201, '_wp_attached_file', '2026/01/thumb.png'), "
         "(90201, '_wp_attachment_metadata', 'a:3:{s:5:\"width\";i:200;s:6:\"height\";i:100;s:4:\"file\";s:17:\"2026/01/thumb.png\";}')")),
    ('ajax-send-attachment-to-editor-file', 'administrator', 'POST', AJAX,
     [('action', 'send-attachment-to-editor'), ('nonce', '{nonce:mediasend}'), ('post_id', '1'),
      ('attachment[id]', '90203'), ('attachment[url]', 'http://example.org/doc.pdf'),
      ('attachment[post_title]', 'My PDF')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90203, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'My PDF', '', 'inherit', "
         "'open', 'closed', '', 'doc-90203', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/doc.pdf', 0, "
         "'attachment', 'application/pdf', 0)")),
    ('ajax-send-attachment-to-editor-audio', 'administrator', 'POST', AJAX,
     [('action', 'send-attachment-to-editor'), ('nonce', '{nonce:mediasend}'), ('post_id', '0'),
      ('attachment[id]', '90204'), ('html', '[audio src="http://example.org/a.mp3"][/audio]')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, "
         "post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, "
         "pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, "
         "post_type, post_mime_type, comment_count) VALUES "
         "(90204, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Song', '', 'inherit', "
         "'open', 'closed', '', 'song-90204', '', '', '2026-01-01 00:00:00', "
         "'2026-01-01 00:00:00', '', 0, 'http://example.org/wp-content/uploads/2026/01/a.mp3', 0, "
         "'attachment', 'audio/mpeg', 0); "
         "INSERT INTO wp_postmeta (post_id, meta_key, meta_value) VALUES "
         "(90204, '_wp_attached_file', '2026/01/a.mp3')")),
    ('ajax-send-link-to-editor-ok', 'administrator', 'POST', AJAX,
     [('action', 'send-link-to-editor'), ('nonce', '{nonce:mediasend}'), ('post_id', '1'),
      ('src', 'https://example.com/files/report.pdf'), ('link_text', 'Annual Report')]),
    ('ajax-send-link-to-editor-basename', 'administrator', 'POST', AJAX,
     [('action', 'send-link-to-editor'), ('nonce', '{nonce:mediasend}'),
      ('src', 'example.com/files/song.mp3'), ('link_text', '')]),
    ('ajax-send-link-to-editor-empty', 'administrator', 'POST', AJAX,
     [('action', 'send-link-to-editor'), ('nonce', '{nonce:mediasend}'), ('src', '')]),
    ('ajax-oembed-cache-get', 'administrator', 'GET',
     AJAX + '?action=oembed-cache&post=1', None),
    ('ajax-oembed-cache-post', 'administrator', 'POST',
     AJAX + '?post=1', [('action', 'oembed-cache')]),
    ('ajax-delete-link-ok', 'administrator', 'POST', AJAX,
     [('action', 'delete-link'), ('id', '90210'), ('_ajax_nonce', '{nonce:deletebookmark90210}')],
     lambda native, users=None: native.wp(
         'db', 'query',
         "INSERT INTO wp_links (link_id, link_url, link_name, link_image, link_target, link_description, "
         "link_visible, link_owner, link_rating, link_updated, link_rel, link_notes, link_rss) VALUES "
         "(90210, 'https://example.com', 'Example Link', '', '', '', 'Y', 1, 0, '0000-00-00 00:00:00', '', '', '')")),
    ('ajax-delete-link-missing', 'administrator', 'POST', AJAX,
     [('action', 'delete-link'), ('id', '999999'), ('_ajax_nonce', '{nonce:deletebookmark999999}')]),
    ('ajax-delete-link-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'delete-link'), ('id', '90210'), ('_ajax_nonce', '0123456789')]),
    ('ajax-send-password-reset-ok', 'administrator', 'POST', AJAX,
     [('action', 'send-password-reset'), ('user_id', '2'), ('nonce', '{nonce:resetpw2}')]),
    ('ajax-send-password-reset-missing', 'administrator', 'POST', AJAX,
     [('action', 'send-password-reset'), ('user_id', '999999'), ('nonce', '{nonce:resetpw999999}')]),
    ('ajax-toggle-auto-updates-theme-enable', 'administrator', 'POST', AJAX,
     [('action', 'toggle-auto-updates'), ('_ajax_nonce', '{nonce:updates}'),
      ('type', 'theme'), ('asset', 'twentytwentyfive'), ('state', 'enable')]),
    ('ajax-toggle-auto-updates-theme-disable', 'administrator', 'POST', AJAX,
     [('action', 'toggle-auto-updates'), ('_ajax_nonce', '{nonce:updates}'),
      ('type', 'theme'), ('asset', 'twentytwentyfive'), ('state', 'disable')],
     lambda native, users=None: native.wp('option', 'update', 'auto_update_themes', '["twentytwentyfive"]', '--format=json')),
    ('ajax-toggle-auto-updates-missing-item', 'administrator', 'POST', AJAX,
     [('action', 'toggle-auto-updates'), ('_ajax_nonce', '{nonce:updates}'),
      ('type', 'theme'), ('asset', 'no-such-theme'), ('state', 'enable')]),
    ('ajax-toggle-auto-updates-bad-state', 'administrator', 'POST', AJAX,
     [('action', 'toggle-auto-updates'), ('_ajax_nonce', '{nonce:updates}'),
      ('type', 'theme'), ('asset', 'twentytwentyfive'), ('state', 'bogus')]),
    ('ajax-toggle-auto-updates-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'toggle-auto-updates'), ('_ajax_nonce', '0123456789'),
      ('type', 'theme'), ('asset', 'twentytwentyfive'), ('state', 'enable')]),
    ('ajax-oembed-cache-get', 'administrator', 'GET', AJAX + '?action=oembed-cache&post=1', None),
    ('ajax-oembed-cache-post', 'administrator', 'POST', AJAX + '?post=1',
     [('action', 'oembed-cache')]),
    ('ajax-oembed-cache-missing', 'administrator', 'GET', AJAX + '?action=oembed-cache&post=999999', None),
    ('ajax-parse-media-shortcode-empty', 'administrator', 'POST', AJAX,
     [('action', 'parse-media-shortcode')]),
    ('ajax-parse-media-shortcode-other', 'administrator', 'POST', AJAX,
     [('action', 'parse-media-shortcode'), ('shortcode', '[caption]hi[/caption]')]),
    ('ajax-parse-media-shortcode-no-items', 'administrator', 'POST', AJAX,
     [('action', 'parse-media-shortcode'), ('shortcode', '[gallery ids="999999"]')]),
    ('ajax-parse-media-shortcode-audio', 'administrator', 'POST', AJAX,
     [('action', 'parse-media-shortcode'), ('post_ID', '1'),
      ('shortcode', '[audio src="https://example.org/test.mp3"]'), ('type', 'audio')]),
    ('ajax-parse-media-shortcode-embed-denied', 'subscriber', 'POST', AJAX,
     [('action', 'parse-media-shortcode'), ('post_ID', '1'),
      ('shortcode', '[embed]https://example.invalid/foo[/embed]')]),
    ('ajax-parse-embed-empty', 'administrator', 'POST', AJAX,
     [('action', 'parse-embed')]),
    ('ajax-parse-embed-denied', 'subscriber', 'POST', AJAX,
     [('action', 'parse-embed'), ('post_ID', '1'),
      ('shortcode', '[embed]https://example.invalid/foo[/embed]')]),
    ('ajax-parse-embed-not-embeddable', 'administrator', 'POST', AJAX,
     [('action', 'parse-embed'), ('post_ID', '1'),
      ('shortcode', '[embed]https://example.invalid/foo[/embed]')]),
    ('ajax-parse-embed-denied-no-post', 'subscriber', 'POST', AJAX,
     [('action', 'parse-embed'),
      ('shortcode', '[embed]http://example.org/song.mp3[/embed]')]),
    ('ajax-parse-embed-missing-post', 'administrator', 'POST', AJAX,
     [('action', 'parse-embed'), ('post_ID', '999999'),
      ('shortcode', '[embed]http://example.org/song.mp3[/embed]')]),
    ('ajax-parse-embed-audio', 'administrator', 'POST', AJAX,
     [('action', 'parse-embed'), ('post_ID', '1'), ('maxwidth', '420'),
      ('shortcode', '[embed]http://example.org/song.mp3[/embed]')]),
    ('ajax-parse-embed-video', 'administrator', 'POST', AJAX,
     [('action', 'parse-embed'), ('post_ID', '0'),
      ('shortcode', '[embed width="320" height="240"]http://example.org/clip.mp4[/embed]')]),
    ('ajax-parse-embed-cached-oembed', 'administrator', 'POST', AJAX,
     [('action', 'parse-embed'), ('post_ID', '1'),
      ('shortcode', '[embed]https://example.org/cached-post[/embed]')],
     lambda native, users=None: (
         native.wp('post', 'meta', 'update', '1',
                   '_oembed_' + __import__('hashlib').md5(
                       b'https://example.org/cached-post'
                       b'a:2:{s:5:"width";i:500;s:6:"height";i:750;}'
                   ).hexdigest(),
                   '<blockquote class="wp-embedded-content">'
                   '<a href="https://example.org/cached-post">Cached</a></blockquote>'),
         native.wp('post', 'meta', 'update', '1',
                   '_oembed_time_' + __import__('hashlib').md5(
                       b'https://example.org/cached-post'
                       b'a:2:{s:5:"width";i:500;s:6:"height";i:750;}'
                   ).hexdigest(),
                   '4102444800'),
     )),
    ('ajax-wp-fullscreen-save-post', 'administrator', 'POST', AJAX,
     [('action', 'wp-fullscreen-save-post'), ('post_ID', '1'),
      ('_wpnonce', '{nonce:updatepost1}'),
      ('post_title', 'Fullscreen Updated Title'),
      ('content', 'Fullscreen updated body.')]),
    ('ajax-wp-fullscreen-save-post-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'wp-fullscreen-save-post'), ('post_ID', '1'),
      ('_wpnonce', '0123456789'), ('post_title', 'Should Not Save')]),
    ('ajax-wp-fullscreen-save-post-denied', 'subscriber', 'POST', AJAX,
     [('action', 'wp-fullscreen-save-post'), ('post_ID', '1'),
      ('_wpnonce', '{nonce:updatepost1}'),
      ('post_title', 'Denied Update')]),
    ('ajax-imgedit-preview-no-file', 'administrator', 'GET',
     f'{AJAX}?action=imgedit-preview&postid=1&_ajax_nonce={{nonce:imageeditor1}}', None),
    ('ajax-imgedit-preview-bad-nonce', 'administrator', 'GET',
     f'{AJAX}?action=imgedit-preview&postid=1&_ajax_nonce=0123456789', None),
    ('ajax-imgedit-preview-denied', 'subscriber', 'GET',
     f'{AJAX}?action=imgedit-preview&postid=1&_ajax_nonce={{nonce:imageeditor1}}', None),
    ('ajax-imgedit-preview-missing', 'administrator', 'GET',
     f'{AJAX}?action=imgedit-preview&postid=999999&_ajax_nonce={{nonce:imageeditor1}}', None),
    ('comment-edit-approved', 'administrator', 'GET', COMMENT_EDIT, None,
     {'setup': comment_edit_fixture, 'headers': {'Referer': '/wp-admin/edit-comments.php?comment_status=approved'}}),
    ('comment-edit-threading-off', 'administrator', 'GET', COMMENT_EDIT, None,
     {'setup': lambda native, users=None: native.wp('option', 'update', 'thread_comments', '0'),
      'headers': {'Sec-CH-UA-Mobile': '?1'}}),
    ('comment-edit-missing', 'administrator', 'GET', COMMENT + '?action=editcomment&c=999999', None),
    ('comment-edit-denied', 'subscriber', 'GET', COMMENT_EDIT, None),
    ('comment-edit-trashed', 'administrator', 'GET', COMMENT_EDIT, None,
     lambda native, users=None: native.wp('comment', 'delete', '1')),
    ('comment-edit-save', 'administrator', 'POST', COMMENT,
     comment_edit_form(('newcomment_author', "O'Neil & Co"), ('newcomment_author_email', 'updated@example.org'),
                       ('newcomment_author_url', 'https://example.org/?a=1&b=2'),
                       ('content', "It's <strong>updated</strong>. <script>bad()</script>"),
                       ('comment_status', '0'), ('referredby', '/wp-admin/edit-comments.php?comment_status=all')),
     {'setup': comment_edit_fixture, 'after': [('administrator', COMMENT_EDIT)]}),
    ('comment-edit-save-parent-date', 'administrator', 'POST', COMMENT,
     comment_edit_form(('comment_parent', '90240'), ('hidden_jj', '15'),
                       ('aa', '2026'), ('mm', '11'), ('jj', '16'), ('hh', '12'), ('mn', '21'), ('ss', '30')),
     {'setup': comment_edit_fixture, 'after': [('administrator', COMMENT_EDIT)]}),
    ('comment-edit-save-parent-cycle', 'administrator', 'POST', COMMENT,
     comment_edit_form(('comment_parent', '90241')), comment_edit_fixture),
    ('comment-edit-save-bad-nonce', 'administrator', 'POST', COMMENT,
     comment_edit_form(('content', 'Do not save'), nonce='0123456789')),
    ('link-actions-disabled', 'administrator', 'GET', LINK, None),
    ('link-actions-author', 'author', 'GET', LINK, None, link_fixture),
    ('link-actions-empty', 'administrator', 'GET', LINK, None, link_fixture),
    ('link-edit-missing', 'administrator', 'GET', LINK + '?action=edit&link_id=999999', None, link_fixture),
    ('link-add-form', 'administrator', 'GET', '/wp-admin/link-add.php', None, link_fixture),
    ('link-add-form-prefilled', 'administrator', 'GET',
     '/wp-admin/link-add.php?added=true&linkurl=example.com%2Fpath%3Fx%3D1%26y%3D2&name=Owner%27s%20Link',
     None, link_fixture),
    ('link-add-form-enabled-author', 'author', 'GET', '/wp-admin/link-add.php', None, link_fixture),
    ('link-edit-form', 'administrator', 'GET', LINK + '?action=edit&link_id=90210&cat_id=1',
     None, link_fixture),
    ('link-edit-form-private', 'administrator', 'GET', LINK + '?action=edit&link_id=90211',
     None, link_list_fixture),
    ('link-edit-form-layout', 'administrator', 'GET', LINK + '?action=edit&link_id=90210',
     None, {'setup': link_form_layout_fixture, 'headers': {'Sec-CH-UA-Mobile': '?1'}}),
    ('link-manager-enabled', 'administrator', 'GET', '/wp-admin/link-manager.php', None, link_list_fixture),
    ('link-manager-enabled-author', 'author', 'GET', '/wp-admin/link-manager.php', None, link_fixture),
    ('link-manager-search', 'administrator', 'GET',
     '/wp-admin/link-manager.php?s=Link&orderby=rating&order=desc', None, link_list_fixture),
    ('link-manager-category', 'administrator', 'GET',
     '/wp-admin/link-manager.php?cat_id=999999', None, link_fixture),
    ('link-manager-filter-redirect', 'administrator', 'GET',
     '/wp-admin/link-manager.php?cat_id=1&filter_action=Filter&action=delete&linkcheck%5B%5D=90210'
     '&_wp_http_referer=%2Fwp-admin%2Flink-manager.php&_wpnonce={nonce:bulkbookmarks}',
     None, link_fixture),
    ('link-manager-bulk-delete', 'administrator', 'GET',
     '/wp-admin/link-manager.php?action=delete&linkcheck%5B%5D=90210&linkcheck%5B%5D=999999'
     '&_wpnonce={nonce:bulkbookmarks}', None,
     {'setup': link_fixture, 'after': [('administrator', '/wp-admin/link-manager.php?deleted=2')]}),
    ('link-manager-bulk-bad-nonce', 'administrator', 'POST', '/wp-admin/link-manager.php',
     [('action', 'delete'), ('linkcheck[]', '90210'), ('_wpnonce', '0123456789')], link_fixture),
    ('link-add', 'administrator', 'POST', LINK,
     [('action', 'add'), ('_wpnonce', '{nonce:addbookmark}'),
      ('_wp_http_referer', '/wp-admin/link-add.php?from=test'),
      ('link_url', 'example.com/path?x=1&y=2'), ('link_name', "Owner's <Site>"),
      ('link_description', 'A <b>bold</b> description'), ('link_notes', "A 'note'"),
      ('link_image', 'https://example.com/icon.png'), ('link_rss', 'https://example.com/feed'),
      ('link_target', '_blank'), ('link_visible', 'N'), ('link_rating', '7'),
      ('link_rel', 'friend met')],
     {'setup': link_fixture, 'after': [('administrator', '/wp-admin/edit-tags.php?taxonomy=link_category')]}),
    ('link-add-empty-url', 'administrator', 'POST', LINK,
     [('action', 'add'), ('_wpnonce', '{nonce:addbookmark}'),
      ('_wp_http_referer', '/wp-admin/link-add.php'), ('link_url', ''), ('link_name', 'No URL'),
      ('link_image', ''), ('link_rss', '')], link_fixture),
    ('link-add-long-description', 'administrator', 'POST', LINK,
     [('action', 'add'), ('_wpnonce', '{nonce:addbookmark}'),
      ('_wp_http_referer', '/wp-admin/link-add.php'), ('link_url', 'example.com'),
      ('link_name', 'Title'), ('link_description', 'é' * 256),
      ('link_image', ''), ('link_rss', '')], link_fixture),
    ('link-save', 'administrator', 'POST', LINK,
     [('action', 'save'), ('_wpnonce', '{nonce:updatebookmark90210}'), ('link_id', '90210'),
      ('link_url', 'example.com/new'), ('link_name', ''), ('link_image', ''), ('link_rss', ''),
      ('link_category[]', '-1'), ('link_category[]', '999999')], link_fixture),
    ('link-save-keeps-category', 'administrator', 'POST', LINK,
     [('action', 'save'), ('_wpnonce', '{nonce:updatebookmark90210}'), ('link_id', '90210'),
      ('link_url', 'example.com/new'), ('link_name', 'Changed'), ('link_image', ''), ('link_rss', '')],
     link_fixture),
    ('link-delete', 'administrator', 'GET',
     LINK + '?action=delete&link_id=90210&_wpnonce={nonce:deletebookmark90210}', None, link_fixture),
    ('link-delete-bad-nonce', 'administrator', 'GET',
     LINK + '?action=delete&link_id=90210&_wpnonce=0123456789', None, link_fixture),
    ('link-delete-bulk', 'administrator', 'POST', LINK,
     [('deletebookmarks', 'Delete'), ('_wpnonce', '{nonce:bulkbookmarks}'),
      ('linkcheck[]', '90210'), ('linkcheck[]', '999999')], link_fixture),
    ('link-move', 'administrator', 'POST', LINK,
     [('move', 'Move'), ('_wpnonce', '{nonce:bulkbookmarks}'), ('linkcheck[]', '90210'), ('cat_id', '1')],
     link_fixture),
    ('authorize-application-basic-auth', 'administrator', 'GET',
     '/wp-admin/authorize-application.php?reject_url=https%3A%2F%2Fexample.com%2Freject', None,
     {'headers': {'Authorization': 'Basic dXNlcjpwd2Q='}}),
    ('authorize-application-reject', 'administrator', 'POST', '/wp-admin/authorize-application.php',
     [('action', 'authorize_application_password'), ('_wpnonce', '{nonce:authapp}'),
      ('reject', 'No, I do not approve of this connection'),
      ('reject_url', 'https://example.com/rejected'), ('success_url', ''),
      ('app_name', 'Demo'), ('app_id', '')]),
    ('authorize-application-reject-default', 'administrator', 'POST', '/wp-admin/authorize-application.php',
     [('action', 'authorize_application_password'), ('_wpnonce', '{nonce:authapp}'),
      ('reject', 'No'), ('reject_url', ''), ('success_url', ''),
      ('app_name', ''), ('app_id', '')]),
    ('authorize-application-bad-nonce', 'administrator', 'POST', '/wp-admin/authorize-application.php',
     [('action', 'authorize_application_password'), ('_wpnonce', '0123456789'),
      ('reject', 'No'), ('reject_url', ''), ('success_url', ''),
      ('app_name', ''), ('app_id', '')]),
    # wp-admin/admin-post.php: logged-out (admin_post_nopriv*), POST, array/sanitised actions,
    # and send_origin_headers() (allowed/disallowed Origin and OPTIONS preflight).
    ('admin-post-nopriv-empty', 'administrator', 'GET', '/wp-admin/admin-post.php', None,
     {'headers': {'Cookie': ''}}),
    ('admin-post-nopriv-unknown', 'administrator', 'GET', '/wp-admin/admin-post.php?action=frob', None,
     {'headers': {'Cookie': ''}}),
    ('admin-post-nopriv-post', 'administrator', 'POST', '/wp-admin/admin-post.php',
     [('action', 'frob')], {'headers': {'Cookie': ''}}),
    ('admin-post-post-overrides-get', 'administrator', 'POST', '/wp-admin/admin-post.php?action=frob',
     [('action', '')]),
    ('admin-post-array-action', 'administrator', 'GET', '/wp-admin/admin-post.php?action[]=frob', None),
    ('admin-post-sanitised-empty', 'administrator', 'GET',
     '/wp-admin/admin-post.php?action=%3Cb%3E%20%3C%2Fb%3E', None),
    ('admin-post-sanitised-unknown', 'administrator', 'GET',
     '/wp-admin/admin-post.php?action=%3Cb%3Efrob%3C%2Fb%3E', None),
    ('admin-post-origin-allowed', 'administrator', 'GET', '/wp-admin/admin-post.php', None,
     {'headers': {'Cookie': '', 'Origin': 'http://127.0.0.1'}}),
    ('admin-post-origin-allowed-unknown', 'administrator', 'GET', '/wp-admin/admin-post.php?action=frob', None,
     {'headers': {'Cookie': '', 'Origin': 'https://127.0.0.1'}}),
    ('admin-post-origin-disallowed', 'administrator', 'GET', '/wp-admin/admin-post.php', None,
     {'headers': {'Cookie': '', 'Origin': 'https://evil.example'}}),
    ('admin-post-options-allowed', 'administrator', 'OPTIONS', '/wp-admin/admin-post.php', None,
     {'headers': {'Cookie': '', 'Origin': 'http://127.0.0.1'}}),
    ('admin-post-options-disallowed', 'administrator', 'OPTIONS', '/wp-admin/admin-post.php', None,
     {'headers': {'Cookie': '', 'Origin': 'https://evil.example'}}),
    ('admin-post-options-no-origin', 'administrator', 'OPTIONS', '/wp-admin/admin-post.php', None,
     {'headers': {'Cookie': ''}}),
    # wp-admin/comment.php POST moderation forms (all 7 actions, deletecomment
    # submit button override, noredir/referer/original-referer, bad nonce, missing).
    ('comment-post-trash', 'administrator', 'POST', COMMENT,
     [('action', 'trashcomment'), ('c', '1'), ('_wpnonce', '{nonce:deletecomment1}'), ('noredir', '1')]),
    ('comment-post-untrash', 'administrator', 'POST', COMMENT,
     [('action', 'untrashcomment'), ('c', '1'), ('_wpnonce', '{nonce:deletecomment1}'),
      ('_wp_http_referer', '/wp-admin/edit-comments.php?comment_status=trash&trashed=1&ids=1')],
     lambda native, users=None: native.wp('comment', 'delete', '1')),
    ('comment-post-spam', 'administrator', 'POST', COMMENT,
     [('action', 'spamcomment'), ('c', '1'), ('_wpnonce', '{nonce:deletecomment1}'),
      ('_wp_http_referer', '/wp-admin/comment.php?action=spam&c=1'),
      ('_wp_original_http_referer', '/wp-admin/edit-comments.php?comment_status=approved')]),
    ('comment-post-unspam', 'administrator', 'POST', COMMENT,
     [('action', 'unspamcomment'), ('c', '1'), ('_wpnonce', '{nonce:deletecomment1}')],
     lambda native, users=None: native.wp('comment', 'spam', '1')),
    ('comment-post-unapprove', 'administrator', 'POST', COMMENT,
     [('action', 'unapprovecomment'), ('c', '1'), ('_wpnonce', '{nonce:approvecomment1}'), ('noredir', '1')]),
    ('comment-post-approve', 'administrator', 'POST', COMMENT,
     [('action', 'approvecomment'), ('c', '1'), ('_wpnonce', '{nonce:approvecomment1}'), ('noredir', '1')],
     lambda native, users=None: native.wp('comment', 'unapprove', '1')),
    ('comment-post-delete-button', 'administrator', 'POST', COMMENT,
     [('action', 'editcomment'), ('deletecomment', 'Delete Comment'), ('c', '1'),
      ('_wpnonce', '{nonce:deletecomment1}')]),
    ('comment-post-bad-nonce', 'administrator', 'POST', COMMENT,
     [('action', 'trashcomment'), ('c', '1'), ('_wpnonce', '0123456789'),
      ('_wp_http_referer', '/wp-admin/edit-comments.php?s=a\\b\\\\c')]),
    ('comment-post-missing', 'administrator', 'POST', COMMENT,
     [('action', 'trashcomment'), ('c', '999999'), ('_wpnonce', '{nonce:deletecomment999999}')]),
    # Customizer: previewing another block theme, existing custom_css post, and published changeset rejection.
    ('customize-theme-preview', 'administrator', 'GET',
     '/wp-admin/customize.php?changeset_uuid=33333333-3333-4333-8333-333333333333&theme=twentytwentyfour',
     None,
     lambda native, users=None: native.wp(
         'eval', "wp_get_theme('twentytwentyfour')->get_block_patterns();")),
    ('customize-custom-css', 'administrator', 'GET',
     '/wp-admin/customize.php?changeset_uuid=55555555-5555-4555-8555-555555555555',
     None,
     lambda native, users=None: native.wp(
         'eval', "wp_update_custom_css_post('body { color: #123456; }', array('stylesheet' => 'twentytwentyfive'));")),
    ('customize-restore-auto-draft', 'administrator', 'GET',
     '/wp-admin/customize.php?changeset_uuid=55555555-5555-4555-8555-555555555555',
     None, customize_auto_drafts),
    ('customize-changeset-published', 'administrator', 'GET',
     '/wp-admin/customize.php?changeset_uuid=66666666-6666-4666-8666-666666666666',
     None,
     lambda native, users=None: native.wp(
         'post', 'create', '--post_type=customize_changeset', '--post_status=publish',
         '--post_name=66666666-6666-4666-8666-666666666666', '--post_content={}')),
    # Customizer AJAX: save, trash, refresh_nonces, override_lock, dismiss_autosave_or_lock.
    ('customize-refresh-nonces', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_refresh_nonces'), ('wp_customize', 'on')], None),
    ('customize-save-invalid-nonce', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_save'), ('wp_customize', 'on'), ('nonce', 'badnonce')], None),
    ('customize-save-bad-status', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_save'), ('wp_customize', 'on'),
      ('nonce', '{nonce:save-customize_twentytwentyfive}'),
      ('customize_changeset_status', 'bogus')], None),
    ('customize-save-draft', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_save'), ('wp_customize', 'on'),
      ('nonce', '{nonce:save-customize_twentytwentyfive}'),
      ('customize_changeset_uuid', '77777777-7777-4777-8777-777777777777'),
      ('customize_changeset_status', 'draft'),
      ('customize_changeset_title', 'My Draft'),
      ('customize_changeset_data', '{"blogname":{"value":"Draft Title"}}')], None),
    ('customize-save-unrecognized', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_save'), ('wp_customize', 'on'),
      ('nonce', '{nonce:save-customize_twentytwentyfive}'),
      ('customize_changeset_uuid', '99999999-9999-4999-8999-999999999999'),
      ('customize_changeset_status', 'draft'),
      ('customize_changeset_data', '{"no_such_setting":{"value":"x"}}')], None),
    ('customize-trash', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_trash'), ('wp_customize', 'on'),
      ('nonce', '{nonce:trash_customize_changeset}'),
      ('customize_changeset_uuid', 'aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa')],
     lambda native, users=None: native.wp(
         'post', 'create', '--post_type=customize_changeset', '--post_status=draft',
         '--post_name=aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa', '--post_content={}')),
    ('customize-override-lock', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_override_changeset_lock'), ('wp_customize', 'on'),
      ('nonce', '{nonce:customize_override_changeset_lock}'),
      ('customize_changeset_uuid', 'bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb')],
     lambda native, users=None: native.wp(
         'post', 'create', '--post_type=customize_changeset', '--post_status=draft',
         '--post_name=bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb', '--post_content={}')),
    ('customize-dismiss-lock', 'administrator', 'POST', '/wp-admin/admin-ajax.php',
     [('action', 'customize_dismiss_autosave_or_lock'), ('wp_customize', 'on'),
      ('nonce', '{nonce:customize_dismiss_autosave_or_lock}'),
      ('customize_changeset_uuid', 'cccccccc-cccc-4ccc-8ccc-cccccccccccc'),
      ('dismiss_lock', '1')],
     lambda native, users=None: native.wp(
         'post', 'create', '--post_type=customize_changeset', '--post_status=draft',
         '--post_name=cccccccc-cccc-4ccc-8ccc-cccccccccccc', '--post_content={}')),
    # Customizer preview frames (front-end customize_changeset_uuid).
    ('customize-preview-invalid-uuid', 'administrator', 'GET',
     '/?customize_changeset_uuid=not-a-uuid', None, None),
    ('customize-preview-nonexistent-sub', 'subscriber', 'GET',
     '/?customize_changeset_uuid=dddddddd-dddd-4ddd-8ddd-dddddddddddd', None, None),
    ('customize-preview-unauth-channel', 'subscriber', 'GET',
     '/?customize_changeset_uuid=eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee&customize_messenger_channel=preview-0',
     None,
     lambda native, users=None: native.wp(
         'post', 'create', '--post_type=customize_changeset', '--post_status=draft',
         '--post_name=eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee', '--post_content={}')),
    ('customize-preview-feed-sub', 'subscriber', 'GET',
     '/?feed=rss2&customize_changeset_uuid=ffffffff-ffff-4fff-8fff-ffffffffffff',
     None,
     lambda native, users=None: native.wp(
         'post', 'create', '--post_type=customize_changeset', '--post_status=draft',
         '--post_name=ffffffff-ffff-4fff-8fff-ffffffffffff',
         '--post_content={"blogname":{"value":"Previewed Site Title"},"blogdescription":{"value":"Previewed Tagline"}}')),
    ('customize-render-partials-missing', 'administrator', 'POST', '/',
     [('wp_customize', 'on'), ('wp_customize_render_partials', '1')], None),
    ('customize-render-partials-malformed', 'administrator', 'POST', '/',
     [('wp_customize', 'on'), ('wp_customize_render_partials', '1'),
      ('partials', 'notjson')], None),
    ('customize-render-partials-ok', 'administrator', 'POST', '/',
     [('wp_customize', 'on'), ('wp_customize_render_partials', '1'),
      ('partials', '{"blogname":[{}]}')], None),
    # admin-ajax: add-link-category and add-user.
    ('ajax-add-link-category-ok', 'administrator', 'POST', AJAX,
     [('action', 'add-link-category'), ('_ajax_nonce', '{nonce:addlinkcat}'),
      ('newcat', 'Fresh Link Cat')], None),
    ('ajax-add-link-category-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'add-link-category'), ('_ajax_nonce', 'badnonce'),
      ('newcat', 'Should Not Add')], None),
    ('ajax-add-user-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'add-user'), ('_ajax_nonce', '{nonce:adduser}'),
      ('user_login', 'ajaxnewuser'), ('email', 'ajaxnewuser@example.test')], None),
    ('ajax-add-user-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'add-user'), ('_ajax_nonce', 'badnonce'),
      ('user_login', 'ajaxbaduser'), ('email', 'ajaxbaduser@example.test')], None),
    ('ajax-upload-attachment-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'upload-attachment'), ('_ajax_nonce', 'badnonce')], None),
    # admin-ajax: plugin/theme updates, file editor, and plugin dependencies.
    ('ajax-install-theme-missing', 'administrator', 'POST', AJAX,
     [('action', 'install-theme'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-install-theme-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'install-theme'), ('_ajax_nonce', '{nonce:updates}'), ('slug', 'twentytwentyfour')], None),
    ('ajax-update-theme-missing', 'administrator', 'POST', AJAX,
     [('action', 'update-theme'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-update-theme-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'update-theme'), ('_ajax_nonce', '{nonce:updates}'), ('slug', 'twentytwentyfour')], None),
    ('ajax-delete-theme-missing', 'administrator', 'POST', AJAX,
     [('action', 'delete-theme'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-delete-theme-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'delete-theme'), ('_ajax_nonce', '{nonce:updates}'), ('slug', 'twentytwentyfour')], None),
    ('ajax-delete-theme-nonexistent', 'administrator', 'POST', AJAX,
     [('action', 'delete-theme'), ('_ajax_nonce', '{nonce:updates}'), ('slug', 'no-such-theme')], None),
    ('ajax-install-plugin-missing', 'administrator', 'POST', AJAX,
     [('action', 'install-plugin'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-install-plugin-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'install-plugin'), ('_ajax_nonce', '{nonce:updates}'), ('slug', 'akismet')], None),
    ('ajax-activate-plugin-missing', 'administrator', 'POST', AJAX,
     [('action', 'activate-plugin'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-activate-plugin-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'activate-plugin'), ('_ajax_nonce', '{nonce:updates}'),
      ('name', 'Hello Dolly'), ('slug', 'hello-dolly'), ('plugin', 'hello.php')], None),
    ('ajax-update-plugin-missing', 'administrator', 'POST', AJAX,
     [('action', 'update-plugin'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-update-plugin-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'update-plugin'), ('_ajax_nonce', '{nonce:updates}'),
      ('slug', 'hello-dolly'), ('plugin', 'hello.php')], None),
    ('ajax-delete-plugin-missing', 'administrator', 'POST', AJAX,
     [('action', 'delete-plugin'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-delete-plugin-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'delete-plugin'), ('_ajax_nonce', '{nonce:updates}'),
      ('slug', 'hello-dolly'), ('plugin', 'hello.php')], None),
    ('ajax-search-plugins-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'search-plugins'), ('_ajax_nonce', 'badnonce')], None),
    ('ajax-search-plugins-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'search-plugins'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-search-install-plugins-bad-nonce', 'administrator', 'POST', AJAX,
     [('action', 'search-install-plugins'), ('_ajax_nonce', 'badnonce')], None),
    ('ajax-search-install-plugins-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'search-install-plugins'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-edit-theme-plugin-file-missing', 'administrator', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file')], None),
    ('ajax-edit-theme-plugin-file-bad-file', 'administrator', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file'), ('file', '../wp-config.php')], None),
    ('ajax-edit-theme-plugin-file-missing-content', 'administrator', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file'), ('file', 'style.css')], None),
    ('ajax-edit-theme-plugin-file-missing-nonce', 'administrator', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file'), ('file', 'style.css'), ('newcontent', 'x')], None),
    ('ajax-edit-theme-plugin-file-missing-target', 'administrator', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file'), ('file', 'style.css'), ('newcontent', 'x'), ('nonce', 'abc')], None),
    ('ajax-edit-theme-plugin-file-plugin-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file'), ('file', 'hello.php'), ('newcontent', 'x'),
      ('nonce', 'abc'), ('plugin', 'hello.php')], None),
    ('ajax-edit-theme-plugin-file-theme-forbidden', 'subscriber', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file'), ('file', 'style.css'), ('newcontent', 'x'),
      ('nonce', 'abc'), ('theme', 'twentytwentyfour')], None),
    ('ajax-edit-theme-plugin-file-theme-missing', 'administrator', 'POST', AJAX,
     [('action', 'edit-theme-plugin-file'), ('file', 'style.css'), ('newcontent', 'x'),
      ('nonce', 'abc'), ('theme', 'no-such-theme')], None),
    ('ajax-check-plugin-deps-missing', 'administrator', 'POST', AJAX,
     [('action', 'check_plugin_dependencies'), ('_ajax_nonce', '{nonce:updates}')], None),
    ('ajax-check-plugin-deps-not-installed', 'administrator', 'POST', AJAX,
     [('action', 'check_plugin_dependencies'), ('_ajax_nonce', '{nonce:updates}'),
      ('slug', 'not-installed-plugin')], None),
]


@contextlib.contextmanager
def no_php_plugins(local):
    """The stock PHP plugins (Akismet, Hello Dolly) moved out of the
    reference site for this suite: wprs never reads PHP plugin files, so the
    comparable state is a site with no plugins installed. Restored after."""
    plugins = instance.SITE / 'wp-content/plugins'
    aside = local / 'core-plugins-aside'
    # A killed run leaves the plugins aside: put them back first.
    if aside.exists():
        for entry in sorted(aside.iterdir()):
            entry.rename(plugins / entry.name)
    aside.mkdir(exist_ok=True)
    moved = []
    try:
        for entry in sorted(plugins.iterdir()):
            if entry.name != 'index.php':
                entry.rename(aside / entry.name)
                moved.append(entry.name)
        yield
    finally:
        for name in moved:
            (aside / name).rename(plugins / name)
        aside.rmdir()


def cases(native, root, local, binary, config, selected, fetch):
    # WPRS_CORE_ONLY=a,b runs only the named write programs (local debugging).
    only = os.environ.get('WPRS_CORE_ONLY')
    programs = [p for p in PROGRAMS if p[0] in only.split(',')] if only else PROGRAMS

    def nonce_setup(fetch, users, nonces):
        # The transfer that follows copies the seeded transients.
        seed_updates(native, root)
        core_nonces(fetch, users, nonces)
        made_nonces(native, root, users, nonces)
        made_nonces(native, root, users, nonces, role='author', actions=[('author_trashpost1', 'trash-post_1')])

    if selected is not None and selected not in (SCREEN_SUITE, WRITE_SUITE):
        return []
    # wprs serves from the checkout, which has no uploads or plugins
    # directory until something creates one; an install has both (Site
    # Health's Info tab reports whether they are writable).
    for name in ('uploads', 'plugins'):
        (instance.ROOT / 'wp-content' / name).mkdir(parents=True, exist_ok=True)
    with no_php_plugins(local):
        return admin_users_check.run(
        native, root, local, binary, config, selected, fetch, name='core', screen_suite=SCREEN_SUITE,
        write_suite=WRITE_SUITE, screen_list=SCREENS, option_screens=OPTION_SCREENS, option_setup=option_layouts,
        programs=programs, nonce_setup=nonce_setup, read_only_screens=True,
        dated_screens=DATED_SCREENS)


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SCREEN_SUITE)
