<?php
// Differential oracle for wp-admin/includes/upgrade.php helpers.
// Invoked via `wp eval-file harness/php/upgrade-api-check.php <input.json>`.

require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/upgrade.php';

function wprs_upg_transport($v) {
    return wprs_url_transport($v);
}

global $wpdb, $wp_current_db_version;

$input_path = $args[0];
$input = json_decode(file_get_contents($input_path), true);
$prefix = $wpdb->prefix;

foreach ($input['setup'] ?? [] as $raw) {
    if (strpos($raw, '-- rust:') === 0) continue;
    $raw = preg_replace('/^-- (php|both):/', '', $raw);
    $sql = str_replace('{prefix}', $prefix, $raw);
    $wpdb->query($sql);
}

$results = [];
try {
    foreach ($input['calls'] ?? [] as $call) {
        $fn = $call['fn'];
        $cargs = $call['args'] ?? [];
        switch ($fn) {
            case 'deslash':
                $val = deslash($cargs[0] ?? '');
                break;
            case 'translate_level_to_role':
                $val = translate_level_to_role($cargs[0] ?? null);
                break;
            case '__get_option':
                $val = __get_option($cargs[0] ?? '');
                break;
            case 'wp_should_upgrade_global_tables':
                $mode = $cargs[0] ?? 'default';
                $observed = [];
                $cb = null;
                if ($mode === 'observe_true') {
                    $cb = function ($cur) use (&$observed) {
                        $observed[] = (bool) $cur;
                        return $cur;
                    };
                    add_filter('wp_should_upgrade_global_tables', $cb, 10, 1);
                } elseif ($mode === 'force_false') {
                    $cb = function ($cur) use (&$observed) {
                        $observed[] = (bool) $cur;
                        return false;
                    };
                    add_filter('wp_should_upgrade_global_tables', $cb, 10, 1);
                }
                $res = (bool) wp_should_upgrade_global_tables();
                if ($cb !== null) {
                    remove_filter('wp_should_upgrade_global_tables', $cb, 10);
                }
                $val = ['result' => $res, 'observed' => $observed];
                break;
            case 'maybe_create_table':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $ddl = str_replace('{prefix}', $prefix, $cargs[1] ?? '');
                $val = (bool) maybe_create_table($tbl, $ddl);
                break;
            case 'maybe_add_column':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $col = $cargs[1] ?? '';
                $ddl = str_replace('{prefix}', $prefix, $cargs[2] ?? '');
                $val = (bool) maybe_add_column($tbl, $col, $ddl);
                break;
            case 'add_clean_index':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $idx = $cargs[1] ?? '';
                $val = (bool) add_clean_index($tbl, $idx);
                break;
            case 'drop_index':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $idx = $cargs[1] ?? '';
                $val = (bool) drop_index($tbl, $idx);
                break;
            case 'show_index_names':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $rows = $wpdb->get_results("SHOW INDEX FROM `$tbl`");
                $names = [];
                foreach ($rows as $row) {
                    if (!in_array($row->Key_name, $names, true)) {
                        $names[] = $row->Key_name;
                    }
                }
                sort($names);
                $val = $names;
                break;
            case 'maybe_convert_table_to_utf8mb4':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $val = (bool) maybe_convert_table_to_utf8mb4($tbl);
                break;
            case 'table_charset':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $row = $wpdb->get_row("SHOW TABLE STATUS LIKE '$tbl'");
                $parts = explode('_', $row ? (string) $row->Collation : '');
                $val = strtolower($parts[0]);
                break;
            case 'maybe_disable_link_manager':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                maybe_disable_link_manager();
                $val = get_option('link_manager_enabled');
                break;
            case 'maybe_disable_automattic_widgets':
                maybe_disable_automattic_widgets();
                $val = __get_option('active_plugins');
                break;
            case 'update_option':
                update_option($cargs[0] ?? '', $cargs[1] ?? null);
                $val = true;
                break;
            case 'get_alloptions_110_keys':
                $all = get_alloptions_110();
                $out = [];
                foreach ($cargs as $k) {
                    $out[$k] = property_exists($all, $k) ? $all->{$k} : null;
                }
                $val = $out;
                break;
            case 'wp_check_mysql_version':
                wp_check_mysql_version();
                $val = true;
                break;
            case 'sql':
                $sql = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $wpdb->query($sql);
                $val = true;
                break;
            default:
                fwrite(STDERR, "unknown upgrade-api-check call: $fn\n");
                exit(1);
        }
        $results[] = wprs_upg_transport($val);
    }
} finally {
    foreach ($input['teardown'] ?? [] as $raw) {
        $sql = str_replace('{prefix}', $prefix, $raw);
        $wpdb->query($sql);
    }
}

echo json_encode($results) . "\n";
