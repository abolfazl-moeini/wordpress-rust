"""Settings screens (options-discussion.php, options-media.php, ...) and
their options.php saves: PHP-vs-Rust responses, and full database state
after each save.

Runs on the users suite's runner (admin_users_check.run): role sessions
from admin-screens-check.php, option state written with WP-CLI's own
commands, form nonces read from the reference's pages. No PHP oracle
changes. All mutation is restricted to the named disposable fixture
databases.
"""

import admin_users_check

SCREEN_SUITE = 'admin:settings'
WRITE_SUITE = 'admin:settings-writes'

SCREENS = [
    ('discussion', 'administrator', '/wp-admin/options-discussion.php'),
    ('discussion-editor', 'editor', '/wp-admin/options-discussion.php'),
    ('discussion-updated', 'administrator', '/wp-admin/options-discussion.php?settings-updated=true'),
    ('media', 'administrator', '/wp-admin/options-media.php'),
    ('media-author', 'author', '/wp-admin/options-media.php'),
    ('writing-subscriber', 'subscriber', '/wp-admin/options-writing.php'),
    ('writing', 'administrator', '/wp-admin/options-writing.php'),
    ('writing-updated', 'administrator', '/wp-admin/options-writing.php?settings-updated=true'),
    ('privacy', 'administrator', '/wp-admin/options-privacy.php'),
    ('privacy-editor', 'editor', '/wp-admin/options-privacy.php'),
    ('privacy-guide', 'administrator', '/wp-admin/options-privacy.php?tab=policyguide'),
    ('privacy-guide-author', 'author', '/wp-admin/options-privacy.php?tab=policyguide'),
    # After the guide cached core's text: the next screens check it again.
    ('privacy-guide-again', 'administrator', '/wp-admin/options-privacy.php?tab=policyguide'),
    ('privacy-policy-guide', 'administrator', '/wp-admin/privacy-policy-guide.php'),
    ('privacy-policy-guide-tab', 'administrator', '/wp-admin/privacy-policy-guide.php?tab=policyguide'),
    ('privacy-policy-guide-editor', 'editor', '/wp-admin/privacy-policy-guide.php'),
    ('media-after-guide', 'administrator', '/wp-admin/options-media.php'),
    ('general', 'administrator', '/wp-admin/options-general.php'),
    ('general-updated', 'administrator', '/wp-admin/options-general.php?settings-updated=true'),
    ('general-updated-arg', 'administrator', '/wp-admin/options-general.php?updated=true'),
    ('general-query-arg', 'administrator', '/wp-admin/options-general.php?foo=bar'),
    ('general-updated-page', 'administrator', '/wp-admin/options-general.php?updated=1&page=test'),
    ('reading-query-arg', 'administrator', '/wp-admin/options-reading.php?foo=bar'),
    ('permalink-query-arg', 'administrator', '/wp-admin/options-permalink.php?foo=bar'),
    ('privacy-query-arg', 'administrator', '/wp-admin/options-privacy.php?foo=bar'),
    ('all-settings', 'administrator', '/wp-admin/options.php'),
    ('all-settings-updated', 'administrator', '/wp-admin/options.php?settings-updated=true'),
    ('all-settings-editor', 'editor', '/wp-admin/options.php'),
]

# Compared after changing the options both screens print.
OPTION_SCREENS = [
    ('discussion-changed', 'administrator', '/wp-admin/options-discussion.php'),
    ('media-changed', 'administrator', '/wp-admin/options-media.php'),
    ('privacy-missing-page', 'administrator', '/wp-admin/options-privacy.php'),
    ('general-changed', 'administrator', '/wp-admin/options-general.php'),
    ('writing-changed', 'administrator', '/wp-admin/options-writing.php'),
    ('all-settings-changed', 'administrator', '/wp-admin/options.php'),
]


def changed_options(native):
    for name, value in [('show_avatars', ''), ('avatar_default', 'initials'), ('avatar_rating', 'PG'),
                        ('thread_comments_depth', '7'), ('default_comments_page', 'oldest'),
                        ('comment_order', 'desc'), ('default_ping_status', 'closed'),
                        ('moderation_keys', 'spam\n<b>bad</b> & "words"'), ('disallowed_keys', 'one\ntwo'),
                        ('comment_max_links', '5'), ('wp_notes_notify', '0'), ('thumbnail_crop', ''),
                        ('medium_size_w', '320'), ('uploads_use_yearmonth_folders', ''),
                        ('timezone_string', 'Australia/Sydney'), ('date_format', 'j M Y'), ('time_format', 'H:i'),
                        ('start_of_week', '3'), ('users_can_register', '1'), ('default_role', 'editor'),
                        ('blogname', 'Harness <b>"Site"</b> & Co'), ('blogdescription', 'A "tagline" & more'),
                        ('new_admin_email', 'pending@example.test'),
                        ('default_post_format', 'quote'), ('mailserver_url', 'pop.example.test'),
                        ('mailserver_port', '110'), ('mailserver_login', 'login"<b>@example.test'),
                        ('mailserver_pass', 'pa"ss<x>&'), ('blog_public', '0')]:
        native.wp('option', 'update', name, value)
    native.wp('option', 'update', 'wp_page_for_privacy_policy', '9999')
    # Plain, serialized-string, array, HTML-bearing, and masked connector API key options.
    native.wp('option', 'update', 'harness_serialized_string', 's:5:"a<b>c";')
    native.wp('option', 'update', 'harness_array', '{"a":1}', '--format=json')
    native.wp('option', 'update', 'harness_html', '<b class="x">&amp; \'q\'</b>')
    native.wp('option', 'update', 'connectors_test_api_key', 'sk-test-1234567890abcdef')
    native.wp('option', 'update', 'connectors_short_api_key', 'abcd')
    native.wp('option', 'update', 'upload_path', 'wp-content/custom-uploads')
    native.wp('option', 'update', 'upload_url_path', 'https://cdn.example.test/uploads')
    native.wp('option', 'update', 'initial_db_version', '30000')
    native.wp('option', 'update', 'use_smilies', '0')
    native.wp('option', 'update', 'use_balanceTags', '1')


def settings_nonces(fetch, users, nonces):
    admin = {'Cookie': users['administrator']['cookie']}
    for page in ('discussion', 'media', 'writing', 'general', 'reading', 'permalink'):
        nonces[page] = admin_users_check.scrape(fetch, f'/wp-admin/options-{page}.php', admin)
    nonces['options'] = admin_users_check.scrape(fetch, '/wp-admin/options.php', admin)
    # The address the options hold (the form posts it back unchanged).
    general = fetch(admin_users_check.instance.reference_base(), '/wp-admin/options-general.php', dict(admin))['body']
    nonces['siteurl'] = admin_users_check.re.search(r'id="siteurl" value="([^"]*)"', general).group(1)
    nonces['adminemail'] = admin_users_check.re.search(r'id="new_admin_email"[^>]* value="([^"]*)"', general).group(1)
    privacy = fetch(admin_users_check.instance.reference_base(), '/wp-admin/options-privacy.php', dict(admin))['body']
    for action in ('set-privacy-page', 'create-privacy-page'):
        found = admin_users_check.re.search(
            r'value="%s" />\s*<.*?name="_wpnonce" value="([0-9a-f]+)"' % action, privacy, admin_users_check.re.S)
        nonces[action.split('-')[0] + 'privacy'] = found.group(1)


def save(page, fields, nonce=None):
    return [('option_page', page), ('action', 'update'), ('_wpnonce', nonce or '{nonce:%s}' % page),
            ('_wp_http_referer', f'/wp-admin/options-{page}.php'), *fields, ('submit', 'Save Changes')]


DISCUSSION = [('default_pingback_flag', '1'), ('default_comment_status', 'open'), ('require_name_email', '1'),
              ('close_comments_for_old_posts', '1'), ('close_comments_days_old', '30'), ('thread_comments', '1'),
              ('thread_comments_depth', '3'), ('page_comments', '1'), ('comments_per_page', '25'),
              ('default_comments_page', 'oldest'), ('comment_order', 'desc'), ('moderation_notify', '1'),
              ('comment_previously_approved', '1'), ('comment_max_links', '4'),
              ('moderation_keys', ' viagra\r\n\r\nspam  \nviagra\n<em>x</em> '), ('disallowed_keys', 'bad "word"'),
              ('show_avatars', '1'), ('avatar_rating', 'R'), ('avatar_default', 'identicon')]
MEDIA = [('thumbnail_size_w', '120'), ('thumbnail_size_h', '-90'), ('medium_size_w', '300px'), ('medium_size_h', ''),
         ('large_size_w', '1024'), ('large_size_h', '1024'), ('uploads_use_yearmonth_folders', '1')]
WRITING = [('default_category', '1'), ('default_post_format', 'aside'), ('mailserver_url', ' mail.example.test '),
           ('mailserver_port', '995'), ('mailserver_login', 'login@example.test'), ('mailserver_pass', 'p"a\'ss'),
           ('default_email_category', '1')]

GENERAL = [('site_icon', '0'), ('siteurl', '{nonce:siteurl}'), ('home', '{nonce:siteurl}'), ('WPLANG', ''), ('blogname', 'Harness "saved" <i>title</i>'), ('blogdescription', 'Saved & tagline'),
           ('new_admin_email', '{nonce:adminemail}'), ('users_can_register', '1'), ('default_role', 'author'),
           ('date_format', 'Y-m-d'), ('date_format_custom', 'j F Y'), ('time_format', '\\c\\u\\s\\t\\o\\m'),
           ('time_format_custom', 'l g:i a'), ('start_of_week', '2')]


READING = [('posts_per_page', '8'), ('posts_per_rss', '12'), ('rss_use_excerpt', '1'), ('show_on_front', 'page'),
           ('page_on_front', '2'), ('page_for_posts', '52'), ('blog_public', '0')]


def pretty_permalinks(native, users=None):
    native.wp('rewrite', 'structure', '/%postname%/')


def stored_zone(native, users=None):
    native.wp('option', 'update', 'timezone_string', 'Europe/Paris')


def stored_offset(native, users=None):
    native.wp('option', 'update', 'timezone_string', '')
    native.wp('option', 'update', 'gmt_offset', '3.5')


def custom_upload_paths(native, users=None):
    native.wp('option', 'update', 'upload_path', 'wp-content/custom-uploads')
    native.wp('option', 'update', 'upload_url_path', 'https://cdn.example.test/uploads')


def legacy_db_version(native, users=None):
    native.wp('option', 'update', 'initial_db_version', '30000')


def privacy_on_page_2(native, users=None):
    native.wp('option', 'update', 'wp_page_for_privacy_policy', '2')


def non_utf8_charset(native, users=None):
    native.wp('option', 'update', 'blog_charset', 'ISO-8859-1')


def show_on_front_empty_pages(native, users=None):
    native.wp('option', 'update', 'show_on_front', 'page')
    native.wp('option', 'update', 'page_on_front', '0')
    native.wp('option', 'update', 'page_for_posts', '0')


def privacy(page, nonce='{nonce:setprivacy}'):
    return [('action', 'set-privacy-page'), ('page_for_privacy_policy', page), ('_wpnonce', nonce),
            ('_wp_http_referer', '/wp-admin/options-privacy.php'), ('submit', 'Use This Page')]


PROGRAMS = [
    ('save-discussion', 'administrator', 'POST', '/wp-admin/options.php', save('discussion', DISCUSSION)),
    ('save-discussion-unchecked', 'administrator', 'POST', '/wp-admin/options.php',
     save('discussion', [('moderation_keys', ''), ('disallowed_keys', ''), ('comment_max_links', '0'),
                         ('close_comments_days_old', 'x'), ('comments_per_page', ''), ('thread_comments_depth', '2'),
                         ('avatar_default', 'blank'), ('avatar_rating', 'G')])),
    ('save-discussion-bad-nonce', 'administrator', 'POST', '/wp-admin/options.php',
     save('discussion', DISCUSSION, nonce='0123456789')),
    ('save-discussion-editor', 'editor', 'POST', '/wp-admin/options.php', save('discussion', DISCUSSION)),
    ('save-media', 'administrator', 'POST', '/wp-admin/options.php', save('media', MEDIA)),
    ('save-writing', 'administrator', 'POST', '/wp-admin/options.php',
     save('writing', WRITING + [('ping_sites', 'https://rpc.pingomatic.com/')]),
     {'after': [('administrator', '/wp-admin/options-writing.php?settings-updated=true')]}),
    ('save-writing-ping-sites', 'administrator', 'POST', '/wp-admin/options.php',
     save('writing', WRITING + [('ping_sites', 'http://rpc.example.test/\n\nhttps://other.example.test/ping <b>&')]),
     {'after': [('administrator', '/wp-admin/options-writing.php')]}),
    ('save-general-named-zone', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'Australia/Adelaide')]),
     {'after': [('administrator', '/wp-admin/options-general.php?settings-updated=true')]}),
    ('save-general-utc-offset', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'UTC-5.5')]),
     {'after': [('administrator', '/wp-admin/options-general.php')]}),
    ('save-general-no-dst-zone', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'Asia/Tokyo')]),
     {'after': [('administrator', '/wp-admin/options-general.php')]}),
    ('save-general-backward-zone', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'US/Pacific')]),
     {'after': [('administrator', '/wp-admin/options-general.php')]}),
    ('save-general-invalid-zone', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'Mars/Olympus_Mons')]),
     {'after': [('administrator', '/wp-admin/options-general.php?settings-updated=true')]}),
    ('save-general-wrong-case-zone', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'australia/adelaide')]),
     {'after': [('administrator', '/wp-admin/options-general.php?settings-updated=true')]}),
    ('save-general-empty-zone', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', '')]),
     {'after': [('administrator', '/wp-admin/options-general.php?settings-updated=true')]}),
    ('save-general-invalid-zone-keeps-stored', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'Mars/Olympus_Mons')]),
     {'setup': stored_zone, 'after': [('administrator', '/wp-admin/options-general.php')]}),
    ('save-general-invalid-zone-keeps-offset', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'Mars/Olympus_Mons')]),
     {'setup': stored_offset, 'after': [('administrator', '/wp-admin/options-general.php')]}),
    ('save-reading-front-page', 'administrator', 'POST', '/wp-admin/options.php', save('reading', READING),
     {'after': [('administrator', '/wp-admin/options-reading.php?settings-updated=true')]}),
    ('save-reading-front-page-pretty', 'administrator', 'POST', '/wp-admin/options.php', save('reading', READING),
     {'setup': pretty_permalinks, 'after': [('administrator', '/wp-admin/options-reading.php')]}),
    ('save-reading-unchanged-front-page', 'administrator', 'POST', '/wp-admin/options.php',
     save('reading', [('posts_per_page', '9'), ('show_on_front', 'posts'), ('page_on_front', '0'), ('blog_public', '1')]),
     {'setup': pretty_permalinks}),
    ('privacy-set-published', 'administrator', 'POST', '/wp-admin/options-privacy.php', privacy('2')),
    ('privacy-set-draft', 'administrator', 'POST', '/wp-admin/options-privacy.php', privacy('52')),
    ('privacy-unset', 'administrator', 'POST', '/wp-admin/options-privacy.php', privacy('0')),
    ('privacy-set-missing', 'administrator', 'POST', '/wp-admin/options-privacy.php', privacy('9999')),
    ('privacy-create', 'administrator', 'POST', '/wp-admin/options-privacy.php',
     [('action', 'create-privacy-page'), ('_wpnonce', '{nonce:createprivacy}'),
      ('_wp_http_referer', '/wp-admin/options-privacy.php'), ('submit', 'Create')]),
    ('privacy-bad-nonce', 'administrator', 'POST', '/wp-admin/options-privacy.php', privacy('2', '0123456789')),
    ('privacy-editor', 'editor', 'POST', '/wp-admin/options-privacy.php', privacy('2')),
    ('save-all-settings', 'administrator', 'POST', '/wp-admin/options.php',
     [('option_page', 'options'), ('action', 'update'), ('_wpnonce', '{nonce:options}'),
      ('_wp_http_referer', '/wp-admin/options.php'),
      ('page_options', 'blogname, blogdescription, posts_per_page'),
      ('blogname', 'All Settings "Title"'), ('blogdescription', 'Direct & Edit'),
      ('posts_per_page', '15'), ('Update', 'Save Changes')],
     {'after': [('administrator', '/wp-admin/options.php?settings-updated=true')]}),
    ('save-all-settings-empty', 'administrator', 'POST', '/wp-admin/options.php',
     [('option_page', 'options'), ('action', 'update'), ('_wpnonce', '{nonce:options}'),
      ('_wp_http_referer', '/wp-admin/options.php'), ('Update', 'Save Changes')],
     {'after': [('administrator', '/wp-admin/options.php?settings-updated=true')]}),
    ('save-media-custom-upload', 'administrator', 'POST', '/wp-admin/options.php',
     save('media', MEDIA + [('upload_path', 'wp-content/new-uploads'),
                            ('upload_url_path', 'https://files.example.test/u')]),
     {'setup': custom_upload_paths,
      'after': [('administrator', '/wp-admin/options-media.php?settings-updated=true')]}),
    ('save-writing-legacy-formatting', 'administrator', 'POST', '/wp-admin/options.php',
     save('writing', WRITING + [('use_smilies', '1'), ('use_balanceTags', '1'),
                                ('ping_sites', 'https://rpc.pingomatic.com/')]),
     {'setup': legacy_db_version,
      'after': [('administrator', '/wp-admin/options-writing.php?settings-updated=true')]}),
    ('save-general-repeated-utc', 'administrator', 'POST', '/wp-admin/options.php',
     save('general', GENERAL + [('timezone_string', 'UTC+UTC+2')]),
     {'after': [('administrator', '/wp-admin/options-general.php?settings-updated=true')]}),
    ('save-reading-same-page-warning', 'administrator', 'POST', '/wp-admin/options.php',
     save('reading', [('posts_per_page', '10'), ('posts_per_rss', '10'), ('rss_use_excerpt', '0'),
                      ('show_on_front', 'page'), ('page_on_front', '2'), ('page_for_posts', '2'),
                      ('blog_public', '1')]),
     {'after': [('administrator', '/wp-admin/options-reading.php?settings-updated=true')]}),
    ('save-reading-privacy-warning', 'administrator', 'POST', '/wp-admin/options.php',
     save('reading', [('posts_per_page', '10'), ('posts_per_rss', '10'), ('rss_use_excerpt', '0'),
                      ('show_on_front', 'page'), ('page_on_front', '2'), ('page_for_posts', '52'),
                      ('blog_public', '1')]),
     {'setup': privacy_on_page_2,
      'after': [('administrator', '/wp-admin/options-reading.php?settings-updated=true')]}),
    ('save-reading-non-utf8-charset', 'administrator', 'POST', '/wp-admin/options.php',
     save('reading', [('posts_per_page', '10'), ('posts_per_rss', '10'), ('rss_use_excerpt', '0'),
                      ('show_on_front', 'posts'), ('page_on_front', '0'), ('page_for_posts', '0'),
                      ('blog_public', '1'), ('blog_charset', 'ISO-8859-1')]),
     {'setup': non_utf8_charset,
      'after': [('administrator', '/wp-admin/options-reading.php?settings-updated=true')]}),
    ('reading-reset-show-on-front', 'administrator', 'GET', '/wp-admin/options-reading.php', [],
     {'setup': show_on_front_empty_pages}),
    ('save-permalink-category-base-only', 'administrator', 'POST', '/wp-admin/options-permalink.php',
     [('_wpnonce', '{nonce:permalink}'), ('_wp_http_referer', '/wp-admin/options-permalink.php'),
      ('category_base', 'topics'), ('submit', 'Save Changes')],
     {'after': [('administrator', '/wp-admin/options-permalink.php?settings-updated=true')]}),
]


def constants_config(local, config):
    """The reference's wp-config defines WP_HOME and WP_SITEURL; define them
    for wprs too (its own copy of the config), so the General Settings
    fields are disabled on both sides."""
    url = admin_users_check.instance.reference_base()
    path = local / 'settings-config.toml'
    text = config.read_text()
    path.write_text(text.rstrip('\n') + '\nWP_HOME = "%s"\nWP_SITEURL = "%s"\n' % (url, url))
    return path


def cases(native, root, local, binary, config, selected, fetch):
    config = constants_config(local, config)
    return admin_users_check.run(
        native, root, local, binary, config, selected, fetch, name='settings', screen_suite=SCREEN_SUITE,
        write_suite=WRITE_SUITE, screen_list=SCREENS, option_screens=OPTION_SCREENS, option_setup=changed_options,
        programs=PROGRAMS, nonce_setup=settings_nonces, read_only_screens=True)


if __name__ == '__main__':
    raise SystemExit('Run through ./harness/run case ' + SCREEN_SUITE)
