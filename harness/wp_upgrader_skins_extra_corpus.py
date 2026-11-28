"""Differential vectors for the remaining 6 Upgrader/Installer Skin classes:
- Bulk_Upgrader_Skin (12)
- Bulk_Plugin_Upgrader_Skin (4 + 1 hook)
- Bulk_Theme_Upgrader_Skin (4 + 1 hook)
- File_Upload_Upgrader (2)
- Plugin_Installer_Skin (5 + 3 hooks)
- Theme_Installer_Skin (5 + 3 hooks)
"""

SOURCE_BULK = 'wp-admin/includes/class-bulk-upgrader-skin.php'
SOURCE_FILE = 'wp-admin/includes/class-file-upload-upgrader.php'
SOURCE_PI = 'wp-admin/includes/class-plugin-installer-skin.php'
SOURCE_TI = 'wp-admin/includes/class-theme-installer-skin.php'

PROGRAMS = {
    'Bulk_Upgrader_Skin::__construct': [
        {
            'ops': [
                ['bulk_construct', {'url': 'update.php', 'nonce': 'n1'}, 1, 3],
                ['bulk_header_footer'],
                ['bulk_bulk_header'],
                ['bulk_before', 'Alpha Item'],
                ['bulk_feedback', 'Downloading %s&#8230;', ['<b>pkg</b>']],
                ['bulk_after', 'Alpha Item', True],
                ['bulk_before', 'Beta Item'],
                ['bulk_error', 'skin_upgrade_start'],
                ['bulk_error', {'wp_error': [['e1', 'Boom', '<i>io</i>']]}],
                ['bulk_after', 'Beta Item', False],
                ['bulk_before', 'Gamma Item'],
                ['bulk_after', 'Gamma Item', False],
                ['bulk_reset'],
                ['bulk_flush'],
                ['bulk_bulk_footer'],
                ['bp_init', {'url': 'update.php'}, 'Akismet', 1, 2],
                ['bp_before'],
                ['bp_after', True],
                ['bp_bulk_footer', True, False],
                ['bp_bulk_footer', True, True],
                ['bp_bulk_footer', False, False],
                ['bt_init', {'url': 'update.php'}, 'Twenty Twenty-Five', 2, 2],
                ['bt_before'],
                ['bt_after', True],
                ['bt_bulk_footer', True, True, False],
                ['bt_bulk_footer', True, True, True],
                ['bt_bulk_footer', False, False, False],
            ],
        },
    ],
    'File_Upload_Upgrader::__construct': [
        {
            'ops': [
                ['fuu_empty'],
                ['fuu_missing_id'],
                ['fuu_existing_id', 'demo-plugin.zip', 'wprs-fuu-test.zip'],
                ['fuu_backcompat_missing', '../outside.zip'],
                ['fuu_backcompat_file', 'sample upload.zip', 'sample-upload.zip'],
                ['fuu_upload_error', 'Specified file failed upload test.'],
            ],
        },
    ],
    'Plugin_Installer_Skin::__construct': [
        {
            'ops': [
                ['pi_construct', {'type': 'web', 'url': 'update.php?action=install-plugin', 'title': 'Install'}, {'name': 'Demo', 'version': '2.0'}],
                ['pi_before'],
                ['pi_hide', [['folder_exists', 'Exists', None]]],
                ['pi_after', True, 'demo/demo.php', 'plugins', False],
                ['pi_after', True, 'demo/demo.php', 'import', False],
                ['pi_after', True, 'demo/demo.php', 'press-this', False],
                ['pi_after', False, 'demo/demo.php', 'plugins', True],
                ['pi_construct', {'type': 'upload', 'url': 'update.php?action=upload-plugin', 'overwrite': ''}, None],
                ['pi_hide', [['folder_exists', 'Exists', None]]],
                ['pi_hide', [['other_err', 'Other', None]]],
                ['pi_after', True, 'demo/demo.php', 'plugins', False],
                ['pi_after', True, 'demo/demo.php', 'other', False],
                [
                    'pi_overwrite',
                    'demo/',
                    {'Name': 'Demo Plugin', 'Version': '1.0', 'Author': '<b>Alice</b>', 'RequiresWP': '6.0', 'RequiresPHP': '7.4'},
                    {'Name': 'Demo Plugin', 'Version': '2.0', 'Author': 'Bob', 'RequiresWP': '6.5', 'RequiresPHP': '8.0'},
                    False,
                ],
                [
                    'pi_overwrite',
                    'demo/',
                    {'Name': 'Demo Plugin', 'Version': '2.0', 'Author': 'Alice', 'RequiresWP': '6.0', 'RequiresPHP': '7.4'},
                    {'Name': 'Demo Plugin', 'Version': '1.0', 'Author': 'Alice', 'RequiresWP': '6.0', 'RequiresPHP': '7.4'},
                    True,
                ],
                [
                    'pi_overwrite',
                    'demo/',
                    {'Name': 'Demo Plugin', 'Version': '1.0', 'Author': 'Alice', 'RequiresWP': '6.0', 'RequiresPHP': '7.4'},
                    {'Name': 'Demo Plugin', 'Version': '2.0', 'Author': 'Alice', 'RequiresWP': '99.0', 'RequiresPHP': '99.0'},
                    False,
                ],
            ],
        },
    ],
    'Theme_Installer_Skin::__construct': [
        {
            'ops': [
                ['ti_construct', {'type': 'web', 'url': 'update.php?action=install-theme', 'title': 'Install'}, {'name': 'Starter', 'version': '1.5'}],
                ['ti_before'],
                ['ti_hide', [['folder_exists', 'Exists', None]]],
                ['ti_after', True, '', 'Starter', 'starter', True, 'twentytwentyfive', False],
                ['ti_after', True, 'starter', None, 'starter', True, 'twentytwentyfive', False],
                ['ti_after', True, 'starter', 'Starter', 'starter', True, 'twentytwentyfive', False],
                ['ti_after', True, 'classic', 'Classic', 'classic', False, 'twentytwentyfive', True],
                ['ti_after', True, 'twentytwentyfive', 'TT5', 'twentytwentyfive', True, 'twentytwentyfive', False],
                ['ti_after', False, 'starter', 'Starter', 'starter', True, 'twentytwentyfive', False],
                ['ti_construct', {'type': 'upload', 'url': 'update.php?action=upload-theme', 'overwrite': ''}, None],
                ['ti_hide', [['folder_exists', 'Exists', None]]],
                ['ti_hide', [['other_err', 'Other', None]]],
                ['ti_after', True, 'starter', 'Starter', 'starter', True, 'twentytwentyfive', False],
                [
                    'ti_overwrite',
                    'twentytwentyfive',
                    {'Name': 'Twenty Twenty-Five', 'Version': '1.0', 'Author': 'WP Team', 'RequiresWP': '6.7', 'RequiresPHP': '7.2', 'Template': ''},
                    {'Name': 'Twenty Twenty-Five', 'Version': '1.2', 'Author': 'WP Team', 'RequiresWP': '6.7', 'RequiresPHP': '7.2', 'Template': ''},
                    False,
                ],
                [
                    'ti_overwrite',
                    'twentytwentyfive',
                    {'Name': 'Twenty Twenty-Five', 'Version': '2.0', 'Author': 'WP Team', 'RequiresWP': '6.7', 'RequiresPHP': '7.2', 'Template': ''},
                    {'Name': 'Twenty Twenty-Five', 'Version': '1.0', 'Author': 'WP Team', 'RequiresWP': '6.7', 'RequiresPHP': '7.2', 'Template': 'missing-parent'},
                    True,
                ],
                [
                    'ti_overwrite',
                    'twentytwentyfive',
                    {'Name': 'Twenty Twenty-Five', 'Version': '1.0', 'Author': 'WP Team', 'RequiresWP': '6.7', 'RequiresPHP': '7.2', 'Template': ''},
                    {'Name': 'Twenty Twenty-Five', 'Version': '2.0', 'Author': 'WP Team', 'RequiresWP': '99.0', 'RequiresPHP': '99.0', 'Template': ''},
                    False,
                ],
            ],
        },
    ],
}

GOLDENS = {
    'Bulk_Upgrader_Skin::__construct': (SOURCE_BULK, len(PROGRAMS['Bulk_Upgrader_Skin::__construct'])),
    'File_Upload_Upgrader::__construct': (SOURCE_FILE, len(PROGRAMS['File_Upload_Upgrader::__construct'])),
    'Plugin_Installer_Skin::__construct': (SOURCE_PI, len(PROGRAMS['Plugin_Installer_Skin::__construct'])),
    'Theme_Installer_Skin::__construct': (SOURCE_TI, len(PROGRAMS['Theme_Installer_Skin::__construct'])),
}


def programs_for(function):
    return PROGRAMS[function]
