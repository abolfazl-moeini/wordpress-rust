"""Differential suite for wp-admin/includes/upgrade.php utility and schema helpers.

Runs against connection-local temporary options/links tables plus disposable
scratch tables (always dropped in teardown) on both pinned PHP WordPress and wprs.
"""
import json
import subprocess


def run_suite(case_id, native, root, local, binary, config, selected, payload):
    if selected is not None and selected not in ('upgrade-api', case_id):
        return []
    input_file = local / f"{case_id.replace(':', '_')}.json"
    input_file.write_text(json.dumps(payload))
    php_script = str(root / 'harness/php/upgrade-api-check.php')
    ref_raw = native.wp('eval-file', php_script, str(input_file))
    ref = json.loads(ref_raw)
    proc = subprocess.run(
        [str(binary), 'upgrade-api-check', '--config', str(config), str(input_file)],
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode != 0:
        return [{
            'id': case_id,
            'kind': 'upgrade-api',
            'passed': False,
            'programs': len(payload['calls']),
            'differences': [{'error': proc.stderr.strip() or f'exit {proc.returncode}'}],
        }]
    got = json.loads(proc.stdout)
    diffs = []
    for i, (call, want_v, got_v) in enumerate(zip(payload['calls'], ref, got)):
        if want_v != got_v:
            diffs.append({'index': i, 'call': call, 'reference': want_v, 'wprs': got_v})
    if len(ref) != len(got):
        diffs.append({'length_mismatch': {'reference': len(ref), 'wprs': len(got)}})
    return [{
        'id': case_id,
        'kind': 'upgrade-api',
        'passed': not diffs,
        'programs': len(payload['calls']),
        'differences': diffs,
    }]


def helpers_payload():
    setup = [
        'CREATE TEMPORARY TABLE {prefix}upg_tmp_options LIKE {prefix}options',
        'INSERT INTO {prefix}upg_tmp_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}upg_tmp_options RENAME TO {prefix}options',
        'CREATE TEMPORARY TABLE {prefix}upg_tmp_links LIKE {prefix}links',
        'ALTER TABLE {prefix}upg_tmp_links RENAME TO {prefix}links',
        'DROP TABLE IF EXISTS {prefix}wprs_upg_probe_tbl',
        'DROP TABLE IF EXISTS {prefix}wprs_upg_utf8_tbl',
        'DROP TABLE IF EXISTS {prefix}wprs_upg_latin1_tbl',
    ]
    teardown = [
        'DROP TABLE IF EXISTS {prefix}wprs_upg_probe_tbl',
        'DROP TABLE IF EXISTS {prefix}wprs_upg_utf8_tbl',
        'DROP TABLE IF EXISTS {prefix}wprs_upg_latin1_tbl',
    ]
    calls = [
        # deslash
        {'fn': 'deslash', 'args': ['plain text']},
        {'fn': 'deslash', 'args': [r"it\'s a \"quote\" and \\path"]},
        {'fn': 'deslash', 'args': [r"\\\'triple\' \\\"dbl\" \\\\end"]},
        {'fn': 'deslash', 'args': [r"trailing \\"]},
        {'fn': 'deslash', 'args': ['']},
        # translate_level_to_role
        {'fn': 'translate_level_to_role', 'args': [10]},
        {'fn': 'translate_level_to_role', 'args': [8]},
        {'fn': 'translate_level_to_role', 'args': [7]},
        {'fn': 'translate_level_to_role', 'args': [5]},
        {'fn': 'translate_level_to_role', 'args': [4]},
        {'fn': 'translate_level_to_role', 'args': [2]},
        {'fn': 'translate_level_to_role', 'args': [1]},
        {'fn': 'translate_level_to_role', 'args': [0]},
        {'fn': 'translate_level_to_role', 'args': [-1]},
        {'fn': 'translate_level_to_role', 'args': [11]},
        {'fn': 'translate_level_to_role', 'args': ['10']},
        {'fn': 'translate_level_to_role', 'args': ['5']},
        {'fn': 'translate_level_to_role', 'args': ['1']},
        {'fn': 'translate_level_to_role', 'args': ['0']},
        {'fn': 'translate_level_to_role', 'args': ['abc']},
        {'fn': 'translate_level_to_role', 'args': [True]},
        {'fn': 'translate_level_to_role', 'args': [False]},
        {'fn': 'translate_level_to_role', 'args': [None]},
        # wp_should_upgrade_global_tables + hook
        {'fn': 'wp_should_upgrade_global_tables', 'args': ['default']},
        {'fn': 'wp_should_upgrade_global_tables', 'args': ['observe_true']},
        {'fn': 'wp_should_upgrade_global_tables', 'args': ['force_false']},
        # __get_option
        {'fn': '__get_option', 'args': ['blogname']},
        {'fn': '__get_option', 'args': ['siteurl']},
        {'fn': '__get_option', 'args': ['home']},
        {'fn': '__get_option', 'args': ['wprs_fixture_ids']},
        {'fn': '__get_option', 'args': ['wprs_nonexistent_opt']},
        {'fn': 'sql', 'args': ["UPDATE {prefix}options SET option_value = 'topics///' WHERE option_name = 'category_base'"]},
        {'fn': 'sql', 'args': ["UPDATE {prefix}options SET option_value = 'labels///' WHERE option_name = 'tag_base'"]},
        {'fn': '__get_option', 'args': ['category_base']},
        {'fn': '__get_option', 'args': ['tag_base']},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('wprs_slash_opt', 'it\\\\\\'s \\\\\\\"here\\\\\\\"', 'no')"]},
        {'fn': 'get_alloptions_110_keys', 'args': ['blogname', 'siteurl', 'home', 'category_base', 'wprs_slash_opt', 'missing_key']},
        # wp_check_mysql_version
        {'fn': 'wp_check_mysql_version', 'args': []},
        # maybe_create_table + maybe_add_column + add_clean_index + drop_index
        {
            'fn': 'maybe_create_table',
            'args': [
                '{prefix}wprs_upg_probe_tbl',
                'CREATE TABLE {prefix}wprs_upg_probe_tbl (id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY, slug VARCHAR(64) NOT NULL DEFAULT "") ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_520_ci',
            ],
        },
        {
            'fn': 'maybe_create_table',
            'args': [
                '{prefix}wprs_upg_probe_tbl',
                'INVALID SQL SHOULD NOT RUN',
            ],
        },
        {
            'fn': 'maybe_add_column',
            'args': [
                '{prefix}wprs_upg_probe_tbl',
                'extra_col',
                'ALTER TABLE {prefix}wprs_upg_probe_tbl ADD COLUMN extra_col VARCHAR(32) NOT NULL DEFAULT ""',
            ],
        },
        {
            'fn': 'maybe_add_column',
            'args': [
                '{prefix}wprs_upg_probe_tbl',
                'extra_col',
                'INVALID SQL SHOULD NOT RUN',
            ],
        },
        {
            'fn': 'maybe_add_column',
            'args': [
                '{prefix}wprs_upg_probe_tbl',
                'never_col',
                'INVALID SQL',
            ],
        },
        {'fn': 'sql', 'args': ['ALTER TABLE {prefix}wprs_upg_probe_tbl ADD INDEX slug_0 (slug), ADD INDEX slug_3 (slug)']},
        {'fn': 'add_clean_index', 'args': ['{prefix}wprs_upg_probe_tbl', 'slug']},
        {'fn': 'show_index_names', 'args': ['{prefix}wprs_upg_probe_tbl']},
        {'fn': 'drop_index', 'args': ['{prefix}wprs_upg_probe_tbl', 'slug']},
        {'fn': 'show_index_names', 'args': ['{prefix}wprs_upg_probe_tbl']},
        # maybe_convert_table_to_utf8mb4
        {'fn': 'maybe_convert_table_to_utf8mb4', 'args': ['{prefix}wprs_upg_probe_tbl']},
        {'fn': 'sql', 'args': ['CREATE TABLE {prefix}wprs_upg_utf8_tbl (id INT PRIMARY KEY, body VARCHAR(64)) DEFAULT CHARSET=utf8mb3 COLLATE=utf8mb3_general_ci']},
        {'fn': 'maybe_convert_table_to_utf8mb4', 'args': ['{prefix}wprs_upg_utf8_tbl']},
        {'fn': 'table_charset', 'args': ['{prefix}wprs_upg_utf8_tbl']},
        {'fn': 'sql', 'args': ['CREATE TABLE {prefix}wprs_upg_latin1_tbl (id INT PRIMARY KEY, body VARCHAR(64)) DEFAULT CHARSET=latin1 COLLATE=latin1_swedish_ci']},
        {'fn': 'maybe_convert_table_to_utf8mb4', 'args': ['{prefix}wprs_upg_latin1_tbl']},
        {'fn': 'table_charset', 'args': ['{prefix}wprs_upg_latin1_tbl']},
        # maybe_disable_link_manager
        {'fn': 'update_option', 'args': ['link_manager_enabled', 1]},
        {'fn': 'maybe_disable_link_manager', 'args': [20000]},
        {'fn': 'maybe_disable_link_manager', 'args': [22006]},
        # maybe_disable_automattic_widgets
        {'fn': 'update_option', 'args': ['active_plugins', ['alpha/alpha.php', 'widgets/widgets.php', 'beta/beta.php']]},
        {'fn': 'maybe_disable_automattic_widgets', 'args': []},
        {'fn': 'maybe_disable_automattic_widgets', 'args': []},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def dbdelta_payload():
    setup = [
        'DROP TABLE IF EXISTS {prefix}wprs_dbd_t1',
        'DROP TABLE IF EXISTS {prefix}wprs_dbd_t2',
    ]
    teardown = [
        'DROP TABLE IF EXISTS {prefix}wprs_dbd_t1',
        'DROP TABLE IF EXISTS {prefix}wprs_dbd_t2',
    ]
    t1_v1 = (
        "CREATE TABLE {prefix}wprs_dbd_t1 (\n"
        "\tid bigint(20) unsigned NOT NULL auto_increment,\n"
        "\tslug varchar(64) NOT NULL default 'alpha',\n"
        "\tbody text NOT NULL,\n"
        "\tmeta_val longtext NOT NULL,\n"
        "\tPRIMARY KEY  (id),\n"
        "\tKEY slug_idx (slug(32))\n"
        ") DEFAULT CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_520_ci;"
    )
    t1_v2 = (
        "CREATE TABLE {prefix}wprs_dbd_t1 (\n"
        "\tid bigint(20) unsigned NOT NULL auto_increment,\n"
        "\tslug varchar(128) NOT NULL default 'beta',\n"
        "\tbody longtext NOT NULL,\n"
        "\tmeta_val text NOT NULL,\n"
        "\textra_num int(11) NOT NULL default '7',\n"
        "\tPRIMARY KEY  (id),\n"
        "\tKEY slug_idx (slug(64)),\n"
        "\tUNIQUE KEY extra_uniq (extra_num)\n"
        ") DEFAULT CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_520_ci;"
    )
    t2_ddl = (
        "CREATE TABLE `{prefix}wprs_dbd_t2` (\n"
        "\tid int(11) NOT NULL auto_increment,\n"
        "\tlabel varchar(40) NOT NULL default '',\n"
        "\tPRIMARY KEY  (id)\n"
        ") DEFAULT CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_520_ci;"
    )
    calls = [
        # Dry-run create
        {'fn': 'dbDelta', 'args': [t1_v1, False, 'observe_all']},
        # Execute create
        {'fn': 'dbDelta', 'args': [t1_v1, True, 'none']},
        {'fn': 'describe_table', 'args': ['{prefix}wprs_dbd_t1']},
        {'fn': 'show_index_names', 'args': ['{prefix}wprs_dbd_t1']},
        # Re-run identical DDL -> no changes (incl. MySQL 8.0.17+ int display width ignore)
        {'fn': 'dbDelta', 'args': [t1_v1, True, 'none']},
        # Upgrade schema: change varchar+default, grow text->longtext, ignore shrink longtext->text, add column, keep existing subpart index, add unique index
        {'fn': 'dbDelta', 'args': [t1_v2, False, 'none']},
        {'fn': 'dbDelta', 'args': [t1_v2, True, 'none']},
        {'fn': 'describe_table', 'args': ['{prefix}wprs_dbd_t1']},
        {'fn': 'show_index_names', 'args': ['{prefix}wprs_dbd_t1']},
        # Re-run v2 -> no changes
        {'fn': 'dbDelta', 'args': [t1_v2, True, 'none']},
        # INSERT + UPDATE via array input
        {
            'fn': 'dbDelta',
            'args': [
                [
                    "INSERT INTO {prefix}wprs_dbd_t1 (slug, body, meta_val, extra_num) VALUES ('hello', 'world', 'm', 42)",
                    "UPDATE {prefix}wprs_dbd_t1 SET slug = 'updated' WHERE extra_num = 42",
                ],
                True,
                'observe_all',
            ],
        },
        {'fn': 'select_scalar', 'args': ["SELECT slug FROM {prefix}wprs_dbd_t1 WHERE extra_num = 42"]},
        # Hook filtering: dbdelta_insert_queries clears insert
        {
            'fn': 'dbDelta',
            'args': [
                "INSERT INTO {prefix}wprs_dbd_t1 (slug, body, meta_val, extra_num) VALUES ('blocked', 'x', 'y', 99);",
                True,
                'filter_insert',
            ],
        },
        {'fn': 'select_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}wprs_dbd_t1"]},
        # Hook filtering: dbdelta_create_queries clears create (note $for_update still keeps Created table!)
        {'fn': 'dbDelta', 'args': [t2_ddl, True, 'filter_create_drop']},
        # Backticked CREATE TABLE actual creation
        {'fn': 'dbDelta', 'args': [t2_ddl, True, 'none']},
        {'fn': 'describe_table', 'args': ['{prefix}wprs_dbd_t2']},
        # Schema scopes: all, blog, global, and global skipped via wp_should_upgrade_global_tables
        {'fn': 'dbDelta', 'args': ['all', False, 'none']},
        {'fn': 'dbDelta', 'args': ['blog', False, 'none']},
        {'fn': 'dbDelta', 'args': ['global', False, 'no_global']},
        # make_db_current + make_db_current_silent
        {'fn': 'make_db_current', 'args': ['all']},
        {'fn': 'make_db_current_silent', 'args': ['blog']},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def pipeline_payload():
    setup = [
        'CREATE TEMPORARY TABLE {prefix}upg_p_options LIKE {prefix}options',
        'INSERT INTO {prefix}upg_p_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}upg_p_options RENAME TO {prefix}options',
        'CREATE TEMPORARY TABLE {prefix}upg_p_usermeta LIKE {prefix}usermeta',
        'INSERT INTO {prefix}upg_p_usermeta SELECT * FROM {prefix}usermeta',
        'ALTER TABLE {prefix}upg_p_usermeta RENAME TO {prefix}usermeta',
        'CREATE TEMPORARY TABLE {prefix}upg_p_links LIKE {prefix}links',
        'ALTER TABLE {prefix}upg_p_links RENAME TO {prefix}links',
    ]
    calls = [
        # upgrade_420 + upgrade_500 no-ops
        {'fn': 'upgrade_420', 'args': []},
        {'fn': 'upgrade_500', 'args': []},
        # upgrade_431 removes wp_batch_split_terms from cron
        {'fn': 'update_option', 'args': ['cron', {'wp_batch_split_terms': ['stale'], 'version': 2}]},
        {'fn': 'upgrade_431', 'args': []},
        {'fn': 'get_option', 'args': ['cron']},
        # upgrade_510 deletes upgrade_500_was_gutenberg_active
        {'fn': 'update_option', 'args': ['upgrade_500_was_gutenberg_active', 1]},
        {'fn': 'upgrade_510', 'args': []},
        {'fn': 'get_option', 'args': ['upgrade_500_was_gutenberg_active']},
        # upgrade_530 resets admin_email_lifespan to 0 when user lacks manage_options, keeps it for admin
        {'fn': 'update_option', 'args': ['admin_email_lifespan', 1234567890]},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'upgrade_530', 'args': []},
        {'fn': 'get_option', 'args': ['admin_email_lifespan']},
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'upgrade_530', 'args': []},
        {'fn': 'get_option', 'args': ['admin_email_lifespan']},
        # upgrade_550 migrates comment_whitelist + blacklist_keys/blocklist_keys + schedules batch
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('comment_whitelist', '1', 'no')"]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('blacklist_keys', 'spamword', 'no')"]},
        {'fn': 'upgrade_550', 'args': [48000]},
        {'fn': 'get_option', 'args': ['comment_previously_approved']},
        {'fn': 'select_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}options WHERE option_name = 'comment_whitelist'"]},
        {'fn': 'get_option', 'args': ['disallowed_keys']},
        {'fn': 'select_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}options WHERE option_name = 'blacklist_keys'"]},
        {'fn': 'get_option', 'args': ['finished_updating_comment_type']},
        {'fn': 'cron_has_hook', 'args': ['wp_update_comment_type_batch']},
        # upgrade_550 fallback to blocklist_keys
        {'fn': 'update_option', 'args': ['blocklist_keys', 'blocked2']},
        {'fn': 'upgrade_550', 'args': [48500]},
        {'fn': 'get_option', 'args': ['disallowed_keys']},
        {'fn': 'get_option', 'args': ['blocklist_keys']},
        # upgrade_560 sets auto_update_core_major, clears dirsize_cache, checks _application_passwords
        {'fn': 'set_transient', 'args': ['dirsize_cache', 'cached', 3600]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (1, '_application_passwords', 'placeholder')"]},
        {'fn': 'upgrade_560', 'args': [49000]},
        {'fn': 'get_option', 'args': ['auto_update_core_major']},
        {'fn': 'get_transient', 'args': ['dirsize_cache']},
        {'fn': 'get_option', 'args': ['using_application_passwords']},
        # upgrade_590 filters false cron entries
        {'fn': 'update_option', 'args': ['cron', {'1000': False, 'version': 2}]},
        {'fn': 'upgrade_590', 'args': [51000]},
        {'fn': 'get_option', 'args': ['cron']},
        # upgrade_600 updates user_count
        {'fn': 'upgrade_600', 'args': [53000]},
        {'fn': 'get_option', 'args': ['user_count']},
        # upgrade_630 switches can_compress_scripts to autoload
        {'fn': 'sql', 'args': ["DELETE FROM {prefix}options WHERE option_name = 'can_compress_scripts'"]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('can_compress_scripts', '1', 'no')"]},
        {'fn': 'upgrade_630', 'args': [55000]},
        {'fn': 'get_option', 'args': ['can_compress_scripts']},
        {'fn': 'get_option_autoload', 'args': ['can_compress_scripts']},
        # upgrade_640 enables attachment pages and clears wp_https_detection cron
        {'fn': 'update_option', 'args': ['wp_attachment_pages_enabled', 0]},
        {'fn': 'update_option', 'args': ['cron', {'9999999': {'wp_https_detection': {'40cd750bba9870f18aada2478b24840a': {'schedule': False, 'args': []}}}, 'version': 2}]},
        {'fn': 'upgrade_640', 'args': [56000]},
        {'fn': 'get_option', 'args': ['wp_attachment_pages_enabled']},
        {'fn': 'cron_has_hook', 'args': ['wp_https_detection']},
        # upgrade_650 disables autoload on non-active theme_mods_* with autoload='yes'
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('theme_mods_wprs_inactive', 'stub', 'yes')"]},
        {'fn': 'upgrade_650', 'args': [57000]},
        {'fn': 'get_option_autoload', 'args': ['theme_mods_wprs_inactive']},
        # upgrade_670 disables autoload on 12 options
        {'fn': 'sql', 'args': ["DELETE FROM {prefix}options WHERE option_name = 'fresh_site'"]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}options (option_name, option_value, autoload) VALUES ('fresh_site', '0', 'yes')"]},
        {'fn': 'upgrade_670', 'args': [58000]},
        {'fn': 'get_option_autoload', 'args': ['fresh_site']},
        # upgrade_682 upgrades pingomatic and twingly to https, leaves others
        {'fn': 'update_option', 'args': ['ping_sites', "http://rpc.pingomatic.com/\nhttp://rpc.twingly.com\nhttp://example.org/ping\n"]},
        {'fn': 'upgrade_682', 'args': [60000]},
        {'fn': 'get_option', 'args': ['ping_sites']},
        # upgrade_700 migrates admin_color fresh -> modern
        {'fn': 'sql', 'args': ["UPDATE {prefix}usermeta SET meta_value = 'fresh' WHERE user_id = 1 AND meta_key = 'admin_color'"]},
        {'fn': 'upgrade_700', 'args': [61000]},
        {'fn': 'select_scalar', 'args': ["SELECT meta_value FROM {prefix}usermeta WHERE user_id = 1 AND meta_key = 'admin_color' LIMIT 1"]},
        # pre_schema_upgrade no-op when version >= 34978
        {'fn': 'pre_schema_upgrade', 'args': [60000]},
        # wp_upgrade no-op when already at current db_version
        {'fn': 'wp_upgrade', 'args': []},
        # wp_upgrade end-to-end from 60000 -> 61833 (runs pre_schema_upgrade, make_db_current_silent, upgrade_all, clears wp_core_block_css_files, fires wp_upgrade action)
        {'fn': 'set_transient', 'args': ['wp_core_block_css_files', 'stale', 3600]},
        {'fn': 'update_option', 'args': ['ping_sites', 'http://rpc.pingomatic.com/']},
        {'fn': 'sql', 'args': ["UPDATE {prefix}usermeta SET meta_value = 'fresh' WHERE user_id = 1 AND meta_key = 'admin_color'"]},
        {'fn': 'update_option', 'args': ['db_version', 60000]},
        {'fn': 'update_option', 'args': ['db_upgraded', False]},
        {'fn': 'wp_upgrade', 'args': []},
        {'fn': 'get_option', 'args': ['db_version']},
        {'fn': 'get_option', 'args': ['db_upgraded']},
        {'fn': 'get_option', 'args': ['ping_sites']},
        {'fn': 'select_scalar', 'args': ["SELECT meta_value FROM {prefix}usermeta WHERE user_id = 1 AND meta_key = 'admin_color' LIMIT 1"]},
        {'fn': 'get_transient', 'args': ['wp_core_block_css_files']},
        # upgrade_all direct call from 61600 -> 61833
        {'fn': 'sql', 'args': ["UPDATE {prefix}usermeta SET meta_value = 'fresh' WHERE user_id = 1 AND meta_key = 'admin_color'"]},
        {'fn': 'update_option', 'args': ['db_version', 61600]},
        {'fn': 'upgrade_all', 'args': []},
        {'fn': 'get_option', 'args': ['db_version']},
        {'fn': 'select_scalar', 'args': ["SELECT meta_value FROM {prefix}usermeta WHERE user_id = 1 AND meta_key = 'admin_color' LIMIT 1"]},
        # wp_new_blog_notification + wp_installed_email hook
        {'fn': 'wp_new_blog_notification', 'args': ['Test Blog', 'http://127.0.0.1:8081', 1, 'The password you chose during installation.']},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': []}


def update_api_payload():
    setup = [
        'CREATE TEMPORARY TABLE {prefix}upd_options LIKE {prefix}options',
        'INSERT INTO {prefix}upd_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}upd_options RENAME TO {prefix}options',
    ]
    sample_updates = [
        {'response': 'autoupdate', 'current': '7.2.0', 'locale': 'en_US'},
        {'response': 'upgrade', 'current': '7.2.0', 'locale': 'en_US'},
        {'response': 'upgrade', 'current': '7.1.5', 'locale': 'en_US'},
    ]
    calls = [
        # Empty / missing update_core transient
        {'fn': 'set_update_core_transient', 'args': [None]},
        {'fn': 'get_core_updates', 'args': [{}]},
        {'fn': 'get_preferred_from_update_core', 'args': []},
        {'fn': 'find_core_update', 'args': ['7.2.0', 'en_US']},
        # Populated update_core transient
        {'fn': 'set_update_core_transient', 'args': [sample_updates]},
        {'fn': 'get_core_updates', 'args': [{}]},
        {'fn': 'get_preferred_from_update_core', 'args': []},
        {'fn': 'find_core_update', 'args': ['7.1.5', 'en_US']},
        {'fn': 'find_core_update', 'args': ['9.9.9', 'en_US']},
        # dismiss_core_update + undismiss_core_update
        {'fn': 'dismiss_core_update', 'args': [{'current': '7.2.0', 'locale': 'en_US'}]},
        {'fn': 'get_core_updates', 'args': [{}]},
        {'fn': 'get_core_updates', 'args': [{'dismissed': True, 'available': False}]},
        {'fn': 'undismiss_core_update', 'args': ['7.2.0', 'en_US']},
        {'fn': 'undismiss_core_update', 'args': ['7.2.0', 'en_US']},
        {'fn': 'get_preferred_from_update_core', 'args': []},
        # core_update_footer (logged-out vs admin; upgrade vs latest)
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'core_update_footer', 'args': []},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'core_update_footer', 'args': []},
        # update_nag (update-core.php skipped, admin vs non-admin, no-upgrade)
        {'fn': 'update_nag', 'args': ['update-core.php']},
        {'fn': 'update_nag', 'args': ['index.php']},
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'update_nag', 'args': ['index.php']},
        # update_right_now_message (non-admin, admin + upgrade, custom filter)
        {'fn': 'update_right_now_message', 'args': ['none']},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'update_right_now_message', 'args': ['none']},
        {'fn': 'update_right_now_message', 'args': ['custom']},
        # Latest (empty updates list)
        {'fn': 'set_update_core_transient', 'args': [[]]},
        {'fn': 'get_preferred_from_update_core', 'args': []},
        {'fn': 'core_update_footer', 'args': []},
        {'fn': 'update_nag', 'args': ['index.php']},
        {'fn': 'update_right_now_message', 'args': ['none']},
        # get_plugin_updates + wp_plugin_update_rows
        {'fn': 'set_update_plugins_transient', 'args': [{'fake/fake.php': {'slug': 'fake', 'new_version': '2.0'}}]},
        {'fn': 'get_plugin_updates', 'args': []},
        {'fn': 'wp_plugin_update_rows', 'args': []},
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'wp_plugin_update_rows', 'args': []},
        # get_theme_updates + wp_theme_update_rows
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'set_update_themes_transient', 'args': [{'twentytwentyfive': {'theme': 'twentytwentyfive', 'new_version': '9.9'}}]},
        {'fn': 'get_theme_updates', 'args': []},
        {'fn': 'wp_theme_update_rows', 'args': []},
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'wp_theme_update_rows', 'args': []},
        # maintenance_nag (off, $upgrading set, failed critical/non-critical)
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'maintenance_nag', 'args': [False]},
        {'fn': 'maintenance_nag', 'args': [True]},
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'maintenance_nag', 'args': [True]},
        {'fn': 'update_option', 'args': ['auto_core_update_failed', {'attempted': '7.2.0', 'critical': False}]},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'maintenance_nag', 'args': [False]},
        {'fn': 'update_option', 'args': ['auto_core_update_failed', {'attempted': '7.1.4', 'critical': False}]},
        {'fn': 'maintenance_nag', 'args': [False]},
        {'fn': 'update_option', 'args': ['auto_core_update_failed', {'attempted': '7.1.4', 'critical': True}]},
        {'fn': 'maintenance_nag', 'args': [False]},
        # JS templates + wp_recovery_mode_nag
        {'fn': 'wp_print_admin_notice_templates', 'args': []},
        {'fn': 'wp_print_update_row_templates', 'args': []},
        {'fn': 'wp_recovery_mode_nag', 'args': []},
        # wp_is_file_mod_allowed + wp_is_auto_update_enabled_for_type + wp_is_auto_update_forced_for_item
        {'fn': 'wp_is_file_mod_allowed', 'args': ['automatic_updater', 'none']},
        {'fn': 'wp_is_file_mod_allowed', 'args': ['automatic_updater', 'deny']},
        {'fn': 'wp_is_auto_update_enabled_for_type', 'args': ['plugin', 'enable_updater']},
        {'fn': 'wp_is_auto_update_enabled_for_type', 'args': ['theme', 'enable_updater']},
        {'fn': 'wp_is_auto_update_enabled_for_type', 'args': ['other', 'enable_updater']},
        {'fn': 'wp_is_auto_update_enabled_for_type', 'args': ['plugin', 'disable_updater']},
        {'fn': 'wp_is_auto_update_enabled_for_type', 'args': ['plugin', 'disable_plugin']},
        {'fn': 'wp_is_auto_update_enabled_for_type', 'args': ['theme', 'disable_theme']},
        {'fn': 'wp_is_auto_update_forced_for_item', 'args': ['plugin', None, {'slug': 'demo'}, 'none']},
        {'fn': 'wp_is_auto_update_forced_for_item', 'args': ['plugin', None, {'slug': 'demo'}, 'force_true']},
        {'fn': 'wp_is_auto_update_forced_for_item', 'args': ['theme', None, {'theme': 'tt5'}, 'force_false']},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': []}


def auto_updater_payload(abspath):
    setup = [
        'CREATE TEMPORARY TABLE {prefix}au_options LIKE {prefix}options',
        'INSERT INTO {prefix}au_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}au_options RENAME TO {prefix}options',
    ]
    core_item = {
        'response': 'autoupdate',
        'current': '7.2.0',
        'version': '7.2.0',
        'locale': 'en_US',
        'notify_email': True,
    }
    plugin_ok = {
        'name': 'Demo Plugin',
        'ok': True,
        'messages': ['Updating plugin&#8230;', 'Done.'],
        'item': {
            'plugin': 'demo/demo.php',
            'current_version': '1.0',
            'new_version': '1.1',
            'url': 'https://example.org/demo',
        },
    }
    plugin_fail = {
        'name': 'Broken Plugin',
        'ok': False,
        'err': {'code': 'copy_failed', 'message': 'Could not copy file.'},
        'messages': ['Unpacking&#8230;'],
        'item': {
            'plugin': 'broken/broken.php',
            'current_version': '2.0',
            'new_version': '2.1',
            'url': '',
        },
    }
    theme_ok = {
        'name': 'Twenty Twenty-Five',
        'ok': True,
        'messages': ['Updated.'],
        'item': {
            'theme': 'twentytwentyfive',
            'current_version': '1.0',
            'new_version': '1.2',
        },
    }
    theme_fail = {
        'name': 'Old Theme',
        'ok': False,
        'messages': ['Failed.'],
        'item': {
            'theme': 'oldtheme',
            'current_version': '',
            'new_version': '3.0',
        },
    }
    calls = [
        # is_allowed_dir
        {'fn': 'au_is_allowed_dir', 'args': ['/tmp']},
        {'fn': 'au_is_allowed_dir', 'args': ['   ']},
        {'fn': 'au_is_allowed_dir', 'args': ['']},
        # is_vcs_checkout + automatic_updates_is_vcs_checkout filter
        {'fn': 'au_is_vcs_checkout', 'args': ['/tmp', 'none']},
        {'fn': 'au_is_vcs_checkout', 'args': ['/tmp', 'force_false']},
        {'fn': 'au_is_vcs_checkout', 'args': ['/tmp', 'force_true']},
        # has_fatal_error
        {'fn': 'au_has_fatal_error', 'args': []},
        # Ensure update_core transient is clean so send_email uses core_update cleanly
        {'fn': 'set_update_core_transient', 'args': [None]},
        # send_core_update_notification_email (+ filter + dedupe)
        {'fn': 'au_send_core_notif', 'args': [core_item, 'force_false']},
        {'fn': 'au_send_core_notif', 'args': [core_item, 'none']},
        # Second call with same email+version is deduped -> false
        {'fn': 'au_send_core_notif', 'args': [core_item, 'force_true']},
        # after_core_update: success (+ auto_core_update_email filter), blocked send, critical error, non-critical fail
        {'fn': 'au_after_core_update', 'args': [core_item, None, 'tag_subject']},
        {'fn': 'au_after_core_update', 'args': [core_item, None, 'block_send']},
        {'fn': 'au_after_core_update', 'args': [core_item, {'code': 'disk_full', 'message': 'No space left.'}, 'none']},
        {'fn': 'au_after_core_update', 'args': [core_item, {'code': 'files_not_writable', 'message': 'Read-only.'}, 'none']},
        # after_plugin_theme_update + send_plugin_theme_email (success, fail, mixed, filters, failure dedupe)
        {'fn': 'au_after_plugin_theme', 'args': [{'plugin': [plugin_ok], 'theme': [theme_ok]}, 'tag_email']},
        {'fn': 'au_after_plugin_theme', 'args': [{'plugin': [plugin_ok]}, 'block_plugin']},
        {'fn': 'au_after_plugin_theme', 'args': [{'theme': [theme_ok]}, 'block_theme']},
        {'fn': 'au_after_plugin_theme', 'args': [{'plugin': [plugin_fail], 'theme': [theme_fail]}, 'none']},
        # Repeat same failures -> deduped (no email sent)
        {'fn': 'au_after_plugin_theme', 'args': [{'plugin': [plugin_fail], 'theme': [theme_fail]}, 'none']},
        # Mixed success + fail
        {'fn': 'au_after_plugin_theme', 'args': [{'plugin': [plugin_ok], 'theme': [theme_fail]}, 'none']},
        # send_debug_email (all success, WP_Error entry, and bool false failure + automatic_updates_debug_email filter)
        {'fn': 'au_send_debug_email', 'args': [{'core': [{'name': 'WordPress 7.2.0', 'ok': True, 'messages': ['All good.']}], 'plugin': [plugin_ok]}, 'none']},
        {'fn': 'au_send_debug_email', 'args': [{'plugin': [plugin_ok, plugin_fail], 'theme': [theme_ok, theme_fail]}, 'tag_debug']},
    ]
    return {'abspath': abspath, 'setup': setup, 'calls': calls, 'teardown': []}


def upgrader_payload(existing_file):
    setup = [
        'CREATE TEMPORARY TABLE {prefix}upgr_options LIKE {prefix}options',
        'INSERT INTO {prefix}upgr_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}upgr_options RENAME TO {prefix}options',
    ]
    nested_dirlist = {
        'root.txt': {'name': 'root.txt', 'type': 'f'},
        'sub': {
            'name': 'sub',
            'type': 'd',
            'files': {
                'a.php': {'name': 'a.php', 'type': 'f'},
                'deep': {
                    'name': 'deep',
                    'type': 'd',
                    'files': {
                        'b.php': {'name': 'b.php', 'type': 'f'},
                    },
                },
            },
        },
    }
    calls = [
        # generic_strings + Core_Upgrader::upgrade_strings
        {'fn': 'upg_generic_strings', 'args': []},
        {'fn': 'upg_core_strings', 'args': []},
        # create_lock + contention + release_lock + expired lock reclaim
        {'fn': 'upg_create_lock', 'args': ['wprs_test', 3600]},
        {'fn': 'upg_create_lock', 'args': ['wprs_test', 3600]},
        {'fn': 'upg_release_lock', 'args': ['wprs_test']},
        {'fn': 'upg_release_lock', 'args': ['wprs_test']},
        {'fn': 'update_option', 'args': ['wprs_exp.lock', 1000]},
        {'fn': 'upg_create_lock', 'args': ['wprs_exp', 60]},
        {'fn': 'upg_release_lock', 'args': ['wprs_exp']},
        # flatten_dirlist
        {'fn': 'upg_flatten_dirlist', 'args': [nested_dirlist, '']},
        {'fn': 'upg_flatten_dirlist', 'args': [nested_dirlist, 'pkg/']},
        # get_working_dir_name
        {'fn': 'upg_working_dir_name', 'args': ['/tmp/my-plugin.1.2.zip']},
        {'fn': 'upg_working_dir_name', 'args': ['/var/tmp/archive.zip.tmp']},
        # download_package (pre_download filter, existing local file, empty package error)
        {'fn': 'upg_download_package', 'args': ['https://example.org/demo.zip', 'pre_string']},
        {'fn': 'upg_download_package', 'args': [existing_file, 'none']},
        {'fn': 'upg_download_package', 'args': ['', 'none']},
        # schedule_temp_backup_cleanup
        {'fn': 'update_option', 'args': ['cron', {'version': 2}]},
        {'fn': 'upg_schedule_temp_backup_cleanup', 'args': []},
        {'fn': 'cron_has_hook', 'args': ['wp_delete_temp_updater_backups']},
        # Core_Upgrader::should_update_to_version + minor/major filters + failure_data gates
        {'fn': 'core_should_update_to_version', 'args': ['7.1.4', 'allow_minor']},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.3', 'allow_minor']},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.5', 'allow_minor']},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.5', 'block_minor']},
        {'fn': 'update_option', 'args': ['auto_update_core_major', 'unset']},
        {'fn': 'core_should_update_to_version', 'args': ['7.2.0', 'none']},
        {'fn': 'core_should_update_to_version', 'args': ['7.2.0', 'allow_major']},
        {'fn': 'core_should_update_to_version', 'args': ['7.2.0', 'block_major']},
        # auto_core_update_failed gates: non-retry same attempt, retry=true, .1.next.minor, critical
        {'fn': 'update_option', 'args': ['auto_core_update_failed', {'current': '7.1.4', 'attempted': '7.1.5', 'retry': False}]},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.5', 'allow_minor']},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.6', 'allow_minor']},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.1.next.minor', 'allow_minor']},
        {'fn': 'update_option', 'args': ['auto_core_update_failed', {'current': '7.1.4', 'attempted': '7.1.5', 'retry': True}]},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.5', 'allow_minor']},
        {'fn': 'update_option', 'args': ['auto_core_update_failed', {'current': '7.1.4', 'attempted': '7.1.5', 'critical': True}]},
        {'fn': 'core_should_update_to_version', 'args': ['7.1.6', 'allow_minor']},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': []}


def upgrader_subclasses_payload(probe_root, abspath):
    import shutil
    if probe_root.exists():
        shutil.rmtree(probe_root)
    probe_root.mkdir(parents=True, exist_ok=True)

    # Plugin package fixtures
    plug_empty = probe_root / 'plug_empty'
    plug_empty.mkdir()
    plug_bad_wp = probe_root / 'plug_bad_wp'
    plug_bad_wp.mkdir()
    (plug_bad_wp / 'demo.php').write_text("<?php\n/*\nPlugin Name: Bad WP\nVersion: 1.0\nRequires at least: 99.0\n*/\n")
    plug_ok = probe_root / 'plug_ok'
    plug_ok.mkdir()
    (plug_ok / 'demo.php').write_text("<?php\n/*\nPlugin Name: Demo Plugin\nVersion: 2.3.4\nRequires at least: 6.0\n*/\n")

    # Theme package fixtures
    th_no_style = probe_root / 'th_no_style'
    th_no_style.mkdir()
    th_no_name = probe_root / 'th_no_name'
    th_no_name.mkdir()
    (th_no_name / 'style.css').write_text("/* Just a comment */\n")
    th_no_index = probe_root / 'th_no_index'
    th_no_index.mkdir()
    (th_no_index / 'style.css').write_text("/*\nTheme Name: No Index\n*/\n")
    th_bad_wp = probe_root / 'th_bad_wp'
    th_bad_wp.mkdir()
    (th_bad_wp / 'style.css').write_text("/*\nTheme Name: Bad WP Theme\nRequires at least: 99.0\n*/\n")
    (th_bad_wp / 'index.php').write_text("<?php\n")
    th_ok = probe_root / 'th_ok'
    th_ok.mkdir()
    (th_ok / 'style.css').write_text("/*\nTheme Name: Demo Theme\nVersion: 1.2\nAuthor: WPRS\nRequires at least: 6.0\n*/\n")
    (th_ok / 'templates').mkdir()
    (th_ok / 'templates' / 'index.html').write_text("<!-- wp:paragraph --><p>hi</p><!-- /wp:paragraph -->\n")
    th_child = probe_root / 'th_child'
    th_child.mkdir()
    (th_child / 'style.css').write_text("/*\nTheme Name: Child Demo\nTemplate: twentytwentyfive\n*/\n")

    # Language pack fixtures
    lp_missing = probe_root / 'lp_missing'
    lp_missing.mkdir()
    (lp_missing / 'es_ES.po').write_text("msgid \"\"\nmsgstr \"\"\n")
    lp_pomo = probe_root / 'lp_pomo'
    lp_pomo.mkdir()
    (lp_pomo / 'es_ES.po').write_text("")
    (lp_pomo / 'es_ES.mo').write_text("")
    lp_php = probe_root / 'lp_php'
    lp_php.mkdir()
    (lp_php / 'es_ES.l10n.php').write_text("<?php return [];\n")

    setup = [
        'CREATE TEMPORARY TABLE {prefix}upgs_options LIKE {prefix}options',
        'INSERT INTO {prefix}upgs_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}upgs_options RENAME TO {prefix}options',
    ]
    calls = [
        # Plugin_Upgrader strings (default + overwrite modes)
        {'fn': 'plug_upgrade_strings', 'args': []},
        {'fn': 'plug_install_strings', 'args': ['']},
        {'fn': 'plug_install_strings', 'args': ['update-plugin']},
        {'fn': 'plug_install_strings', 'args': ['downgrade-plugin']},
        # Plugin_Upgrader::check_package
        {'fn': 'plug_check_package', 'args': ['__wp_error__']},
        {'fn': 'plug_check_package', 'args': [str(probe_root / 'does_not_exist') + '/']},
        {'fn': 'plug_check_package', 'args': [str(plug_empty) + '/']},
        {'fn': 'plug_check_package', 'args': [str(plug_bad_wp) + '/']},
        {'fn': 'plug_check_package', 'args': [str(plug_ok) + '/']},
        # Plugin_Upgrader::plugin_info
        {'fn': 'plug_plugin_info', 'args': [None]},
        {'fn': 'plug_plugin_info', 'args': [{}]},
        {'fn': 'plug_plugin_info', 'args': [{'destination_name': 'nonexistent-plugin-dir'}]},
        # Plugin_Upgrader::deactivate_plugin_before_upgrade
        {'fn': 'plug_deactivate_before', 'args': ['__wp_error__', {}]},
        {'fn': 'plug_deactivate_before', 'args': [True, {}]},
        {'fn': 'update_option', 'args': ['active_plugins', ['demo/demo.php', 'other/other.php']]},
        {'fn': 'plug_deactivate_before', 'args': [True, {'plugin': 'demo/demo.php'}]},
        {'fn': 'get_option', 'args': ['active_plugins']},
        {'fn': 'plug_deactivate_before', 'args': [True, {'plugin': 'inactive/inactive.php'}]},
        # Plugin_Upgrader::active_before & active_after
        {'fn': 'plug_active_before', 'args': ['__wp_error__', {'plugin': 'other/other.php'}, False]},
        {'fn': 'plug_active_before', 'args': [True, {'plugin': 'other/other.php'}, False]},
        {'fn': 'plug_active_before', 'args': [True, {'plugin': 'inactive/inactive.php'}, True]},
        {'fn': 'plug_active_after', 'args': ['__wp_error__', {'plugin': 'other/other.php'}, False]},
        {'fn': 'plug_active_after', 'args': [True, {'plugin': 'other/other.php'}, False]},
        {'fn': 'plug_active_after', 'args': [True, {'plugin': 'inactive/inactive.php'}, True]},
        # Plugin_Upgrader::upgrade (up-to-date path)
        {'fn': 'set_site_transient', 'args': ['update_plugins', {'response': {}}]},
        {'fn': 'plug_upgrade_uptodate', 'args': ['demo/demo.php']},
        # Theme_Upgrader strings (default + overwrite modes)
        {'fn': 'theme_upgrade_strings', 'args': []},
        {'fn': 'theme_install_strings', 'args': ['']},
        {'fn': 'theme_install_strings', 'args': ['update-theme']},
        {'fn': 'theme_install_strings', 'args': ['downgrade-theme']},
        # Theme_Upgrader::hide_activate_preview_actions
        {'fn': 'theme_hide_actions', 'args': [{'activate': '<a>Act</a>', 'preview': '<a>Prev</a>', 'themes_page': '<a>Back</a>'}]},
        # Theme_Upgrader::check_package
        {'fn': 'theme_check_package', 'args': ['__wp_error__']},
        {'fn': 'theme_check_package', 'args': [str(probe_root / 'missing_theme') + '/']},
        {'fn': 'theme_check_package', 'args': [str(th_no_style) + '/']},
        {'fn': 'theme_check_package', 'args': [str(th_no_name) + '/']},
        {'fn': 'theme_check_package', 'args': [str(th_no_index) + '/']},
        {'fn': 'theme_check_package', 'args': [str(th_bad_wp) + '/']},
        {'fn': 'theme_check_package', 'args': [str(th_ok) + '/']},
        {'fn': 'theme_check_package', 'args': [str(th_child) + '/']},
        # Theme_Upgrader::theme_info
        {'fn': 'theme_info', 'args': [None, None]},
        {'fn': 'theme_info', 'args': ['twentytwentyfive', None]},
        {'fn': 'theme_info', 'args': [None, {'destination_name': 'twentytwentyfive'}]},
        {'fn': 'theme_info', 'args': ['nonexistent-theme-xyz', None]},
        # Theme_Upgrader::current_before & current_after
        {'fn': 'theme_current_before', 'args': ['__wp_error__', {'theme': 'twentytwentyfive'}]},
        {'fn': 'theme_current_before', 'args': [True, {'theme': 'other-inactive-theme'}]},
        {'fn': 'theme_current_after', 'args': ['__wp_error__', {'theme': 'twentytwentyfive'}]},
        {'fn': 'theme_current_after', 'args': [True, {'theme': 'other-inactive-theme'}]},
        # Theme_Upgrader::upgrade (up-to-date path)
        {'fn': 'set_site_transient', 'args': ['update_themes', {'response': {}}]},
        {'fn': 'theme_upgrade_uptodate', 'args': ['twentytwentyfive']},
        # Language_Pack_Upgrader strings + get_name_for_update
        {'fn': 'lp_upgrade_strings', 'args': []},
        {'fn': 'lp_get_name_for_update', 'args': [{'type': 'core', 'slug': 'default'}]},
        {'fn': 'lp_get_name_for_update', 'args': [{'type': 'theme', 'slug': 'twentytwentyfive'}]},
        {'fn': 'lp_get_name_for_update', 'args': [{'type': 'theme', 'slug': 'missing-theme'}]},
        {'fn': 'lp_get_name_for_update', 'args': [{'type': 'plugin', 'slug': 'missing-plugin'}]},
        {'fn': 'lp_get_name_for_update', 'args': [{'type': 'unknown', 'slug': 'x'}]},
        # Language_Pack_Upgrader::check_package
        {'fn': 'lp_check_package', 'args': ['__wp_error__', str(lp_missing)]},
        {'fn': 'lp_check_package', 'args': [str(lp_missing), str(lp_missing)]},
        {'fn': 'lp_check_package', 'args': [str(lp_pomo), str(lp_pomo)]},
        {'fn': 'lp_check_package', 'args': [str(lp_php), str(lp_php)]},
        # wp_get_translation_updates + async_upgrade + bulk_upgrade + upgrade
        {'fn': 'set_site_transient', 'args': ['update_core', {'translations': []}]},
        {'fn': 'set_site_transient', 'args': ['update_plugins', {'translations': []}]},
        {'fn': 'set_site_transient', 'args': ['update_themes', {'translations': []}]},
        {'fn': 'wp_get_translation_updates', 'args': []},
        {'fn': 'lp_async_upgrade', 'args': ['empty']},
        {'fn': 'lp_bulk_upgrade_empty', 'args': []},
        {'fn': 'lp_upgrade_empty', 'args': []},
        {
            'fn': 'set_site_transient',
            'args': [
                'update_core',
                {
                    'translations': [
                        {'type': 'core', 'slug': 'default', 'language': 'es_ES', 'version': '7.1.4', 'autoupdate': True},
                        {'type': 'core', 'slug': 'default', 'language': 'fr_FR', 'version': '7.1.4', 'autoupdate': False},
                    ]
                },
            ],
        },
        {'fn': 'wp_get_translation_updates', 'args': []},
        {'fn': 'lp_async_upgrade', 'args': ['self']},
        {'fn': 'lp_async_upgrade', 'args': ['run']},
    ]
    return {'abspath': abspath, 'setup': setup, 'calls': calls, 'teardown': []}


def historical_payload():
    setup = [
        'CREATE TEMPORARY TABLE {prefix}hist_options LIKE {prefix}options',
        'INSERT INTO {prefix}hist_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}hist_options RENAME TO {prefix}options',
        'CREATE TEMPORARY TABLE {prefix}hist_postmeta LIKE {prefix}postmeta',
        'INSERT INTO {prefix}hist_postmeta SELECT * FROM {prefix}postmeta',
        'ALTER TABLE {prefix}hist_postmeta RENAME TO {prefix}postmeta',
        'CREATE TEMPORARY TABLE {prefix}hist_users LIKE {prefix}users',
        'INSERT INTO {prefix}hist_users SELECT * FROM {prefix}users',
        'ALTER TABLE {prefix}hist_users RENAME TO {prefix}users',
        'CREATE TEMPORARY TABLE {prefix}hist_usermeta LIKE {prefix}usermeta',
        'INSERT INTO {prefix}hist_usermeta SELECT * FROM {prefix}usermeta',
        'ALTER TABLE {prefix}hist_usermeta RENAME TO {prefix}usermeta',
        'CREATE TEMPORARY TABLE {prefix}hist_comments LIKE {prefix}comments',
        'INSERT INTO {prefix}hist_comments SELECT * FROM {prefix}comments',
        'ALTER TABLE {prefix}hist_comments RENAME TO {prefix}comments',
        'CREATE TEMPORARY TABLE {prefix}hist_commentmeta LIKE {prefix}commentmeta',
        'INSERT INTO {prefix}hist_commentmeta SELECT * FROM {prefix}commentmeta',
        'ALTER TABLE {prefix}hist_commentmeta RENAME TO {prefix}commentmeta',
        'CREATE TEMPORARY TABLE {prefix}hist_links LIKE {prefix}links',
        'ALTER TABLE {prefix}hist_links RENAME TO {prefix}links',
        'CREATE TEMPORARY TABLE {prefix}hist_terms LIKE {prefix}terms',
        'INSERT INTO {prefix}hist_terms SELECT * FROM {prefix}terms',
        'ALTER TABLE {prefix}hist_terms RENAME TO {prefix}terms',
        'CREATE TEMPORARY TABLE {prefix}hist_tt LIKE {prefix}term_taxonomy',
        'INSERT INTO {prefix}hist_tt SELECT * FROM {prefix}term_taxonomy',
        'ALTER TABLE {prefix}hist_tt RENAME TO {prefix}term_taxonomy',
        'CREATE TEMPORARY TABLE {prefix}hist_tr LIKE {prefix}term_relationships',
        'INSERT INTO {prefix}hist_tr SELECT * FROM {prefix}term_relationships',
        'ALTER TABLE {prefix}hist_tr RENAME TO {prefix}term_relationships',
        'DROP TABLE IF EXISTS {prefix}categories',
        'DROP TABLE IF EXISTS {prefix}link2cat',
        'DROP TABLE IF EXISTS {prefix}post2cat',
    ]
    teardown = [
        'DROP TABLE IF EXISTS {prefix}categories',
        'DROP TABLE IF EXISTS {prefix}link2cat',
        'DROP TABLE IF EXISTS {prefix}post2cat',
    ]
    calls = [
        # populate_roles_160 .. populate_roles_300 incrementally from empty roles
        {'fn': 'update_option', 'args': ['{prefix}user_roles', {}]},
        {'fn': 'hist_populate_roles', 'args': ['160']},
        {'fn': 'hist_populate_roles', 'args': ['210']},
        {'fn': 'hist_populate_roles', 'args': ['230']},
        {'fn': 'hist_populate_roles', 'args': ['250']},
        {'fn': 'hist_populate_roles', 'args': ['260']},
        {'fn': 'hist_populate_roles', 'args': ['270']},
        {'fn': 'hist_populate_roles', 'args': ['280']},
        {'fn': 'hist_populate_roles', 'args': ['300']},
        # upgrade_230_options_table: add legacy col on temp options table then drop it
        {'fn': 'sql', 'args': ['ALTER TABLE {prefix}options ADD COLUMN option_type VARCHAR(20) NOT NULL DEFAULT ""']},
        {'fn': 'hist_upgrade', 'args': ['230_options_table', 5000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM information_schema.columns WHERE table_schema = DATABASE() AND table_name = '{prefix}options' AND column_name = 'option_type'"]},
        # upgrade_230_old_tables
        {'fn': 'sql', 'args': ['CREATE TABLE {prefix}categories (id INT)']},
        {'fn': 'sql', 'args': ['CREATE TABLE {prefix}link2cat (id INT)']},
        {'fn': 'sql', 'args': ['CREATE TABLE {prefix}post2cat (id INT)']},
        {'fn': 'hist_upgrade', 'args': ['230_old_tables', 5000]},
        {'fn': 'sql_scalar', 'args': ["SHOW TABLES LIKE '{prefix}categories'"]},
        {'fn': 'sql_scalar', 'args': ["SHOW TABLES LIKE '{prefix}link2cat'"]},
        {'fn': 'sql_scalar', 'args': ["SHOW TABLES LIKE '{prefix}post2cat'"]},
        # upgrade_old_slugs
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (1, 'old_slug', 'legacy-slug')"]},
        {'fn': 'hist_upgrade', 'args': ['old_slugs', 5000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}postmeta WHERE meta_key = 'old_slug'"]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}postmeta WHERE meta_key = '_wp_old_slug' AND meta_value = 'legacy-slug'"]},
        # upgrade_250 / 260 / 270 / 280 role upgrades
        {'fn': 'update_option', 'args': ['{prefix}user_roles', {'administrator': {'name': 'Administrator', 'capabilities': {'read': True}}}]},
        {'fn': 'hist_upgrade', 'args': ['250', 6000]},
        {'fn': 'hist_upgrade', 'args': ['260', 7000]},
        {'fn': 'hist_upgrade', 'args': ['270', 8950]},
        {'fn': 'hist_upgrade', 'args': ['280', 10000]},
        {'fn': 'get_option', 'args': ['{prefix}user_roles']},
        # upgrade_252
        {'fn': 'sql', 'args': ["UPDATE {prefix}users SET user_activation_key = 'secret123' WHERE ID = 1"]},
        {'fn': 'hist_upgrade', 'args': ['252', 7000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}users WHERE user_activation_key != ''"]},
        # upgrade_290
        {'fn': 'update_option', 'args': ['thread_comments_depth', 1]},
        {'fn': 'update_option', 'args': ['thread_comments', 1]},
        {'fn': 'hist_upgrade', 'args': ['290', 11000]},
        {'fn': 'get_option', 'args': ['thread_comments_depth']},
        {'fn': 'get_option', 'args': ['thread_comments']},
        # upgrade_300
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (1, '{prefix}meta-box-hidden_post', 'x'), (1, 'categories_per_page', '10'), (1, 'keep_this_meta', 'y')"]},
        {'fn': 'hist_upgrade', 'args': ['300', 14000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}usermeta WHERE meta_key = '{prefix}meta-box-hidden_post'"]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}usermeta WHERE meta_key = 'categories_per_page'"]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}usermeta WHERE meta_key = 'keep_this_meta'"]},
        {'fn': 'get_option', 'args': ['{prefix}user_roles']},
        # upgrade_330
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (1, 'show_admin_bar_admin', 'true'), (1, 'plugins_last_view', 'all')"]},
        {'fn': 'hist_upgrade', 'args': ['330', 18000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}usermeta WHERE meta_key IN ('show_admin_bar_admin', 'plugins_last_view')"]},
        # upgrade_340
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (1, 'themes_last_view', 'all')"]},
        {'fn': 'update_option', 'args': ['uninstall_plugins', {'foo/foo.php': 'foo_cb'}]},
        {'fn': 'sql', 'args': ["UPDATE {prefix}options SET autoload = 'yes' WHERE option_name = 'uninstall_plugins'"]},
        {'fn': 'hist_upgrade', 'args': ['340', 20000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}usermeta WHERE meta_key = 'themes_last_view'"]},
        {'fn': 'sql_scalar', 'args': ["SELECT autoload FROM {prefix}options WHERE option_name = 'uninstall_plugins'"]},
        # upgrade_350
        {'fn': 'update_option', 'args': ['link_manager_enabled', 0]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}links (link_url, link_name) VALUES ('https://example.org', 'Example')"]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}terms (name, slug, term_group) VALUES ('Standard', 'post-format-standard', 0)"]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}term_taxonomy (term_id, taxonomy, description) SELECT term_id, 'post_format', '' FROM {prefix}terms WHERE slug = 'post-format-standard'"]},
        {'fn': 'hist_upgrade', 'args': ['350', 21000]},
        {'fn': 'get_option', 'args': ['link_manager_enabled']},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}term_taxonomy WHERE taxonomy = 'post_format'"]},
        # upgrade_370 & upgrade_372 & upgrade_450 (cron hook clearing)
        {'fn': 'update_option', 'args': ['cron', {'3000000000': {'wp_auto_updates_maybe_update': {'40cd750bba9870f18aada2478b24840a': {'schedule': False, 'args': []}}, 'wp_maybe_auto_update': {'40cd750bba9870f18aada2478b24840a': {'schedule': False, 'args': []}}}, 'version': 2}]},
        {'fn': 'hist_upgrade', 'args': ['370', 25000]},
        {'fn': 'cron_has_hook', 'args': ['wp_auto_updates_maybe_update']},
        {'fn': 'cron_has_hook', 'args': ['wp_maybe_auto_update']},
        {'fn': 'hist_upgrade', 'args': ['372', 26000]},
        {'fn': 'cron_has_hook', 'args': ['wp_maybe_auto_update']},
        {'fn': 'update_option', 'args': ['cron', {'3000000000': {'wp_maybe_auto_update': {'40cd750bba9870f18aada2478b24840a': {'schedule': False, 'args': []}}}, 'version': 2}]},
        {'fn': 'hist_upgrade', 'args': ['450', 36000]},
        {'fn': 'cron_has_hook', 'args': ['wp_maybe_auto_update']},
        # upgrade_380
        {'fn': 'update_option', 'args': ['active_plugins', ['mp6/mp6.php', 'other/other.php']]},
        {'fn': 'hist_upgrade', 'args': ['380', 26000]},
        {'fn': 'get_option', 'args': ['active_plugins']},
        # upgrade_400
        {'fn': 'sql', 'args': ["DELETE FROM {prefix}options WHERE option_name = 'WPLANG'"]},
        {'fn': 'hist_upgrade', 'args': ['400', 29000]},
        {'fn': 'get_option', 'args': ['WPLANG']},
        # upgrade_430_fix_comments & upgrade_430
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}comments (comment_post_ID, comment_author, comment_date, comment_date_gmt, comment_content, comment_approved) VALUES (1, 'a', '2016-01-01 00:00:00', '2016-01-01 00:00:00', CONCAT(REPEAT('x', 65525), '<>'), '1')"]},
        {'fn': 'hist_upgrade', 'args': ['430_fix_comments', 32000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}comments WHERE LENGTH(comment_content) >= 65525"]},
        {'fn': 'update_option', 'args': ['cron', {'version': 2}]},
        {'fn': 'hist_upgrade', 'args': ['430', 32800]},
        {'fn': 'get_option', 'args': ['finished_splitting_shared_terms']},
        {'fn': 'cron_has_hook', 'args': ['wp_split_shared_term_batch']},
        # upgrade_440
        {'fn': 'update_option', 'args': ['{prefix}user_roles', {'administrator': {'name': 'Administrator', 'capabilities': {'read': True, 'add_users': True}}, 'editor': {'name': 'Editor', 'capabilities': {'read': True}}}]},
        {'fn': 'hist_upgrade', 'args': ['440', 34000]},
        {'fn': 'get_option', 'args': ['{prefix}user_roles']},
        # upgrade_460
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (1, '_post_restored_from', '123')"]},
        {'fn': 'hist_seed_uninstall_obj', 'args': []},
        {'fn': 'hist_upgrade', 'args': ['460', 37000]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}postmeta WHERE meta_key = '_post_restored_from'"]},
        {'fn': 'get_option', 'args': ['uninstall_plugins']},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def update_misc_payload(abspath):
    setup = [
        'CREATE TEMPORARY TABLE {prefix}um_options LIKE {prefix}options',
        'INSERT INTO {prefix}um_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}um_options RENAME TO {prefix}options',
    ]
    calls = [
        # WP_Upgrader::init
        {'fn': 'upg_init', 'args': []},
        # wp_get_update_data: logged out (0 counts) vs admin (plugins/themes/core/translations) + filter
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'set_site_transient', 'args': ['update_plugins', {'response': {'a/a.php': {}, 'b/b.php': {}}}]},
        {'fn': 'set_site_transient', 'args': ['update_themes', {'response': {'twentytwentyfive': {}}}]},
        {'fn': 'set_site_transient', 'args': ['update_core', {'updates': [{'response': 'upgrade', 'current': '7.2.0', 'locale': 'en_US'}], 'translations': [{'type': 'core', 'language': 'es_ES'}]}]},
        {'fn': 'wp_get_update_data', 'args': ['none']},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'wp_get_update_data', 'args': ['none']},
        {'fn': 'wp_get_update_data', 'args': ['append_title']},
        # singular plugin count + plural themes count + latest core
        {'fn': 'set_site_transient', 'args': ['update_plugins', {'response': {'a/a.php': {}}}]},
        {'fn': 'set_site_transient', 'args': ['update_themes', {'response': {'t1': {}, 't2': {}}}]},
        {'fn': 'set_site_transient', 'args': ['update_core', {'updates': [{'response': 'latest', 'current': '7.1.4', 'locale': 'en_US'}], 'translations': []}]},
        {'fn': 'wp_get_update_data', 'args': ['none']},
        # wp_clean_update_cache
        {'fn': 'wp_clean_update_cache', 'args': []},
        # wp_schedule_update_checks
        {'fn': 'update_option', 'args': ['cron', {'version': 2}]},
        {'fn': 'wp_schedule_update_checks', 'args': []},
        {'fn': 'cron_has_hook', 'args': ['wp_version_check']},
        {'fn': 'cron_has_hook', 'args': ['wp_update_plugins']},
        {'fn': 'cron_has_hook', 'args': ['wp_update_themes']},
        # _maybe_update_themes fresh cache
        {'fn': 'maybe_update_themes_fresh', 'args': []},
        # WP_Automatic_Updater::should_update across disabled/plugin/theme/translation/core/filters/compat
        {'fn': 'au_should_update', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': True}, 'disabled']},
        {'fn': 'au_should_update', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': True}, 'default']},
        {'fn': 'au_should_update', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': True, 'disable_autoupdate': True}, 'default']},
        {'fn': 'au_should_update', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': True, 'requires_php': '99.0'}, 'default']},
        {'fn': 'au_should_update', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': False}, 'default']},
        {'fn': 'update_option', 'args': ['auto_update_plugins', ['a/a.php']]},
        {'fn': 'au_should_update', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': False}, 'default']},
        {'fn': 'au_should_update', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': False}, 'force_false']},
        {'fn': 'au_should_update', 'args': ['theme', {'theme': 'twentytwentyfive', 'autoupdate': False}, 'force_true']},
        {'fn': 'au_should_update', 'args': ['translation', {'language': 'es_ES', 'autoupdate': True}, 'default']},
        {'fn': 'au_should_update', 'args': ['core', {'current': '7.1.5', 'php_version': '7.2.24', 'mysql_version': '5.5.5'}, 'allow_core']},
        {'fn': 'au_should_update', 'args': ['core', {'current': '7.1.5', 'php_version': '99.0', 'mysql_version': '5.5.5'}, 'allow_core']},
        {'fn': 'au_should_update', 'args': ['core', {'current': '7.1.5', 'php_version': '7.2.24', 'mysql_version': '99.0'}, 'allow_core']},
        # WP_Automatic_Updater::update (skipped because disabled by default)
        {'fn': 'au_update_skipped', 'args': ['plugin', {'plugin': 'a/a.php', 'autoupdate': True}]},
        # WP_Automatic_Updater::run (disabled + locked bailouts) & wp_maybe_auto_update
        {'fn': 'au_run_bail', 'args': ['disabled']},
        {'fn': 'upg_create_lock', 'args': ['auto_updater', 3600]},
        {'fn': 'au_run_bail', 'args': ['locked']},
        {'fn': 'upg_release_lock', 'args': ['auto_updater']},
        {'fn': 'wp_maybe_auto_update_disabled', 'args': []},
        # find_core_auto_update: empty, non-autoupdate, picks highest autoupdate version, disabled
        {'fn': 'set_site_transient', 'args': ['update_core', None]},
        {'fn': 'find_core_auto_update', 'args': ['enable_minor']},
        {
            'fn': 'set_update_core_transient',
            'args': [
                [
                    {'response': 'upgrade', 'current': '7.1.9', 'locale': 'en_US', 'php_version': '7.2.24', 'mysql_version': '5.5.5'},
                    {'response': 'autoupdate', 'current': '7.1.5', 'locale': 'en_US', 'php_version': '7.2.24', 'mysql_version': '5.5.5'},
                    {'response': 'autoupdate', 'current': '7.1.6', 'locale': 'en_US', 'php_version': '7.2.24', 'mysql_version': '5.5.5'},
                ]
            ],
        },
        {'fn': 'find_core_auto_update', 'args': ['enable_minor']},
        {'fn': 'find_core_auto_update', 'args': ['disabled']},
    ]
    return {'abspath': abspath, 'setup': setup, 'calls': calls, 'teardown': []}


def theme_admin_payload():
    setup = [
        'CREATE TEMPORARY TABLE {prefix}ta_options LIKE {prefix}options',
        'INSERT INTO {prefix}ta_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}ta_options RENAME TO {prefix}options',
    ]
    calls = [
        # _get_template_edit_filename
        {'fn': 'theme_edit_filename', 'args': ['/var/www/wp-content/themes/twentytwentyfive/style.css', '/var/www/wp-content/themes/twentytwentyfive']},
        {'fn': 'theme_edit_filename', 'args': ['/var/www/wp-content/themes/twentytwentyfive/templates/index.html', '/var/www/wp-content/themes/twentytwentyfive']},
        # get_theme_feature_list (offline hardcoded, cached transient, and via themes_api filter)
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'theme_feature_list', 'args': [False, 'none']},
        {'fn': 'theme_feature_list', 'args': [True, 'none']},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'set_site_transient', 'args': ['wporg_theme_feature_list', None]},
        {'fn': 'theme_feature_list', 'args': [True, 'override_api']},
        {'fn': 'theme_feature_list', 'args': [True, 'none']},
        # themes_api + themes_api_args / themes_api / themes_api_result hooks
        {'fn': 'themes_api_filtered', 'args': ['query_themes', {'search': 'block'}]},
        {'fn': 'themes_api_filtered', 'args': ['theme_information', {'slug': 'twentytwentyfive', 'per_page': 10}]},
        # is_theme_paused, wp_get_theme_error, paused_themes_notice
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'theme_paused_ops', 'args': [None, 'twentytwentyfive', 'index.php']},
        {'fn': 'theme_paused_ops', 'args': [{'twentytwentyfive': {'type': 1, 'message': 'Fatal'}}, 'twentytwentyfive', 'index.php']},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'theme_paused_ops', 'args': [{'twentytwentyfive': {'type': 1, 'message': 'Fatal'}}, 'twentytwentyfive', 'index.php']},
        {'fn': 'theme_paused_ops', 'args': [{'twentytwentyfive': {'type': 1, 'message': 'Fatal'}}, 'twentytwentyfive', 'themes.php']},
        {'fn': 'theme_paused_ops', 'args': [{'other-theme': {'type': 1, 'message': 'Err'}}, 'other-theme', 'index.php']},
        {'fn': 'theme_paused_ops', 'args': [{}, 'twentytwentyfive', 'index.php']},
        # get_theme_update_available & theme_update_available (note: PHP caches static $themes_update once authorized!)
        {'fn': 'set_site_transient', 'args': ['update_themes', {'response': {'twentytwentyfive': {'url': 'https://example.org/theme', 'new_version': '9.9', 'package': ''}}}]},
        {'fn': 'set_current_user', 'args': [0]},
        {'fn': 'theme_update_avail', 'args': ['twentytwentyfive']},
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'theme_update_avail', 'args': ['twentytwentyfive']},
        {'fn': 'theme_update_avail', 'args': ['twentytwentyfour']},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': []}


def user_admin_payload():
    setup = [
        "DELETE FROM {prefix}posts WHERE ID IN (90021, 90022, 90023, 90024)",
        "DELETE FROM {prefix}links WHERE link_id IN (90031, 90032)",
        "DELETE FROM {prefix}usermeta WHERE user_id IN (90011, 90012)",
        "DELETE FROM {prefix}users WHERE ID IN (90011, 90012)",
        "DELETE FROM {prefix}usermeta WHERE user_id = 1 AND meta_key IN ('default_password_nag', '{prefix}user-settings')",
        # Insert 2 drafts for user 1
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90021, 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Draft Alpha', '', 'draft', 'open', 'open', '', 'draft-alpha', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90022, 1, '2026-01-02 00:00:00', '2026-01-02 00:00:00', '', 'Draft Beta', '', 'draft', 'open', 'open', '', 'draft-beta', '', '', '2026-01-02 00:00:00', '2026-01-02 00:00:00', '', 0, '', 0, 'post', '', 0)",
        # Insert 2 test users for revoke/delete
        "INSERT INTO {prefix}users (ID, user_login, user_pass, user_nicename, user_email, user_url, user_registered, user_activation_key, user_status, display_name) VALUES (90011, 'wprs_del_1', 'hash1', 'wprs-del-1', 'del1@example.org', '', '2026-01-01 00:00:00', '', 0, 'Del One')",
        "INSERT INTO {prefix}users (ID, user_login, user_pass, user_nicename, user_email, user_url, user_registered, user_activation_key, user_status, display_name) VALUES (90012, 'wprs_del_2', 'hash2', 'wprs-del-2', 'del2@example.org', '', '2026-01-01 00:00:00', '', 0, 'Del Two')",
        "INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (90011, '{prefix}capabilities', 'a:1:{s:10:\"subscriber\";b:1;}')",
        "INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (90011, '{prefix}user_level', '0')",
        # Trashed post + link owned by 90011; post + link owned by 90012
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90023, 90011, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Del Post', '', 'trash', 'open', 'open', '', 'del-post', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90024, 90012, '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 'Reassign Post', '', 'publish', 'open', 'open', '', 'reassign-post', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}links (link_id, link_url, link_name, link_image, link_target, link_description, link_visible, link_owner, link_rating, link_updated, link_rel, link_notes, link_rss) VALUES (90031, 'https://example.org/1', 'Link 1', '', '', '', 'Y', 90011, 0, '2026-01-01 00:00:00', '', '', '')",
        "INSERT INTO {prefix}links (link_id, link_url, link_name, link_image, link_target, link_description, link_visible, link_owner, link_rating, link_updated, link_rel, link_notes, link_rss) VALUES (90032, 'https://example.org/2', 'Link 2', '', '', '', 'Y', 90012, 0, '2026-01-01 00:00:00', '', '', '')",
    ]
    calls = [
        # editable_roles + get_editable_roles
        {'fn': 'user_editable_roles', 'args': [False]},
        {'fn': 'user_editable_roles', 'args': [True]},
        # get_user_to_edit
        {'fn': 'user_get_to_edit', 'args': [1]},
        {'fn': 'user_get_to_edit', 'args': [999999]},
        # get_users_drafts + hook
        {'fn': 'user_get_drafts', 'args': [1, False]},
        {'fn': 'user_get_drafts', 'args': [1, True]},
        # use_ssl_preference
        {'fn': 'user_use_ssl_pref', 'args': ['1']},
        {'fn': 'user_use_ssl_pref', 'args': ['0']},
        {'fn': 'user_use_ssl_pref', 'args': ['']},
        # admin_created_user_email
        {'fn': 'user_admin_created_email', 'args': ['editor']},
        {'fn': 'user_admin_created_email', 'args': ['subscriber']},
        # default_password_nag & default_password_nag_edit_user
        {'fn': 'user_default_password_nag', 'args': [1, 'index.php']},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (1, 'default_password_nag', '1')"]},
        {'fn': 'sql', 'args': ["INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (1, '{prefix}user-settings', 'default_password_nag=show&editor=tinymce')"]},
        {'fn': 'user_default_password_nag', 'args': [1, 'index.php']},
        {'fn': 'user_default_password_nag', 'args': [1, 'profile.php']},
        {'fn': 'user_default_password_nag_edit', 'args': [1, 'different_old_pass_hash']},
        {'fn': 'user_default_password_nag', 'args': [1, 'index.php']},
        # authorize application hooks
        {'fn': 'user_authorize_app', 'args': [{'success_url': 'https://app.example.org/cb', 'app_id': '123e4567-e89b-12d3-a456-426614174000'}, False]},
        {'fn': 'user_authorize_app', 'args': [{'success_url': 'http://127.0.0.1/cb'}, False]},
        {'fn': 'user_authorize_app', 'args': [{'success_url': 'http://example.org/cb', 'app_id': 'not-a-uuid'}, False]},
        {'fn': 'user_authorize_app', 'args': [{'success_url': 'myapp://host/cb'}, False]},
        {'fn': 'user_authorize_app', 'args': [{'success_url': 'myapp://host/cb'}, True]},
        # add_user + edit_user hooks (errors + success)
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'user_add_user', 'args': [{'user_login': '', 'email': 'bad', 'pass1': 'abc', 'pass2': 'def'}]},
        {'fn': 'user_add_user', 'args': [{'user_login': 'wprs_probe_new', 'email': 'probe_new@example.org', 'pass1': 'Secret123!', 'pass2': 'Secret123!', 'role': 'subscriber'}]},
        {'fn': 'user_add_user', 'args': [{'user_login': 'wprs_probe_new2', 'email': 'probe_new2@example.org', 'pass1': 'Secret123!', 'pass2': 'Secret123!', 'send_user_notification': '1'}]},
        # wp_revoke_user
        {'fn': 'user_revoke', 'args': [90011]},
        # wp_delete_user (invalid, missing, delete-with-posts, reassign)
        {'fn': 'user_delete', 'args': ['notanumber', None]},
        {'fn': 'user_delete', 'args': [999999, None]},
        {'fn': 'user_delete', 'args': [90011, None]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}posts WHERE ID = 90023"]},
        {'fn': 'sql_scalar', 'args': ["SELECT COUNT(*) FROM {prefix}links WHERE link_id = 90031"]},
        {'fn': 'user_delete', 'args': [90012, 1]},
        {'fn': 'sql_scalar', 'args': ["SELECT post_author FROM {prefix}posts WHERE ID = 90024"]},
        {'fn': 'sql_scalar', 'args': ["SELECT link_owner FROM {prefix}links WHERE link_id = 90032"]},
    ]
    teardown = [
        "DELETE FROM {prefix}posts WHERE ID IN (90021, 90022, 90023, 90024)",
        "DELETE FROM {prefix}links WHERE link_id IN (90031, 90032)",
        "DELETE FROM {prefix}usermeta WHERE user_id IN (90011, 90012)",
        "DELETE FROM {prefix}users WHERE ID IN (90011, 90012)",
        "DELETE FROM {prefix}usermeta WHERE user_id = 1 AND meta_key IN ('default_password_nag', '{prefix}user-settings')",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def plugin_admin_payload(wp_root):
    p1_code = "<?php\n/*\nPlugin Name: Wprs Probe One\nVersion: 1.0.0\nRequires at least: 6.0\n*/\n"
    p2_code = "<?php\n/*\nPlugin Name: Wprs Probe Two\nVersion: 2.0.0\n*/\n"
    p_incompat = "<?php\n/*\nPlugin Name: Wprs Future Plugin\nVersion: 1.0\nRequires at least: 99.0\n*/\n"
    mu_code = "<?php\n/*\nPlugin Name: Wprs MU Probe\nVersion: 1.0\n*/\n"
    dropin_code = "<?php\n/*\nPlugin Name: Wprs Dropin Probe\nVersion: 1.0\n*/\n"
    reset_options = "DELETE FROM {prefix}options WHERE option_name IN ('wp_force_deactivated_plugins', 'uninstall_plugins')"
    calls = [
        # WordPress has already loaded its autoloaded options. Use the SQL
        # probe so the reset also invalidates the option cache on both sides.
        {'fn': 'sql', 'args': [reset_options]},
        # Create clean plugin fixtures
        {'fn': 'plugin_write_fixture', 'args': ['plugins/wprs-probe-one/wprs-probe-one.php', p1_code, wp_root]},
        {'fn': 'plugin_write_fixture', 'args': ['plugins/wprs-probe-one/extra.php', '<?php // extra', wp_root]},
        {'fn': 'plugin_write_fixture', 'args': ['plugins/wprs-probe-one/skipme/ignored.php', '<?php // skip', wp_root]},
        {'fn': 'plugin_write_fixture', 'args': ['plugins/wprs-probe-two.php', p2_code, wp_root]},
        {'fn': 'plugin_write_fixture', 'args': ['plugins/wprs-future.php', p_incompat, wp_root]},
        {'fn': 'plugin_write_fixture', 'args': ['mu-plugins/wprs-mu-probe.php', mu_code, wp_root]},
        {'fn': 'plugin_write_fixture', 'args': ['maintenance.php', dropin_code, wp_root]},
        # get_plugins, get_plugin_files (+ plugin_files_exclusions hook), get_mu_plugins, get_dropins
        {'fn': 'plugin_get_plugins', 'args': [wp_root, '']},
        {'fn': 'plugin_get_files', 'args': [wp_root, 'wprs-probe-one/wprs-probe-one.php', False]},
        {'fn': 'plugin_get_files', 'args': [wp_root, 'wprs-probe-one/wprs-probe-one.php', True]},
        {'fn': 'plugin_get_mu_and_dropins', 'args': [wp_root]},
        # validate_plugin_requirements (+ hook)
        {'fn': 'plugin_validate_reqs', 'args': [wp_root, 'wprs-probe-one/wprs-probe-one.php', False]},
        {'fn': 'plugin_validate_reqs', 'args': [wp_root, 'wprs-probe-one/wprs-probe-one.php', True]},
        {'fn': 'plugin_validate_reqs', 'args': [wp_root, 'wprs-future.php', False]},
        # Full lifecycle: activate_plugin, activate_plugins, validate_active_plugins, deactivate_plugins,
        # is_uninstallable_plugin, uninstall_plugin, delete_plugins, wp_clean_plugins_cache + all 7 hooks
        {'fn': 'plugin_lifecycle', 'args': [wp_root, 'wprs-probe-one/wprs-probe-one.php', 'wprs-probe-two.php']},
        # paused_plugins_notice, resume_plugin, deactivated_plugins_notice, wp_add_privacy_policy_content
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'set_option', 'args': ['wp_force_deactivated_plugins', {'old/old.php': {'plugin_name': 'Old Plugin', 'version_deactivated': '1.0', 'version_compatible': '2.0'}}]},
        {'fn': 'plugin_notices_and_resume', 'args': ['index.php', {'bad-plugin': {'type': 1, 'message': 'Fatal'}}, 'ProbeOne']},
        {'fn': 'plugin_notices_and_resume', 'args': ['plugins.php', {'bad-plugin': {'type': 1, 'message': 'Fatal'}}, 'ProbeTwo']},
        # Cleanup remaining fixtures
        {'fn': 'plugin_remove_fixture', 'args': ['plugins/wprs-future.php', wp_root]},
        {'fn': 'plugin_remove_fixture', 'args': ['mu-plugins/wprs-mu-probe.php', wp_root]},
        {'fn': 'plugin_remove_fixture', 'args': ['maintenance.php', wp_root]},
    ]
    return {'setup': [], 'calls': calls, 'teardown': [reset_options]}


def noop_pointers_skins_payload(probe_file):
    calls = [
        {'fn': 'noop_all', 'args': [probe_file, probe_file + '.nonexistent']},
        {'fn': 'internal_pointers_all', 'args': ['', '#wpadminbar', {'content': '<h3>Hi</h3>'}]},
        {'fn': 'internal_pointers_all', 'args': ['wp_test_ptr', '#wpadminbar', {'content': '<h3>Hello</h3><p>World</p>', 'position': {'edge': 'top', 'align': 'center'}}]},
        {'fn': 'skin_complete_actions_hooks', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def site_health_auto_updates_payload(abspath):
    setup = [
        "DELETE FROM {prefix}options WHERE option_name = 'auto_core_update_failed'",
    ]
    calls = [
        # Default state, offline checksums failure
        {'fn': 'site_health_auto_updates', 'args': [abspath, False, False, False, False]},
        # With filters enabled + fixture checksums + critical failed update
        {'fn': 'set_option', 'args': ['auto_core_update_failed', {'critical': True, 'error_code': 'copy_failed'}]},
        {'fn': 'site_health_auto_updates', 'args': [abspath, True, True, True, True]},
        # Non-critical failed update (no retry)
        {'fn': 'set_option', 'args': ['auto_core_update_failed', {'critical': False, 'retry': False, 'error_code': 'disk_full'}]},
        {'fn': 'site_health_auto_updates', 'args': [abspath, False, False, False, True]},
    ]
    teardown = [
        "DELETE FROM {prefix}options WHERE option_name = 'auto_core_update_failed'",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def importer_update_core_payload(wp_root):
    setup = [
        "DELETE FROM {prefix}postmeta WHERE meta_key = 'blogger_42_permalink'",
        "DELETE FROM {prefix}comments WHERE comment_ID IN (90101, 90102)",
        "DELETE FROM {prefix}options WHERE option_name = 'wp_force_deactivated_plugins'",
        "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (1, 'blogger_42_permalink', 'https://old.example/p1')",
        "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (2, 'blogger_42_permalink', 'https://old.example/p2')",
        "INSERT INTO {prefix}comments (comment_ID, comment_post_ID, comment_author, comment_author_email, comment_author_url, comment_author_IP, comment_date, comment_date_gmt, comment_content, comment_karma, comment_approved, comment_agent, comment_type, comment_parent, user_id) VALUES (90101, 1, 'Alice', 'a@example.org', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', 'Hi', 0, '1', '42-555', 'comment', 0, 0)",
        "INSERT INTO {prefix}comments (comment_ID, comment_post_ID, comment_author, comment_author_email, comment_author_url, comment_author_IP, comment_date, comment_date_gmt, comment_content, comment_karma, comment_approved, comment_agent, comment_type, comment_parent, user_id) VALUES (90102, 1, 'Bob', 'b@example.org', '', '', '2026-01-01 00:00:00', '2026-01-01 00:00:00', 'Yo', 0, '1', '99-777', 'comment', 0, 0)",
    ]
    calls = [
        {'fn': 'importer_all', 'args': []},
        {'fn': 'update_core_helpers', 'args': [wp_root]},
    ]
    teardown = [
        "DELETE FROM {prefix}postmeta WHERE meta_key = 'blogger_42_permalink'",
        "DELETE FROM {prefix}comments WHERE comment_ID IN (90101, 90102)",
        "DELETE FROM {prefix}options WHERE option_name = 'wp_force_deactivated_plugins'",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def misc_admin_payload():
    setup = [
        "DELETE FROM {prefix}options WHERE option_name = 'recently_edited'",
        "DELETE FROM {prefix}usermeta WHERE user_id = 1 AND meta_key IN ('edit_post_per_page', 'custom_items_per_page')",
    ]
    calls = [
        {'fn': 'misc_admin_all', 'args': []},
    ]
    teardown = [
        "DELETE FROM {prefix}options WHERE option_name = 'recently_edited'",
        "DELETE FROM {prefix}usermeta WHERE user_id = 1 AND meta_key IN ('edit_post_per_page', 'custom_items_per_page')",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def plugin_install_payload(wp_root):
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'plugin_install_all', 'args': [wp_root]},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def menu_debug_data_payload(wp_root):
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'menu_and_debug_data', 'args': [wp_root]},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def template_admin_payload(wp_root):
    setup = [
        "DELETE FROM {prefix}postmeta WHERE meta_key IN ('probe_tpl_a', 'probe_tpl_b')",
        "DELETE FROM {prefix}posts WHERE ID = 90201",
        "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (1, 'probe_tpl_b', 'vb'), (1, 'probe_tpl_a', 'va')",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90201, 1, '2026-01-02 03:04:05', '2026-01-02 03:04:05', '', 'Child & Page', '', 'publish', 'closed', 'closed', '', 'child-page', '', '', '2026-01-02 03:04:05', '2026-01-02 03:04:05', '', 2, '', 1, 'page', '', 0)",
    ]
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'template_admin_all', 'args': [wp_root]},
    ]
    teardown = [
        "DELETE FROM {prefix}postmeta WHERE meta_key IN ('probe_tpl_a', 'probe_tpl_b')",
        "DELETE FROM {prefix}posts WHERE ID = 90201",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def screen_health_hooks_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'screen_health_hooks_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def admin_extras_payload():
    setup = [
        "DELETE FROM {prefix}posts WHERE ID IN (90301, 90302, 90303)",
        "DELETE FROM {prefix}postmeta WHERE post_id IN (90301, 90302, 90303) OR meta_key = 'wprs_exp_pm'",
        "DELETE FROM {prefix}commentmeta WHERE meta_key = 'wprs_exp_cm'",
        "DELETE FROM {prefix}termmeta WHERE meta_key = 'wprs_exp_tm'",
        "DELETE FROM {prefix}usermeta WHERE user_id = 1 AND meta_key IN ('comment_shortcuts', '{prefix}comment_shortcuts')",
        "INSERT INTO {prefix}postmeta (post_id, meta_key, meta_value) VALUES (1, 'wprs_exp_pm', 'pmv')",
        "INSERT INTO {prefix}commentmeta (comment_id, meta_key, meta_value) VALUES (1, 'wprs_exp_cm', 'cmv')",
        "INSERT INTO {prefix}termmeta (term_id, meta_key, meta_value) VALUES (1, 'wprs_exp_tm', 'tmv')",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90301, 1, '2026-01-02 03:04:05', '2026-01-02 03:04:05', '', 'Import Att', '', 'private', 'closed', 'closed', '', 'import-att', '', '', '2026-01-02 03:04:05', '2026-01-02 03:04:05', '', 0, '', 0, 'attachment', 'text/plain', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90302, 1, '2026-01-02 03:04:05', '2026-01-02 03:04:05', 'Old body', 'Rev Title', '', 'inherit', 'closed', 'closed', '', '1-revision-v1', '', '', '2026-01-02 03:04:05', '2026-01-02 03:04:05', '', 1, '', 0, 'revision', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90303, 1, '2026-01-03 03:04:05', '2026-01-03 03:04:05', 'New body', 'Rev Title', '', 'inherit', 'closed', 'closed', '', '1-revision-v2', '', '', '2026-01-03 03:04:05', '2026-01-03 03:04:05', '', 1, '', 0, 'revision', '', 0)",
        "INSERT INTO {prefix}usermeta (user_id, meta_key, meta_value) VALUES (1, 'comment_shortcuts', 'true')",
    ]
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'admin_extras_all', 'args': []},
    ]
    teardown = [
        "DELETE FROM {prefix}posts WHERE ID IN (90301, 90302, 90303)",
        "DELETE FROM {prefix}postmeta WHERE post_id IN (90301, 90302, 90303) OR meta_key = 'wprs_exp_pm'",
        "DELETE FROM {prefix}commentmeta WHERE meta_key = 'wprs_exp_cm'",
        "DELETE FROM {prefix}termmeta WHERE meta_key = 'wprs_exp_tm'",
        "DELETE FROM {prefix}usermeta WHERE user_id = 1 AND meta_key IN ('comment_shortcuts', '{prefix}comment_shortcuts')",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def community_credits_payload():
    setup = [
        "DELETE FROM {prefix}options WHERE option_name IN ('_site_transient_wordpress_credits_en_US', '_site_transient_timeout_wordpress_credits_en_US', '_site_transient_available_translations', '_site_transient_timeout_available_translations')",
        "DELETE FROM {prefix}options WHERE option_name LIKE '_site_transient_community-events-%' OR option_name LIKE '_site_transient_timeout_community-events-%'",
    ]
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'community_credits_all', 'args': []},
    ]
    teardown = [
        "DELETE FROM {prefix}options WHERE option_name IN ('_site_transient_wordpress_credits_en_US', '_site_transient_timeout_wordpress_credits_en_US', '_site_transient_available_translations', '_site_transient_timeout_available_translations')",
        "DELETE FROM {prefix}options WHERE option_name LIKE '_site_transient_community-events-%' OR option_name LIKE '_site_transient_timeout_community-events-%'",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def meta_boxes_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'meta_boxes_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def dashboard_api_payload():
    setup = [
        "DELETE FROM {prefix}posts WHERE ID IN (90401, 90402, 90403, 90404)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90401, 1, '2026-01-01 10:00:00', '2026-01-01 10:00:00', 'one two three four five six seven eight nine ten eleven twelve', 'Draft One', '', 'draft', 'open', 'open', '', '', '', '', '2026-01-01 10:00:00', '2026-01-01 10:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90402, 1, '2026-01-02 10:00:00', '2026-01-02 10:00:00', 'Short draft two', 'Draft Two', '', 'draft', 'open', 'open', '', '', '', '', '2026-01-02 10:00:00', '2026-01-02 10:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90403, 1, '2026-01-03 10:00:00', '2026-01-03 10:00:00', '', '', '', 'draft', 'open', 'open', '', '', '', '', '2026-01-03 10:00:00', '2026-01-03 10:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90404, 1, '2026-01-04 10:00:00', '2026-01-04 10:00:00', 'Fourth draft body', 'Draft Four', '', 'draft', 'open', 'open', '', '', '', '', '2026-01-04 10:00:00', '2026-01-04 10:00:00', '', 0, '', 0, 'post', '', 0)",
        "DELETE FROM {prefix}options WHERE option_name IN ('dashboard_widget_options', '_transient_dash_v2_test')",
    ]
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'dashboard_api_all', 'args': []},
    ]
    teardown = [
        "DELETE FROM {prefix}posts WHERE ID IN (90401, 90402, 90403, 90404) OR post_status = 'auto-draft'",
        "DELETE FROM {prefix}options WHERE option_name = 'dashboard_widget_options' OR option_name LIKE '_transient_dash_v2_%' OR option_name LIKE '_transient_timeout_dash_v2_%'",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def post_admin_payload():
    setup = [
        "DELETE FROM {prefix}posts WHERE ID IN (90501, 90502, 90503) OR post_parent = 90501 OR post_title LIKE 'Wprs Written%'",
        "DELETE FROM {prefix}postmeta WHERE meta_id = 90551 OR post_id IN (90501, 90502, 90503) OR meta_key = 'wprs_rev_meta'",
        "DELETE FROM {prefix}users WHERE ID = 90599",
        "INSERT INTO {prefix}users (ID, user_login, user_pass, user_nicename, user_email, user_url, user_registered, user_activation_key, user_status, display_name) VALUES (90599, 'wprs_locker', 'x', 'wprs-locker', 'locker@example.test', '', '2026-01-01 00:00:00', '', 0, 'Locker User')",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90501, 1, '2026-02-01 12:00:00', '2026-02-01 12:00:00', 'Body A', 'Wprs Post A', '', 'publish', 'open', 'open', '', 'wprs-post-a', '', '', '2026-02-01 12:00:00', '2026-02-01 12:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90502, 1, '2026-02-02 12:00:00', '2026-02-02 12:00:00', 'Draft B', 'Wprs Draft B', '', 'draft', 'open', 'open', '', '', '', '', '2026-02-02 12:00:00', '2026-02-02 12:00:00', '', 0, '', 0, 'post', '', 0)",
        "INSERT INTO {prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count) VALUES (90503, 1, '2026-02-02 12:00:00', '2026-02-02 12:00:00', '', 'Wprs Img', '', 'inherit', 'open', 'closed', '', 'wprs-img', '', '', '2026-02-02 12:00:00', '2026-02-02 12:00:00', '', 90501, '', 0, 'attachment', 'image/png', 0)",
        "INSERT INTO {prefix}postmeta (meta_id, post_id, meta_key, meta_value) VALUES (90551, 90501, 'wprs_pm_key', 'orig_val')",
    ]
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'post_admin_all', 'args': []},
    ]
    teardown = [
        "DELETE FROM {prefix}posts WHERE ID IN (90501, 90502, 90503) OR post_parent = 90501 OR post_title LIKE 'Wprs Written%' OR post_status = 'auto-draft'",
        "DELETE FROM {prefix}postmeta WHERE meta_id = 90551 OR post_id >= 90501 OR meta_key IN ('wprs_pm_key', 'wprs_pm_key2', 'wprs_rev_meta')",
        "DELETE FROM {prefix}users WHERE ID = 90599",
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def plugins_list_table_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'plugins_list_table_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def comments_users_list_tables_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'comments_users_list_tables_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def plugin_install_and_upgrader_payload(abspath, scratch_dir):
    import shutil
    import zipfile
    scratch = scratch_dir
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True, exist_ok=True)
    # Build stored (ZIP_STORED) plugin & language-pack & core test zips locally.
    plug_zip = scratch / 'wprs-probe-plug.zip'
    with zipfile.ZipFile(plug_zip, 'w', compression=zipfile.ZIP_STORED) as zf:
        zf.writestr(
            'wprs-probe-plug/wprs-probe-plug.php',
            '<?php\n/*\nPlugin Name: WPRS Probe Plug\nVersion: 1.0.0\n*/\n',
        )
    lang_zip = scratch / 'wprs-lp-de_DE.zip'
    with zipfile.ZipFile(lang_zip, 'w', compression=zipfile.ZIP_STORED) as zf:
        zf.writestr('wprs-lp-de_DE.po', 'msgid ""\nmsgstr ""\n')
        zf.writestr('wprs-lp-de_DE.mo', 'MO_BYTES')
    core_zip = scratch / 'wprs-core-empty.zip'
    with zipfile.ZipFile(core_zip, 'w', compression=zipfile.ZIP_STORED) as zf:
        zf.writestr('wordpress/readme.txt', 'hello')
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'plugin_install_and_upgrader_all', 'args': [abspath, str(scratch)]},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def ajax_and_misc_payload(abspath, scratch_dir):
    import shutil
    scratch = scratch_dir
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True, exist_ok=True)
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'ajax_and_misc_all', 'args': [abspath, str(scratch)]},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def upgrade_schema_extra_payload(abspath, scratch_dir):
    import shutil
    scratch = scratch_dir
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True, exist_ok=True)
    setup = [
        'CREATE TEMPORARY TABLE {prefix}use_opt LIKE {prefix}options',
        'INSERT INTO {prefix}use_opt SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}use_opt RENAME TO {prefix}options',
        'CREATE TEMPORARY TABLE {prefix}use_posts LIKE {prefix}posts',
        'INSERT INTO {prefix}use_posts SELECT * FROM {prefix}posts',
        'ALTER TABLE {prefix}use_posts RENAME TO {prefix}posts',
        'CREATE TEMPORARY TABLE {prefix}use_comments LIKE {prefix}comments',
        'INSERT INTO {prefix}use_comments SELECT * FROM {prefix}comments',
        'ALTER TABLE {prefix}use_comments RENAME TO {prefix}comments',
        'CREATE TEMPORARY TABLE {prefix}use_links LIKE {prefix}links',
        'INSERT INTO {prefix}use_links SELECT * FROM {prefix}links',
        'ALTER TABLE {prefix}use_links RENAME TO {prefix}links',
        'CREATE TEMPORARY TABLE {prefix}use_users LIKE {prefix}users',
        'INSERT INTO {prefix}use_users SELECT * FROM {prefix}users',
        'ALTER TABLE {prefix}use_users RENAME TO {prefix}users',
        'CREATE TEMPORARY TABLE {prefix}use_um LIKE {prefix}usermeta',
        'INSERT INTO {prefix}use_um SELECT * FROM {prefix}usermeta',
        'ALTER TABLE {prefix}use_um RENAME TO {prefix}usermeta',
        'CREATE TEMPORARY TABLE {prefix}use_terms LIKE {prefix}terms',
        'INSERT INTO {prefix}use_terms SELECT * FROM {prefix}terms',
        'ALTER TABLE {prefix}use_terms RENAME TO {prefix}terms',
        'CREATE TEMPORARY TABLE {prefix}use_tt LIKE {prefix}term_taxonomy',
        'INSERT INTO {prefix}use_tt SELECT * FROM {prefix}term_taxonomy',
        'ALTER TABLE {prefix}use_tt RENAME TO {prefix}term_taxonomy',
        'CREATE TEMPORARY TABLE {prefix}use_tr LIKE {prefix}term_relationships',
        'INSERT INTO {prefix}use_tr SELECT * FROM {prefix}term_relationships',
        'ALTER TABLE {prefix}use_tr RENAME TO {prefix}term_relationships',
        'DROP TABLE IF EXISTS {prefix}blogs',
        'DROP TABLE IF EXISTS {prefix}blogmeta',
        'DROP TABLE IF EXISTS {prefix}registration_log',
        'DROP TABLE IF EXISTS {prefix}site',
        'DROP TABLE IF EXISTS {prefix}sitemeta',
        'DROP TABLE IF EXISTS {prefix}signups',
    ]
    teardown = [
        'DROP TABLE IF EXISTS {prefix}blogs',
        'DROP TABLE IF EXISTS {prefix}blogmeta',
        'DROP TABLE IF EXISTS {prefix}registration_log',
        'DROP TABLE IF EXISTS {prefix}site',
        'DROP TABLE IF EXISTS {prefix}sitemeta',
        'DROP TABLE IF EXISTS {prefix}signups',
    ]
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'upgrade_schema_extra_all', 'args': [abspath, str(scratch)]},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': teardown}


def deprecated_admin_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'deprecated_admin_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def ms_admin_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'ms_admin_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def ms_list_tables_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'ms_list_tables_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def error_protection_payload(abspath):
    setup = [
        'CREATE TEMPORARY TABLE {prefix}upg_tmp_options LIKE {prefix}options',
        'INSERT INTO {prefix}upg_tmp_options SELECT * FROM {prefix}options',
        'ALTER TABLE {prefix}upg_tmp_options RENAME TO {prefix}options',
    ]
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'error_protection_all', 'args': [abspath]},
    ]
    return {'setup': setup, 'calls': calls, 'teardown': []}


def admin_bar_payload():
    calls = [
        {'fn': 'set_current_user', 'args': [1]},
        {'fn': 'admin_bar_all', 'args': []},
    ]
    return {'setup': [], 'calls': calls, 'teardown': []}


def cases(native, root, local, binary, config, selected, fetch):
    out = []
    out.extend(run_suite('upgrade-api:helpers', native, root, local, binary, config, selected, helpers_payload()))
    out.extend(run_suite('upgrade-api:dbdelta', native, root, local, binary, config, selected, dbdelta_payload()))
    out.extend(run_suite('upgrade-api:pipeline', native, root, local, binary, config, selected, pipeline_payload()))
    out.extend(run_suite('upgrade-api:update-api', native, root, local, binary, config, selected, update_api_payload()))
    out.extend(run_suite('upgrade-api:auto-updater', native, root, local, binary, config, selected, auto_updater_payload(str(local / 'wordpress') + '/')))
    out.extend(run_suite('upgrade-api:upgrader', native, root, local, binary, config, selected, upgrader_payload(str(root / 'harness/php/upgrade-api-check.php'))))
    out.extend(run_suite('upgrade-api:upgrader-subclasses', native, root, local, binary, config, selected, upgrader_subclasses_payload(local / 'upg_pkg_probe', str(local / 'wordpress') + '/')))
    out.extend(run_suite('upgrade-api:historical', native, root, local, binary, config, selected, historical_payload()))
    out.extend(run_suite('upgrade-api:update-misc', native, root, local, binary, config, selected, update_misc_payload(str(local / 'wordpress') + '/')))
    out.extend(run_suite('upgrade-api:theme-admin', native, root, local, binary, config, selected, theme_admin_payload()))
    out.extend(run_suite('upgrade-api:user-admin', native, root, local, binary, config, selected, user_admin_payload()))
    out.extend(run_suite('upgrade-api:plugin-admin', native, root, local, binary, config, selected, plugin_admin_payload(str(local / 'wordpress'))))
    out.extend(run_suite('upgrade-api:noop-pointers-skins', native, root, local, binary, config, selected, noop_pointers_skins_payload(str(root / 'harness/php/upgrade-api-check.php'))))
    out.extend(run_suite('upgrade-api:site-health-auto-updates', native, root, local, binary, config, selected, site_health_auto_updates_payload(str(local / 'wordpress') + '/')))
    out.extend(run_suite('upgrade-api:importer-update-core', native, root, local, binary, config, selected, importer_update_core_payload(str(local / 'wordpress'))))
    out.extend(run_suite('upgrade-api:misc-admin', native, root, local, binary, config, selected, misc_admin_payload()))
    out.extend(run_suite('upgrade-api:plugin-install', native, root, local, binary, config, selected, plugin_install_payload(str(local / 'wordpress'))))
    out.extend(run_suite('upgrade-api:menu-debug-data', native, root, local, binary, config, selected, menu_debug_data_payload(str(local / 'wordpress'))))
    out.extend(run_suite('upgrade-api:template-admin', native, root, local, binary, config, selected, template_admin_payload(str(local / 'wordpress'))))
    out.extend(run_suite('upgrade-api:screen-health-hooks', native, root, local, binary, config, selected, screen_health_hooks_payload()))
    out.extend(run_suite('upgrade-api:admin-extras', native, root, local, binary, config, selected, admin_extras_payload()))
    out.extend(run_suite('upgrade-api:community-credits', native, root, local, binary, config, selected, community_credits_payload()))
    out.extend(run_suite('upgrade-api:meta-boxes', native, root, local, binary, config, selected, meta_boxes_payload()))
    out.extend(run_suite('upgrade-api:dashboard-api', native, root, local, binary, config, selected, dashboard_api_payload()))
    out.extend(run_suite('upgrade-api:post-admin', native, root, local, binary, config, selected, post_admin_payload()))
    out.extend(run_suite('upgrade-api:plugins-list-table', native, root, local, binary, config, selected, plugins_list_table_payload()))
    out.extend(run_suite('upgrade-api:comments-users-list-tables', native, root, local, binary, config, selected, comments_users_list_tables_payload()))
    out.extend(run_suite('upgrade-api:plugin-install-and-upgrader', native, root, local, binary, config, selected, plugin_install_and_upgrader_payload(str(local / 'wordpress'), local / 'upg_rt_probe')))
    out.extend(run_suite('upgrade-api:ajax-and-misc', native, root, local, binary, config, selected, ajax_and_misc_payload(str(local / 'wordpress'), local / 'ajax_misc_probe')))
    out.extend(run_suite('upgrade-api:upgrade-schema-extra', native, root, local, binary, config, selected, upgrade_schema_extra_payload(str(local / 'wordpress'), local / 'upg_schema_extra_probe')))
    out.extend(run_suite('upgrade-api:deprecated-admin', native, root, local, binary, config, selected, deprecated_admin_payload()))
    out.extend(run_suite('upgrade-api:ms-admin', native, root, local, binary, config, selected, ms_admin_payload()))
    out.extend(run_suite('upgrade-api:ms-list-tables', native, root, local, binary, config, selected, ms_list_tables_payload()))
    out.extend(run_suite('upgrade-api:error-protection', native, root, local, binary, config, selected, error_protection_payload(str(local / 'wordpress'))))
    out.extend(run_suite('upgrade-api:admin-bar', native, root, local, binary, config, selected, admin_bar_payload()))
    return out
