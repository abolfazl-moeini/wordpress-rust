"""wp-admin/users.php: PHP-vs-Rust responses for the users list and its
role-change and delete flows, with full database state after each write.

Setup reuses the role sessions of admin-screens-check.php. Extra state
(screen options, hidden columns) is written with WP-CLI's own commands, so
this suite adds no PHP to the oracle. Form nonces are read from the
reference's own pages: both servers share salts, sessions and the nonce
tick, so the reference's nonce is the one wprs must accept. Each write
program restores its checkpoint. All mutation is restricted to the named
disposable fixture databases.
"""
import json
import os
import re
import shutil
import subprocess
import time
from urllib.parse import urlencode

import fixed_clock
import instance
import mail_capture
from admin_terms_check import send

SCREEN_SUITE = 'admin:users'
WRITE_SUITE = 'admin:user-writes'

# (case, role, path) for GETs of users.php; {nonce:bulk} is the bulk-users nonce.
SCREENS = [
    ('list', 'administrator', '/wp-admin/users.php'),
    ('role-editor', 'administrator', '/wp-admin/users.php?role=editor'),
    ('role-author', 'administrator', '/wp-admin/users.php?role=author'),
    ('role-subscriber', 'administrator', '/wp-admin/users.php?role=subscriber'),
    ('role-none', 'administrator', '/wp-admin/users.php?role=none'),
    ('role-several', 'administrator', '/wp-admin/users.php?role=editor,author'),
    ('role-several-dup', 'administrator', '/wp-admin/users.php?role=editor,editor'),
    ('role-several-admin-editor', 'administrator', '/wp-admin/users.php?role=administrator,editor'),
    ('role-trailing-comma', 'administrator', '/wp-admin/users.php?role=editor,'),
    ('role-unused', 'administrator', '/wp-admin/users.php?role=contributorx'),
    ('search-login', 'administrator', '/wp-admin/users.php?s=wprs_cap'),
    ('search-email', 'administrator', '/wp-admin/users.php?s=%40example.test'),
    ('search-numeric', 'administrator', '/wp-admin/users.php?s=3'),
    ('search-stars', 'administrator', '/wp-admin/users.php?s=*edit*'),
    ('search-url', 'administrator', '/wp-admin/users.php?s=http%3A%2F%2Fnowhere.test'),
    ('search-none', 'administrator', '/wp-admin/users.php?s=nomatch'),
    ('search-role', 'administrator', '/wp-admin/users.php?s=wprs&role=author'),
    ('orderby-email-desc', 'administrator', '/wp-admin/users.php?orderby=email&order=desc'),
    ('orderby-login-asc', 'administrator', '/wp-admin/users.php?orderby=login&order=asc'),
    ('orderby-name', 'administrator', '/wp-admin/users.php?orderby=name'),
    ('orderby-post-count', 'administrator', '/wp-admin/users.php?orderby=post_count&order=desc'),
    ('orderby-post-count-asc', 'administrator', '/wp-admin/users.php?orderby=post_count&order=asc'),
    ('orderby-unknown', 'administrator', '/wp-admin/users.php?orderby=frob&order=asc'),
    ('order-only', 'administrator', '/wp-admin/users.php?order=desc'),
    ('paged-past-end', 'administrator', '/wp-admin/users.php?paged=9'),
    ('message-promote', 'administrator', '/wp-admin/users.php?update=promote'),
    ('message-deleted-one', 'administrator', '/wp-admin/users.php?delete_count=1&update=del'),
    ('message-deleted-many', 'administrator', '/wp-admin/users.php?delete_count=3&update=del'),
    ('message-err-admin-del', 'administrator', '/wp-admin/users.php?delete_count=2&update=err_admin_del'),
    ('message-err-reassign', 'administrator', '/wp-admin/users.php?delete_count=0&update=err_missing_reassign'),
    ('message-err-admin-role', 'administrator', '/wp-admin/users.php?update=err_admin_role'),
    ('message-add', 'administrator', '/wp-admin/users.php?update=add&id=6'),
    ('message-add-no-id', 'administrator', '/wp-admin/users.php?update=add'),
    ('message-reset', 'administrator', '/wp-admin/users.php?reset_count=0&update=resetpassword'),
    ('message-remove', 'administrator', '/wp-admin/users.php?update=remove'),
    ('message-unknown', 'administrator', '/wp-admin/users.php?update=frob'),
    ('editor', 'editor', '/wp-admin/users.php'),
    ('author', 'author', '/wp-admin/users.php'),
    ('subscriber', 'subscriber', '/wp-admin/users.php'),
    ('search-redirect', 'administrator',
     '/wp-admin/users.php?s=wprs&_wpnonce={nonce:bulk}&_wp_http_referer=%2Fwp-admin%2Fusers.php&action=-1&new_role=&action2=-1&new_role2='),
    ('search-redirect-array', 'administrator',
     '/wp-admin/users.php?s=wprs&_wpnonce={nonce:bulk}&_wp_http_referer%5B%5D=%2Fwp-admin%2Fusers.php&action=-1&new_role=&action2=-1&new_role2='),
    ('action2-only', 'administrator', '/wp-admin/users.php?action=-1&action2=delete&users%5B%5D=6&_wpnonce={nonce:bulk}'),
    ('filter-action', 'administrator', '/wp-admin/users.php?action=frob&filter_action=Filter&users%5B%5D=6'),
    ('delete-screen-one', 'administrator', '/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}'),
    ('delete-screen-wp-referer', 'administrator',
     '/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}&wp_http_referer=%2Fwp-admin%2Fusers.php%3Frole%3Dsubscriber%26updated%3D1%26delete_count%3D2'),
    ('delete-screen-wp-referer-empty', 'administrator',
     '/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}&wp_http_referer='),
    ('delete-screen-wp-referer-quote', 'administrator',
     '/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}&wp_http_referer=%2Fwp-admin%2Fusers.php%3Fs%3D%22%3E%3Cb%3E%26wp_http_referer%3Dx'),
    ('delete-screen-content', 'administrator', '/wp-admin/users.php?action=delete&user=4&_wpnonce={nonce:bulk}'),
    ('delete-screen-many', 'administrator',
     '/wp-admin/users.php?_wpnonce={nonce:bulk}&action=delete&users%5B%5D=1&users%5B%5D=4&users%5B%5D=9&users%5B%5D=5'),
    ('delete-screen-self', 'administrator', '/wp-admin/users.php?action=delete&user=1&_wpnonce={nonce:bulk}'),
    ('delete-screen-error', 'administrator',
     '/wp-admin/users.php?action=delete&users%5B%5D=9&error=true&_wpnonce={nonce:bulk}'),
    ('delete-screen-bad-nonce', 'administrator', '/wp-admin/users.php?action=delete&user=9&_wpnonce=0123456789'),
    ('delete-screen-nobody', 'administrator', '/wp-admin/users.php?action=delete&_wpnonce={nonce:bulk}'),
    ('remove-action', 'administrator', '/wp-admin/users.php?action=remove&user=9&_wpnonce={nonce:bulk}'),
    # user-edit.php and user-new.php up to their forms.
    ('edit-missing-user', 'administrator', '/wp-admin/user-edit.php?user_id=9999'),
    ('edit-no-user', 'administrator', '/wp-admin/user-edit.php'),
    ('edit-editor', 'editor', '/wp-admin/user-edit.php?user_id=6'),
    ('edit-author-admin', 'author', '/wp-admin/user-edit.php?user_id=1'),
    ('new-editor', 'editor', '/wp-admin/user-new.php'),
    ('new-subscriber', 'subscriber', '/wp-admin/user-new.php'),
]

# Compared after the screen options phase: four users per page and two
# hidden columns for the administrator.
OPTION_SCREENS = [
    ('per-page', 'administrator', '/wp-admin/users.php'),
    ('per-page-2', 'administrator', '/wp-admin/users.php?paged=2'),
    ('per-page-3', 'administrator', '/wp-admin/users.php?paged=3'),
    ('per-page-past-end', 'administrator', '/wp-admin/users.php?paged=4'),
    ('per-page-search', 'administrator', '/wp-admin/users.php?s=wprs&paged=2&orderby=email&order=asc'),
    ('per-page-excerpt', 'administrator', '/wp-admin/users.php?role=author', 'posts_list_mode%3Dexcerpt'),
]


def promote(users, role, extra=()):
    fields = [('_wpnonce', '{nonce:bulk}'), ('_wp_http_referer', '/wp-admin/users.php'), ('action', '-1'),
              ('new_role', role), ('changeit', 'Change'), *[('users[]', str(u)) for u in users],
              ('action2', '-1'), ('new_role2', '')]
    overrides = dict(extra)
    return '/wp-admin/users.php?' + urlencode([(k, overrides.pop(k, v)) for k, v in fields] + list(overrides.items()),
                                              safe='{}:')


def dodelete(users, options, reassign=(), nonce='{nonce:delete}'):
    fields = [('_wpnonce', nonce), ('_wp_http_referer', '/wp-admin/users.php?action=delete&user=%d' % users[0])]
    fields += [('users[]', str(u)) for u in users]
    fields += [('delete_option[%d]' % u, o) for u, o in options]
    fields += [('reassign_user[%d]' % u, str(r)) for u, r in reassign]
    fields += [('action', 'dodelete'), ('submit', 'Confirm Deletion')]
    return fields


def edit(user, extra=(), nonce=None, drop=()):
    """The user-edit.php form for another user, as a browser posts it."""
    fields = [('_wpnonce', nonce or '{nonce:edit%d}' % user),
              ('_wp_http_referer', '/wp-admin/user-edit.php?user_id=%d' % user),
              ('admin_color', 'fresh'), ('admin_bar_front', '1'), ('locale', 'site-default'),
              ('role', 'subscriber'), ('first_name', 'Sub'), ('last_name', 'Scriber'), ('nickname', 'wprs_subscriber'),
              ('display_name', 'Sub Scriber'), ('email', 'wprs_subscriber@example.test'), ('url', 'https://sub.example.test/'),
              ('description', 'About <b>me</b> & <script>x</script>'), ('pass1', ''), ('pass2', ''),
              ('action', 'update'), ('user_id', str(user)), ('submit', 'Update User')]
    overrides = dict(extra)
    return [(k, overrides.pop(k, v)) for k, v in fields if k not in drop] + list(overrides.items())


def profile(extra=(), nonce='{nonce:profile}'):
    """The profile.php form of the author, as a browser posts it."""
    fields = [('_wpnonce', nonce), ('_wp_http_referer', '/wp-admin/profile.php'), ('from', 'profile'),
              ('checkuser_id', '4'), ('admin_color', 'blue'), ('comment_shortcuts', 'true'), ('locale', 'site-default'),
              ('first_name', 'Au'), ('last_name', "O'Thor"), ('nickname', 'Author "nick"'),
              ('display_name', 'Au'), ('email', 'wprs_author@example.test'), ('url', 'author.example.test/path'),
              ('description', 'Bio with C:\\dir and <a href="https://x.test/" rel="nofollow">a link</a>'),
              ('pass1', ''), ('pass2', ''), ('action', 'update'), ('user_id', '4'), ('submit', 'Update Profile')]
    overrides = dict(extra)
    return [(k, overrides.pop(k, v)) for k, v in fields] + list(overrides.items())


# A pending profile email change (send_confirmation_on_profile_email's
# _new_email meta) for the confirmation-link program, set in the reference
# before the program's fixture transfer.
PENDING_HASH = '0123456789abcdef0123456789abcdef'
# A password set on user 6 (wprs_subscriber) from user-edit.php.
NEW_PASSWORD = 'Correct-Horse-7-Battery'
NEW_AUTHOR_EMAIL = 'wprs-author-new@example.test'
PENDING = "update_user_meta(4, '_new_email', array('hash' => '%s', 'newemail' => '%s'));" % (
    PENDING_HASH, NEW_AUTHOR_EMAIL)
SETUP = {'profile-email-confirm': PENDING, 'profile-pending-email': PENDING, 'profile-email-in-use': PENDING}

def new_user(login, email, extra=()):
    """The user-new.php Add User form, as a browser posts it."""
    return [('action', 'createuser'), ('_wpnonce_create-user', '{nonce:create}'),
            ('_wp_http_referer', '/wp-admin/user-new.php'), ('user_login', login), ('email', email),
            ('first_name', ''), ('last_name', ''), ('url', ''), ('pass1', NEW_PASSWORD), ('pass2', NEW_PASSWORD),
            ('pw_weak', 'on'), ('role', 'editor'), *extra, ('createuser', 'Add User')]


# (program, role, method, path, form)
PROGRAMS = [
    ('promote-editor', 'administrator', 'GET', promote([6, 9], 'editor'), None),
    ('promote-none', 'administrator', 'GET', promote([6], 'none'), None),
    ('promote-same-role', 'administrator', 'GET', promote([3], 'editor'), None),
    ('promote-multi-role', 'administrator', 'GET', promote([8, 10], 'contributor'), None),
    ('promote-self-subscriber', 'administrator', 'GET', promote([1, 6], 'subscriber'), None),
    ('promote-self-editor-ok', 'administrator', 'GET', promote([1], 'administrator'), None),
    ('promote-self-none', 'administrator', 'GET', promote([1], 'none'), None),
    ('bulk-other-get', 'administrator', 'GET', '/wp-admin/users.php?action=frob&users%5B%5D=6', None),
    ('bulk-other-post', 'administrator', 'POST', '/wp-admin/users.php', [('action', 'frob'), ('users[]', '6')]),
    ('bulk-other-referer', 'administrator', 'POST', '/wp-admin/users.php',
     [('action', 'frob'), ('users[]', '6'), ('_wp_http_referer', '/wp-admin/users.php?role=subscriber&paged=2')]),
    ('bulk-other-external', 'administrator', 'POST', '/wp-admin/users.php',
     [('action', 'frob'), ('users[]', '6'), ('_wp_http_referer', 'http://evil.example/x')]),
    ('bulk-other-single', 'administrator', 'POST', '/wp-admin/users.php',
     [('action', 'frob'), ('users', '6'), ('_wp_http_referer', '/wp-admin/users.php')]),
    ('bulk-other-self-referer', 'administrator', 'POST', '/wp-admin/users.php',
     [('action', 'frob'), ('users[]', '6'), ('_wp_http_referer', '/wp-admin/users.php')]),
    ('promote-wp-referer', 'administrator', 'GET',
     promote([6], 'editor', [('wp_http_referer', '/wp-admin/users.php?role=editor&updated=1&delete_count=2')]), None),
    ('promote-wp-referer-empty', 'administrator', 'GET', promote([6], 'editor', [('wp_http_referer', '')]), None),
    ('promote-wp-referer-fragment', 'administrator', 'GET',
     promote([6], 'editor', [('wp_http_referer', 'http://example.org/wp-admin/users.php?a=1#top')]), None),
    ('dodelete-wp-referer', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([9], [(9, 'delete')]) + [('wp_http_referer', '/wp-admin/users.php?role=subscriber&delete_count=1')]),
    ('promote-bad-role', 'administrator', 'GET', promote([6], 'frob'), None),
    ('promote-empty-role', 'administrator', 'GET', promote([6], ''), None),
    ('promote-no-users', 'administrator', 'GET', promote([], 'editor'), None),
    ('promote-bad-nonce', 'administrator', 'GET', promote([6], 'editor', [('_wpnonce', '0123456789')]), None),
    ('dodelete-no-content', 'administrator', 'POST', '/wp-admin/users.php', dodelete([9], [(9, 'delete')])),
    ('dodelete-reassign', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([4], [(4, 'reassign')], [(4, 3)])),
    ('dodelete-many', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([9, 5, 1], [(9, 'delete'), (5, 'reassign')], [(5, 2)])),
    ('dodelete-missing-reassign', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([4, 9], [(4, 'reassign'), (9, 'delete')], [(4, '')])),
    ('dodelete-draft-content', 'administrator', 'POST', '/wp-admin/users.php', dodelete([3], [(3, 'delete')])),
    ('dodelete-other-option', 'administrator', 'POST', '/wp-admin/users.php', dodelete([9], [(9, 'frob')])),
    ('dodelete-no-option', 'administrator', 'POST', '/wp-admin/users.php', dodelete([9, 4], [])),
    ('dodelete-no-users', 'administrator', 'POST', '/wp-admin/users.php',
     [('_wpnonce', '{nonce:delete}'), ('action', 'dodelete')]),
    ('dodelete-bad-nonce', 'administrator', 'POST', '/wp-admin/users.php',
     dodelete([9], [(9, 'delete')], nonce='0123456789')),
    ('resetpassword-self', 'administrator', 'GET', '/wp-admin/users.php?action=resetpassword&users=1&_wpnonce={nonce:bulk}', None),
    ('resetpassword-none', 'administrator', 'GET', '/wp-admin/users.php?action=resetpassword&_wpnonce={nonce:bulk}', None),
    ('resetpassword-one', 'administrator', 'GET',
     '/wp-admin/users.php?action=resetpassword&users=6&_wpnonce={nonce:bulk}', None),
    ('resetpassword-many', 'administrator', 'GET',
     '/wp-admin/users.php?action=resetpassword&users[]=6&users[]=1&users[]=9&_wpnonce={nonce:bulk}', None),
    ('doremove', 'administrator', 'POST', '/wp-admin/users.php',
     [('_wpnonce', '{nonce:remove}'), ('users[]', '9'), ('action', 'doremove')]),
    ('edit-user', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6)),
    ('edit-user-role-editor', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('role', 'editor')])),
    ('edit-user-no-role', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('role', '')])),
    ('edit-user-bad-role', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('role', 'frob')])),
    ('edit-user-quotes', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('first_name', 'O\'Neil "Q" \\ x'), ('last_name', '<em>Last</em>'), ('display_name', 'O\'Neil "Q"'),
              ('description', 'It\'s "quoted" C:\\x <a href="http://x.test/" title="t">l</a>')])),
    ('edit-user-url-scheme', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('url', 'sub.example.test/a b')])),
    ('edit-user-clear-url', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('url', 'http://')])),
    ('edit-user-empty-names', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('first_name', ''), ('last_name', '0'), ('display_name', ''), ('description', '')])),
    ('edit-user-flags', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('rich_editing', 'false'), ('syntax_highlighting', 'false'), ('infinite_scrolling', 'false'),
              ('comment_shortcuts', 'true'), ('admin_color', 'mid<night>')], drop=('admin_bar_front',))),
    ('edit-user-minimal', 'administrator', 'POST', '/wp-admin/user-edit.php',
     [(k, v) for k, v in edit(6) if k in ('_wpnonce', 'action', 'user_id', 'nickname', 'email')]),
    ('edit-user-multi-role', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(8, [('nickname', 'multi'),
     ('email', 'wprs_cap_multi@example.test'), ('role', 'author')])),
    ('edit-self-demote', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(1, [('role', 'subscriber'), ('nickname', 'wprs_admin'), ('email', 'reference@example.test')])),
    ('edit-user-referer', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('wp_http_referer', '/wp-admin/users.php?role=subscriber&update=promote&paged=1&user_id=3')])),
    ('edit-user-referer-query', 'administrator', 'POST',
     '/wp-admin/user-edit.php?wp_http_referer=%2Fwp-admin%2Fusers.php%3Fs%3Dwprs%26orderby%3Demail', edit(6)),
    ('edit-user-bad-nonce', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, nonce='0123456789')),
    ('edit-user-missing', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(9999)),
    ('edit-user-email', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('email', 'wprs-changed-six@example.test')])),
    ('edit-user-password', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('pass1', NEW_PASSWORD), ('pass2', NEW_PASSWORD)])),
    ('profile-author', 'author', 'POST', '/wp-admin/profile.php', profile()),
    ('profile-author-bad-nonce', 'author', 'POST', '/wp-admin/profile.php', profile(nonce='0123456789')),
    ('profile-email-change', 'author', 'POST', '/wp-admin/profile.php',
     profile([('email', 'wprs-author-new@example.test')])),
    ('profile-password-self', 'author', 'POST', '/wp-admin/profile.php',
     profile([('pass1', NEW_PASSWORD), ('pass2', NEW_PASSWORD)])),
    ('profile-error-nickname', 'author', 'POST', '/wp-admin/profile.php', profile([('nickname', '')])),
    ('profile-error-password-mismatch', 'author', 'POST', '/wp-admin/profile.php',
     profile([('pass1', NEW_PASSWORD), ('pass2', NEW_PASSWORD + 'x')])),
    ('profile-error-password-backslash', 'author', 'POST', '/wp-admin/profile.php',
     profile([('pass1', 'bad\\pass'), ('pass2', 'bad\\pass')])),
    ('profile-error-password-one-field', 'author', 'POST', '/wp-admin/profile.php', profile([('pass2', NEW_PASSWORD)])),
    ('profile-error-several', 'author', 'POST', '/wp-admin/profile.php',
     profile([('nickname', '0'), ('pass1', 'a\\b'), ('pass2', 'c')])),
    ('profile-email-invalid', 'author', 'POST', '/wp-admin/profile.php', profile([('email', 'not-an-email')])),
    ('profile-email-in-use', 'author', 'POST', '/wp-admin/profile.php',
     profile([('email', 'wprs_subscriber@example.test')])),
    ('profile-email-confirm', 'author', 'GET', '/wp-admin/profile.php?newuseremail=' + PENDING_HASH, None),
    ('profile-pending-email', 'author', 'GET', '/wp-admin/profile.php', None),
    ('profile-updated-notice', 'author', 'GET', '/wp-admin/profile.php?updated=true', None),
    ('profile-error-new-email', 'author', 'GET', '/wp-admin/profile.php?error=new-email', None),
    ('profile-error-unknown', 'administrator', 'GET', '/wp-admin/profile.php?updated=1&error=x', None),
    ('profile-post-no-action', 'author', 'POST', '/wp-admin/profile.php',
     [('nickname', 'Unsaved nickname'), ('updated', '1'), ('error', 'new-email')]),
    ('profile-post-unknown-action', 'author', 'POST', '/wp-admin/profile.php?updated=1',
     [('action', 'unknown'), ('wp_http_referer', '/wp-admin/users.php?role=author&update=1&user_id=4')]),
    ('profile-post-other-user', 'administrator', 'POST', '/wp-admin/profile.php', [('user_id', '6')]),
    ('profile-post-other-user-denied', 'author', 'POST', '/wp-admin/profile.php', [('user_id', '6')]),
    ('profile-post-error-and-notice', 'author', 'POST', '/wp-admin/profile.php?updated=1',
     profile([('nickname', ''), ('wp_http_referer', '/wp-admin/users.php?role=author')])),
    ('user-edit-form', 'administrator', 'GET', '/wp-admin/user-edit.php?user_id=6', None),
    ('user-edit-form-second', 'administrator', 'GET', '/wp-admin/user-edit.php?user_id=2', None),
    ('user-edit-form-third', 'administrator', 'GET', '/wp-admin/user-edit.php?user_id=4', None),
    ('user-edit-form-updated', 'administrator', 'GET', '/wp-admin/user-edit.php?user_id=6&updated=true', None),
    ('user-edit-form-referer', 'administrator', 'GET',
     '/wp-admin/user-edit.php?user_id=6&updated=1&wp_http_referer=%2Fwp-admin%2Fusers.php%3Frole%3Dsubscriber%26update%3Dpromote', None),
    ('user-edit-form-referer-new', 'administrator', 'GET',
     '/wp-admin/user-edit.php?user_id=6&updated=1&wp_http_referer=%2Fwp-admin%2Fuser-new.php', None),
    ('user-edit-form-error', 'administrator', 'GET', '/wp-admin/user-edit.php?user_id=6&error=new-email', None),
    ('user-edit-form-no-id', 'administrator', 'GET', '/wp-admin/user-edit.php', None),
    ('user-edit-form-missing', 'administrator', 'GET', '/wp-admin/user-edit.php?user_id=9999', None),
    ('user-edit-self-admin', 'administrator', 'GET', '/wp-admin/user-edit.php?user_id=1', None),
    ('user-edit-self-author', 'author', 'GET', '/wp-admin/user-edit.php?user_id=-4', None),
    ('user-edit-self-updated', 'author', 'GET',
     '/wp-admin/user-edit.php?user_id=4&updated=1&wp_http_referer=%2Fwp-admin%2Fusers.php%3Frole%3Dauthor%26user_id%3D4',
     None),
    ('user-edit-self-error', 'author', 'POST', '/wp-admin/user-edit.php?updated=1',
     profile([('nickname', ''), ('_wp_http_referer', '/wp-admin/user-edit.php?user_id=4'),
              ('wp_http_referer', '/wp-admin/users.php?role=author')])),
    ('edit-user-error-nickname', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('nickname', '')])),
    ('edit-user-error-email', 'administrator', 'POST', '/wp-admin/user-edit.php', edit(6, [('email', 'not-an-email')])),
    ('edit-user-error-email-used', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('email', 'reference@example.test')])),
    ('edit-user-error-password', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('pass1', NEW_PASSWORD), ('pass2', NEW_PASSWORD + 'x')])),
    ('edit-user-error-several', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('nickname', ''), ('email', ''), ('pass1', NEW_PASSWORD), ('pass2', '')])),
    ('edit-user-error-referer', 'administrator', 'POST', '/wp-admin/user-edit.php',
     edit(6, [('nickname', ''), ('wp_http_referer', '/wp-admin/users.php?role=subscriber')])),
    ('new-user-notify-both', 'administrator', 'POST', '/wp-admin/user-new.php',
     new_user('wprs_newbie', 'newbie@example.test', [('send_user_notification', '1')])),
    ('new-user-admin-only', 'administrator', 'POST', '/wp-admin/user-new.php',
     new_user('wprs_newbie2', 'newbie2@example.test'),
     {'password_form': '/wp-admin/user-new.php'}),
    ('new-user-bad-nonce', 'administrator', 'POST', '/wp-admin/user-new.php',
     [('action', 'createuser'), ('_wpnonce_create-user', '0123456789'), ('user_login', 'x'), ('email', 'x@example.test')]),
    ('new-user-editor', 'editor', 'POST', '/wp-admin/user-new.php',
     [('action', 'createuser'), ('_wpnonce_create-user', '0123456789')]),
]


# Captured mail per write program (users.php's resetpassword sends one
# retrieve_password() email per user but the current one); others send none.
MAIL = {'resetpassword-one': 1, 'resetpassword-many': 2, 'edit-user-email': 1, 'profile-email-change': 1,
        'profile-email-confirm': 1, 'edit-user-password': 1, 'profile-password-self': 1, 'new-user-notify-both': 2, 'new-user-admin-only': 1,
        'ajax-send-password-reset-ok': 1}
# Programs that store a fresh salted hash of NEW_PASSWORD for this login.
PASSWORD_LOGINS = {'edit-user-password': 'wprs_subscriber', 'profile-password-self': 'wprs_author', 'new-user-notify-both': 'wprs_newbie',
                   'new-user-admin-only': 'wprs_newbie2'}
DATA_PW = re.compile(r'data-pw="([^"]*)"')
PASSWORD_CHARS = set('abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!@#$%^&*()')
# Programs whose response is the profile form: its data-pw suggestion is
# wp_generate_password( 24 ), validated and then masked (as login_mail_check).
FORM_PROGRAMS = {'profile-pending-email', 'profile-updated-notice', 'profile-error-new-email',
                 'profile-post-no-action', 'profile-post-unknown-action', 'profile-post-other-user',
                 'profile-post-error-and-notice',
                 'user-edit-form', 'user-edit-form-second', 'user-edit-form-third', 'user-edit-form-updated',
                 'user-edit-form-referer', 'user-edit-form-referer-new', 'user-edit-form-error',
                 'user-edit-self-admin', 'user-edit-self-author', 'user-edit-self-updated', 'user-edit-self-error',
                 'edit-user-error-nickname', 'edit-user-error-email', 'edit-user-error-email-used',
                 'edit-user-error-password', 'edit-user-error-several', 'edit-user-error-referer',
                 'profile-error-unknown', 'profile-error-nickname', 'profile-error-password-mismatch',
                 'profile-error-password-backslash', 'profile-error-password-one-field', 'profile-error-several'}
# Programs that re-issue the signed-in user's auth cookies: the signed payload
# holds an HMAC over the (randomly salted) password hash fragment, so it differs
# by design; names, paths and expirations stay exact (as rest_user_create_check).
COOKIE_PROGRAMS = {'profile-password-self'}


def masked_cookies(fetch):
    def wrapped(*args, **kwargs):
        response = fetch(*args, **kwargs)
        headers = []
        for name, value in response['headers']:
            if name.lower() == 'set-cookie':
                pair, separator, attrs = value.partition(';')
                key, _, payload = pair.partition('=')
                if key.startswith('wordpress_') and payload != '%20':
                    payload = payload.rsplit('%7C', 1)[0] + '%7C{hmac}'
                value = key + '=' + payload + separator + attrs
            headers.append((name, value))
        return {**response, 'headers': headers}
    return wrapped


def validated_fetch(fetch, problems):
    """fetch() that checks and masks the profile form's data-pw value."""
    import html

    def wrapped(*args, **kwargs):
        response = fetch(*args, **kwargs)
        for value in DATA_PW.findall(response['body']):
            text = html.unescape(value)
            if len(text) != 24 or set(text) - PASSWORD_CHARS:
                problems.append({'field': 'data-pw'})
        return {**response, 'body': DATA_PW.sub('data-pw="validated-suggestion"', response['body'])}
    return wrapped


NEW_EMAIL_LINK = re.compile(rb'profile\.php\?newuseremail=([0-9a-f]{32})')
RESET_LINK = re.compile(rb'[?&]login=([^&\s]+)&key=([A-Za-z0-9]{20})&action=rp')


def program_mail(native, root, local, case):
    """Compare a write program's captured mail. Each reset email carries a
    random key: per login, both sides' keys are proven against their stored
    user_activation_key and the target's aligned to the reference
    (harness/php/login-mail-check.php prove), then the target's key is
    replaced by the reference's in its message."""
    from urllib.parse import unquote
    errors = []
    keys = {}
    for side, path in (('reference', mail_capture.REFERENCE), ('wprs', mail_capture.TARGET)):
        for entry in mail_capture.read(path):
            found = RESET_LINK.search(entry['message'])
            if found:
                keys.setdefault(unquote(found.group(1).decode()), {})[side] = found.group(2).decode()
    payload = local / 'users-mail-private.json'
    for login, pair in keys.items():
        if set(pair) != {'reference', 'wprs'}:
            errors.append({'field': 'reset-key', 'login': login, 'found': sorted(pair)})
            continue
        payload.unlink(missing_ok=True)
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'login': login, 'keys': pair}, output)
        try:
            native.wp('eval-file', str(root / 'harness/php/login-mail-check.php'), 'prove', str(payload))
            verified = json.loads(payload.read_text())['verified']
        finally:
            payload.unlink(missing_ok=True)
        if not all(verified.values()):
            errors.append({'field': 'reset-key', 'login': login, 'verified': verified})

    # send_confirmation_on_profile_email's random hash, proven against each
    # side's _new_email meta (harness/php/new-email-check.php).
    hashes = {}
    if case == 'profile-email-change':
        for side, path in (('reference', mail_capture.REFERENCE), ('wprs', mail_capture.TARGET)):
            found = [NEW_EMAIL_LINK.search(entry['message']) for entry in mail_capture.read(path)]
            found = [match.group(1).decode() for match in found if match]
            if len(found) == 1:
                hashes[side] = found[0]
        if set(hashes) != {'reference', 'wprs'}:
            errors.append({'field': 'new-email-hash', 'found': sorted(hashes)})
            hashes = {}
        else:
            payload.unlink(missing_ok=True)
            fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
            with os.fdopen(fd, 'w') as output:
                json.dump({'login': 'wprs_author', 'hashes': hashes, 'email': NEW_AUTHOR_EMAIL}, output)
            try:
                native.wp('eval-file', str(root / 'harness/php/new-email-check.php'), 'prove', str(payload))
                verified = json.loads(payload.read_text())['verified']
            finally:
                payload.unlink(missing_ok=True)
            if not all(verified.values()):
                errors.append({'field': 'new-email-hash', 'verified': verified})

    if case in PASSWORD_LOGINS:
        # Each side stored a fresh salted hash of the same password: prove
        # both verify and differ, then align the target's.
        payload.unlink(missing_ok=True)
        fd = os.open(payload, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'w') as output:
            json.dump({'login': PASSWORD_LOGINS[case], 'password': NEW_PASSWORD}, output)
        try:
            native.wp('eval-file', str(root / 'harness/php/login-mail-check.php'), 'canonicalize', str(payload))
            verified = json.loads(payload.read_text())['verified']
        finally:
            payload.unlink(missing_ok=True)
        if not all(verified.values()):
            errors.append({'field': 'password-hash', 'verified': verified})

    def substitute(side, entry, _errors):
        if side == 'wprs':
            message = entry['message']
            for pair in keys.values():
                if set(pair) == {'reference', 'wprs'}:
                    message = message.replace(pair['wprs'].encode(), pair['reference'].encode())
            if hashes:
                message = message.replace(hashes['wprs'].encode(), hashes['reference'].encode())
            entry = {**entry, 'message': message}
        return entry
    errors += mail_capture.compare(substitute)
    if mail_capture.count() != MAIL.get(case, 0):
        errors.append({'field': 'mail-count', 'expected': MAIL.get(case, 0), 'reference': mail_capture.count()})
    mail_capture.reset()
    return errors


def resolve(value, nonces):
    return re.sub(r'\{nonce:([a-z0-9]+)\}', lambda m: nonces[m.group(1)], value)


def scrape(fetch, path, headers, field='_wpnonce'):
    """A nonce field's value from the reference's own page."""
    page = fetch(instance.reference_base(), path, dict(headers))
    found = re.search(r'name="%s" value="([0-9a-f]+)"' % re.escape(field), page['body'])
    if not found:
        raise RuntimeError(f'No {field} on the reference page {path}')
    return found.group(1)


def user_nonces(fetch, users, nonces):
    """The users.php, user-edit.php and profile.php form nonces."""
    admin = {'Cookie': users['administrator']['cookie']}
    nonces['bulk'] = scrape(fetch, '/wp-admin/users.php', admin)
    nonces['delete'] = scrape(fetch, resolve('/wp-admin/users.php?action=delete&user=9&_wpnonce={nonce:bulk}',
                                             nonces), admin)
    for user in (1, 6, 8):
        nonces['edit%d' % user] = scrape(fetch, '/wp-admin/user-edit.php?user_id=%d' % user, admin)
    nonces['edit9999'] = '0123456789'
    nonces['profile'] = scrape(fetch, '/wp-admin/profile.php', {'Cookie': users['author']['cookie']})
    nonces['create'] = scrape(fetch, '/wp-admin/user-new.php', admin, '_wpnonce_create-user')
    # No reference screen prints a remove-users nonce on a single site; a
    # stale value exercises the nonce failure.
    nonces['remove'] = '0123456789'


def screen_options(native):
    """Four users per page and two hidden columns for the administrator."""
    native.wp('user', 'meta', 'update', '1', 'wp_users_per_page', '4')
    native.wp('user', 'meta', 'update', '1', 'manageuserscolumnshidden', '["email","role"]', '--format=json')


def cases(native, root, local, binary, config, selected, fetch):
    return run(native, root, local, binary, config, selected, fetch, name='users', screen_suite=SCREEN_SUITE,
               write_suite=WRITE_SUITE, screen_list=SCREENS, option_screens=OPTION_SCREENS,
               option_setup=screen_options, programs=PROGRAMS, nonce_setup=user_nonces, read_only_screens=True)


def run(native, root, local, binary, config, selected, fetch, *, name, screen_suite, write_suite, screen_list,
        option_screens, option_setup, programs, nonce_setup, read_only_screens=False, dated_screens=()):
    """Screens, then screens after `option_setup`, then write programs with
    database-state comparison; each against a fresh fixture transfer.
    `read_only_screens`: the screens are GETs that write nothing ordered by
    date (at most a settings-cookie time both servers stamp alike), so each
    may share the previous step's second (harness/NORMALISE.md, "Fixed
    clock") instead of waiting for a new one. `dated_screens` names the
    screens that may still write a dated row (a dashboard's Quick Draft
    auto-draft): they keep a second of their own."""
    prefix = name
    SCREEN_SUITE, WRITE_SUITE, SCREENS, OPTION_SCREENS, PROGRAMS = (
        screen_suite, write_suite, screen_list, option_screens, programs)
    suites = [suite for suite in (SCREEN_SUITE, WRITE_SUITE) if selected is None or selected == suite]
    if not suites:
        return []
    port = instance.ports()[1]
    native.available(port)
    pristine = local / f'{name}-fixture-checkpoint.json'
    program_checkpoint = local / f'{name}-program-checkpoint.json'
    # Every write program starts from the state the program loop starts in
    # (each restores it), so it is saved once; each program restores a private
    # copy because rest-write-state.php deletes the checkpoint it restores.
    setup_state = local / f'{name}-setup-checkpoint.json'
    admin_payload = local / f'{name}-admin-private.json'
    state = local / f'{name}-state-check.json'
    # The next program's fixture transfer, run in the previous program's
    # compare+restore chain when the next program has no setup step.
    ready = local / f'{name}-ready-check.json'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    base = f'http://127.0.0.1:{port}'
    current = ['setup']
    snapshot_php = str(root / 'harness/php/snapshot.php')

    def chain(*steps):
        # One WP-CLI process for several harness scripts (harness/php/chain.php):
        # a WordPress boot less per step.
        native.wp('eval-file', str(root / 'harness/php/chain.php'),
                  *(json.dumps([str(part) for part in step]) for step in steps))

    def checked(mode, path=state):
        result = json.loads(path.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError(f'{name} screen fixture transfer differs (' + current[0] + ')')
        return result

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state))
        return checked(mode)

    def prepare_program_checkpoint():
        program_checkpoint.unlink(missing_ok=True)
        fd = os.open(program_checkpoint, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, 'wb') as output, setup_state.open('rb') as source:
            shutil.copyfileobj(source, output)

    admin_payload.unlink(missing_ok=True)
    setup_state.unlink(missing_ok=True)
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    screen_rows, rows = [], []
    server = None
    try:
        native.wp('eval-file', str(root / 'harness/php/admin-screens-check.php'), 'setup', str(admin_payload))
        users = json.loads(admin_payload.read_text())['users']
        # The edit forms list downloadable languages: a stored empty list
        # keeps the reference from asking wordpress.org (SPEC 6.21).
        native.wp('option', 'update', '_site_transient_timeout_available_translations', '2000000000', '--autoload=no')
        native.wp('option', 'update', '_site_transient_available_translations', '[]', '--format=json', '--autoload=no')
        snapshot('transfer')
        with (local / f'{name}-server.log').open('w') as log:
            server = subprocess.Popen([str(binary), 'serve', '--config', str(config), '--root', str(root),
                                       '--listen', f'127.0.0.1:{port}'], cwd=root, stdout=log, stderr=log,
                                      env={**os.environ, **fixed_clock.env()})
            for _ in range(100):
                if server.poll() is not None:
                    raise RuntimeError(f'{name} screen target exited; inspect {name}-server.log')
                try:
                    if fetch(base, '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError(f'{name} screen target did not become ready')
            nonces = {}
            nonce_setup(fetch, users, nonces)
            # Rendering the edit forms fills the reference's block style
            # caches; start the comparisons from equal databases again.
            snapshot('transfer')

            def screens(items):
                for case, role, path, *settings in items:
                    cookie = users[role]['cookie']
                    if settings:
                        cookie = re.sub(r'(wp-settings-\d+=)[^;]*', lambda m: m.group(1) + settings[0], cookie)
                    errors, stable = [], False
                    for _attempt in range(3):
                        errors, stable = send(fetch, base, resolve(path, nonces), {'Cookie': cookie},
                                              dump=local / f'{prefix}-{case}' if os.environ.get('WPRS_DUMP') else None,
                                              distinct=not read_only_screens or case in dated_screens)
                        if stable:
                            break
                    screen_rows.append({'id': case, 'passed': stable and not errors, 'errors': errors})

            if SCREEN_SUITE in suites:
                current[0] = 'screens'
                screens(SCREENS)
                after = snapshot('compare')
                if not after['passed']:
                    screen_rows.append({'id': 'screens-database-state', 'passed': False,
                                        'errors': [{'field': 'database-state', 'differences': after['differences']}]})
                current[0] = 'screen options'
                native.wp('eval-file', checkpoint_php, 'save', str(program_checkpoint))
                try:
                    option_setup(native)
                    snapshot('transfer')
                    screens(OPTION_SCREENS)
                finally:
                    chain([checkpoint_php, 'restore', program_checkpoint], [snapshot_php, 'transfer', state])
                    checked('transfer')
            if WRITE_SUITE in suites:
                native.wp('eval-file', checkpoint_php, 'save', str(setup_state))
            # A program may carry a sixth element: a setup step run on the
            # reference (with the users payload) before the fixture transfer,
            # or a dict of options: 'setup' (that step), 'after' (follow-up
            # (role, path) GETs sent to both servers once the program's own
            # request is answered; their differences are reported too) and
            # 'before_compare' (a step run before the state comparison).
            # 'password_form' compares a GET before submission, validating
            # the single generated password suggestion as on profile forms.
            def program_options(program):
                extra = program[5:]
                return extra[0] if extra and isinstance(extra[0], dict) else {'setup': extra[0] if extra else None}

            def needs_setup(program):
                return program[0] in SETUP or bool(program_options(program).get('setup'))

            write_programs = PROGRAMS if WRITE_SUITE in suites else []
            # True once the previous program's chain has restored the setup
            # state and transferred it: the transfer this program would run
            # first, with nothing in between (it has no setup step).
            transferred = False
            for index, (case, role, method, path, form, *extra) in enumerate(write_programs):
                current[0] = case
                options = program_options(write_programs[index])
                following = index + 1 < len(write_programs) and not needs_setup(write_programs[index + 1])
                for _attempt in range(3):
                    prepare_program_checkpoint()
                    restored = False
                    try:
                        if case in SETUP:
                            native.wp('eval', SETUP[case])
                        if options.get('setup'):
                            options['setup'](native, users)
                        if transferred:
                            transferred = False
                            checked('transfer', ready)
                        else:
                            snapshot('transfer')
                        headers = {'Cookie': users[role]['cookie']}
                        for name, value in options.get('headers', {}).items():
                            headers[name] = resolve(value, nonces)
                        body = None
                        if form is not None:
                            body = urlencode([(key, resolve(value, nonces)) for key, value in form]).encode()
                            headers['Content-Type'] = 'application/x-www-form-urlencoded'
                        mail_capture.reset()
                        problems = []
                        requester = validated_fetch(fetch, problems) if case in FORM_PROGRAMS else fetch
                        if case in COOKIE_PROGRAMS:
                            requester = masked_cookies(requester)
                        errors = []
                        if password_form := options.get('password_form'):
                            form_fetch = validated_fetch(fetch, problems)
                            errors, stable = send(form_fetch, base, password_form,
                                                  {'Cookie': users[role]['cookie']}, distinct=False)
                            errors = [{**error, 'request': password_form} for error in errors]
                            if not stable:
                                continue
                        more, stable = send(
                            requester, base, resolve(path, nonces), headers, method, body,
                            dump=local / f'{prefix}-write-{case}' if os.environ.get('WPRS_DUMP') else None,
                            same_second=options.get('same_second', True))
                        errors.extend(more)
                        for index, (next_role, next_path) in enumerate(options.get('after', [])):
                            if not stable:
                                break
                            more, stable = send(fetch, base, resolve(next_path, nonces),
                                                {'Cookie': users[next_role]['cookie']},
                                                dump=local / f'{prefix}-write-{case}-after{index}'
                                                if os.environ.get('WPRS_DUMP') else None)
                            errors.extend({**error, 'request': next_path} for error in more)
                        if stable and options.get('before_compare'):
                            options['before_compare'](native)
                        if stable:
                            errors += problems
                            errors += program_mail(native, root, local, case)
                            steps = [[snapshot_php, 'compare', state], [checkpoint_php, 'restore', program_checkpoint]]
                            if following:
                                steps.append([snapshot_php, 'transfer', ready])
                            chain(*steps)
                            restored = True
                            transferred = following
                            after = checked('compare')
                            if not after['passed']:
                                errors.append({'field': 'database-state', 'differences': after['differences']})
                    finally:
                        if not restored:
                            native.wp('eval-file', checkpoint_php, 'restore', str(program_checkpoint))
                    if stable:
                        break
                else:
                    errors = [{'field': 'timing', 'diff': 'requests straddled a second boundary three times'}]
                rows.append({'id': case, 'passed': not errors, 'errors': errors})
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
            current[0] = 'restore'
            snapshot('transfer')
        finally:
            admin_payload.unlink(missing_ok=True)
            program_checkpoint.unlink(missing_ok=True)
            setup_state.unlink(missing_ok=True)
            ready.unlink(missing_ok=True)
            pristine.unlink(missing_ok=True)
    out = []
    if WRITE_SUITE in suites:
        out.append({'id': WRITE_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in rows),
                    'programs': len(rows), 'differences': [row for row in rows if not row['passed']]})
    if SCREEN_SUITE in suites:
        out.append({'id': SCREEN_SUITE, 'kind': 'admin', 'passed': all(row['passed'] for row in screen_rows),
                    'programs': len(screen_rows), 'differences': [row for row in screen_rows if not row['passed']]})
    return out


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SCREEN_SUITE)
