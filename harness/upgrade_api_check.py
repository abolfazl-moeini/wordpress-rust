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


def cases(native, root, local, binary, config, selected, fetch):
    return run_suite('upgrade-api:helpers', native, root, local, binary, config, selected, helpers_payload())
