<?php
// Differential oracle for wp-admin/includes/upgrade.php helpers.
// Invoked via `wp eval-file harness/php/upgrade-api-check.php <input.json>`.

require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-admin/includes/file.php';
require_once ABSPATH . 'wp-admin/includes/bookmark.php';
require_once ABSPATH . 'wp-admin/includes/plugin.php';
require_once ABSPATH . 'wp-admin/includes/theme.php';
require_once ABSPATH . 'wp-admin/includes/user.php';
require_once ABSPATH . 'wp-admin/includes/upgrade.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader.php';
require_once ABSPATH . 'wp-admin/includes/class-wp-automatic-updater.php';

class Wprs_Test_Upgrader extends WP_Upgrader {
    public function call_flatten(array $nested, string $path = ''): array {
        return $this->flatten_dirlist($nested, $path);
    }
    public function call_schedule_cleanup(): void {
        $this->schedule_temp_backup_cleanup();
    }
}

class Wprs_Test_Automatic_Updater extends WP_Automatic_Updater {
    public function set_results(array $results): void {
        $this->update_results = $results;
    }
    public function call_send_core_notif($item) {
        return $this->send_core_update_notification_email($item);
    }
    public function call_after_core($update_result): void {
        $this->after_core_update($update_result);
    }
    public function call_send_email(string $type, $core_update, $result = null): void {
        $this->send_email($type, $core_update, $result);
    }
    public function call_after_plugin_theme(array $results): void {
        $this->after_plugin_theme_update($results);
    }
    public function call_send_debug(): void {
        $this->send_debug_email();
    }
    public function call_has_fatal_error(): bool {
        return $this->has_fatal_error();
    }
}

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
                $opt = str_replace('{prefix}', $prefix, (string) ($cargs[0] ?? ''));
                update_option($opt, $cargs[1] ?? null);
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
            case 'dbDelta':
                $queries = $cargs[0] ?? '';
                if (is_string($queries)) {
                    $queries = str_replace('{prefix}', $prefix, $queries);
                } elseif (is_array($queries)) {
                    $queries = array_map(
                        static fn($q) => is_string($q) ? str_replace('{prefix}', $prefix, $q) : $q,
                        $queries
                    );
                }
                $execute = isset($cargs[1]) ? (bool) $cargs[1] : true;
                $hook_mode = $cargs[2] ?? 'none';
                $observed = [];
                $callbacks = [];
                $add_hook = function (string $tag, callable $fn) use (&$callbacks) {
                    add_filter($tag, $fn, 10, 1);
                    $callbacks[] = [$tag, $fn];
                };
                if ($hook_mode === 'observe_all') {
                    foreach (['dbdelta_queries', 'dbdelta_create_queries', 'dbdelta_insert_queries'] as $tag) {
                        $add_hook($tag, function ($arr) use (&$observed, $tag) {
                            $observed[$tag] = is_array($arr) ? count($arr) : -1;
                            return $arr;
                        });
                    }
                } elseif ($hook_mode === 'filter_insert') {
                    $add_hook('dbdelta_insert_queries', function ($arr) use (&$observed) {
                        $observed['before'] = count($arr);
                        return [];
                    });
                } elseif ($hook_mode === 'filter_create_drop') {
                    $add_hook('dbdelta_create_queries', function ($arr) use (&$observed) {
                        $observed['keys'] = array_keys($arr);
                        return [];
                    });
                } elseif ($hook_mode === 'no_global') {
                    $add_hook('wp_should_upgrade_global_tables', function ($cur) use (&$observed) {
                        $observed[] = (bool) $cur;
                        return false;
                    });
                }
                $res = dbDelta($queries, $execute);
                foreach ($callbacks as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                if ($hook_mode === 'none') {
                    $val = $res;
                } else {
                    $val = ['result' => $res, 'observed' => $observed];
                }
                break;
            case 'make_db_current':
                $tables = $cargs[0] ?? 'all';
                ob_start();
                make_db_current($tables);
                $val = ob_get_clean();
                break;
            case 'make_db_current_silent':
                $tables = $cargs[0] ?? 'all';
                make_db_current_silent($tables);
                $val = true;
                break;
            case 'describe_table':
                $tbl = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $rows = $wpdb->get_results("DESCRIBE `$tbl`", ARRAY_A);
                $out = [];
                foreach ($rows ?: [] as $r) {
                    $out[] = [
                        'Field' => $r['Field'],
                        'Type' => $r['Type'],
                        'Default' => $r['Default'],
                    ];
                }
                $val = $out;
                break;
            case 'select_scalar':
                $sql = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $val = $wpdb->get_var($sql);
                break;
            case 'get_option':
                $opt = str_replace('{prefix}', $prefix, (string) ($cargs[0] ?? ''));
                $val = get_option($opt, $cargs[1] ?? false);
                break;
            case 'get_option_autoload':
                $opt = $cargs[0] ?? '';
                $val = $wpdb->get_var($wpdb->prepare("SELECT autoload FROM $wpdb->options WHERE option_name = %s", $opt));
                break;
            case 'set_transient':
                $val = (bool) set_transient($cargs[0] ?? '', $cargs[1] ?? '', (int) ($cargs[2] ?? 0));
                break;
            case 'get_transient':
                $val = get_transient($cargs[0] ?? '');
                break;
            case 'set_current_user':
                wp_set_current_user((int) ($cargs[0] ?? 0));
                $val = (int) get_current_user_id();
                break;
            case 'pre_schema_upgrade':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                pre_schema_upgrade();
                $val = true;
                break;
            case 'upgrade_420':
                upgrade_420();
                $val = true;
                break;
            case 'upgrade_431':
                upgrade_431();
                $val = true;
                break;
            case 'upgrade_500':
                upgrade_500();
                $val = true;
                break;
            case 'upgrade_510':
                upgrade_510();
                $val = true;
                break;
            case 'upgrade_530':
                upgrade_530();
                $val = true;
                break;
            case 'upgrade_550':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_550();
                $val = true;
                break;
            case 'upgrade_560':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_560();
                $val = true;
                break;
            case 'upgrade_590':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_590();
                $val = true;
                break;
            case 'upgrade_600':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_600();
                $val = true;
                break;
            case 'upgrade_630':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_630();
                $val = true;
                break;
            case 'upgrade_640':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_640();
                $val = true;
                break;
            case 'upgrade_650':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_650();
                $val = true;
                break;
            case 'upgrade_670':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_670();
                $val = true;
                break;
            case 'upgrade_682':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_682();
                $val = true;
                break;
            case 'upgrade_700':
                $wp_current_db_version = (int) ($cargs[0] ?? 0);
                upgrade_700();
                $val = true;
                break;
            case 'upgrade_all':
                upgrade_all();
                $val = true;
                break;
            case 'wp_upgrade':
                $observed = [];
                $cb = function ($new_ver, $old_ver) use (&$observed) {
                    $observed[] = [(int) $new_ver, (int) $old_ver];
                };
                add_action('wp_upgrade', $cb, 10, 2);
                wp_upgrade();
                remove_action('wp_upgrade', $cb, 10);
                $val = ['observed' => $observed];
                break;
            case 'wp_new_blog_notification':
                $title = (string) ($cargs[0] ?? '');
                $url = (string) ($cargs[1] ?? '');
                $uid = (int) ($cargs[2] ?? 1);
                $pw = (string) ($cargs[3] ?? '');
                $captured = [];
                $email_cb = function ($email, $user, $btitle, $burl, $bpw) use (&$captured) {
                    $captured['hook_args'] = [
                        'orig_subject' => $email['subject'],
                        'user_id' => (int) $user->ID,
                        'title' => $btitle,
                        'url' => $burl,
                        'password' => $bpw,
                    ];
                    $email['subject'] = 'Filtered: ' . $email['subject'];
                    return $email;
                };
                $mail_cb = function ($null, $atts) use (&$captured) {
                    $captured['sent'] = [
                        'to' => $atts['to'],
                        'subject' => $atts['subject'],
                        'message' => $atts['message'],
                        'headers' => $atts['headers'],
                    ];
                    return true;
                };
                add_filter('wp_installed_email', $email_cb, 10, 5);
                add_filter('pre_wp_mail', $mail_cb, 10, 2);
                wp_new_blog_notification($title, $url, $uid, $pw);
                remove_filter('wp_installed_email', $email_cb, 10);
                remove_filter('pre_wp_mail', $mail_cb, 10);
                $val = $captured;
                break;
            case 'cron_has_hook':
                $hook = (string) ($cargs[0] ?? '');
                $crons = _get_cron_array();
                $found = false;
                if (is_array($crons)) {
                    foreach ($crons as $ts => $hooks) {
                        if (is_array($hooks) && isset($hooks[$hook])) {
                            $found = true;
                            break;
                        }
                    }
                }
                $val = $found;
                break;
            case 'set_update_core_transient':
                $updates_raw = $cargs[0] ?? null;
                if ($updates_raw === null) {
                    delete_site_transient('update_core');
                } else {
                    $obj = new stdClass();
                    $obj->updates = array_map(static fn($u) => (object) $u, $updates_raw);
                    set_site_transient('update_core', $obj);
                }
                $val = true;
                break;
            case 'set_update_plugins_transient':
                $resp_raw = $cargs[0] ?? null;
                if ($resp_raw === null) {
                    delete_site_transient('update_plugins');
                } else {
                    $obj = new stdClass();
                    $obj->response = [];
                    foreach ($resp_raw as $k => $v) {
                        $obj->response[$k] = (object) $v;
                    }
                    set_site_transient('update_plugins', $obj);
                }
                $val = true;
                break;
            case 'set_update_themes_transient':
                $resp_raw = $cargs[0] ?? null;
                if ($resp_raw === null) {
                    delete_site_transient('update_themes');
                } else {
                    $obj = new stdClass();
                    $obj->response = $resp_raw;
                    set_site_transient('update_themes', $obj);
                }
                $val = true;
                break;
            case 'get_core_updates':
                $opts = is_array($cargs[0] ?? null) ? $cargs[0] : [];
                $res = get_core_updates($opts);
                $val = is_array($res) ? array_map(static fn($u) => (array) $u, $res) : $res;
                break;
            case 'get_preferred_from_update_core':
                $res = get_preferred_from_update_core();
                $val = is_object($res) ? (array) $res : $res;
                break;
            case 'dismiss_core_update':
                $u = (object) ($cargs[0] ?? []);
                $val = (bool) dismiss_core_update($u);
                break;
            case 'undismiss_core_update':
                $val = (bool) undismiss_core_update((string) ($cargs[0] ?? ''), (string) ($cargs[1] ?? ''));
                break;
            case 'find_core_update':
                $res = find_core_update((string) ($cargs[0] ?? ''), (string) ($cargs[1] ?? ''));
                $val = is_object($res) ? (array) $res : $res;
                break;
            case 'core_update_footer':
                $val = core_update_footer();
                break;
            case 'update_nag':
                global $pagenow;
                $old_pagenow = $pagenow;
                $pagenow = (string) ($cargs[0] ?? 'index.php');
                ob_start();
                $ret = update_nag();
                $html = ob_get_clean();
                $pagenow = $old_pagenow;
                $val = ['ret' => $ret, 'html' => $html];
                break;
            case 'update_right_now_message':
                $filter_mode = (string) ($cargs[0] ?? 'none');
                $cb = null;
                if ($filter_mode === 'custom') {
                    $cb = static fn($t) => 'Custom WP %1$s / %2$s';
                    add_filter('update_right_now_text', $cb, 10, 1);
                }
                ob_start();
                update_right_now_message();
                $html = ob_get_clean();
                if ($cb !== null) {
                    remove_filter('update_right_now_text', $cb, 10);
                }
                $val = $html;
                break;
            case 'get_plugin_updates':
                $res = get_plugin_updates();
                $out = [];
                foreach ($res as $k => $obj) {
                    $arr = (array) $obj;
                    if (isset($arr['update']) && is_object($arr['update'])) {
                        $arr['update'] = (array) $arr['update'];
                    }
                    $out[$k] = $arr;
                }
                $val = $out;
                break;
            case 'get_theme_updates':
                $res = get_theme_updates();
                $out = [];
                foreach ($res as $slug => $theme_obj) {
                    $out[$slug] = $theme_obj->update ?? null;
                }
                $val = $out;
                break;
            case 'wp_plugin_update_rows':
                $current_trans = get_site_transient('update_plugins');
                $keys = (isset($current_trans->response) && is_array($current_trans->response)) ? array_keys($current_trans->response) : [];
                foreach ($keys as $f) {
                    remove_action("after_plugin_row_{$f}", 'wp_plugin_update_row', 10);
                }
                wp_plugin_update_rows();
                $registered = [];
                foreach ($keys as $f) {
                    if (has_action("after_plugin_row_{$f}", 'wp_plugin_update_row') !== false) {
                        $registered[] = "after_plugin_row_{$f}";
                        remove_action("after_plugin_row_{$f}", 'wp_plugin_update_row', 10);
                    }
                }
                $val = $registered;
                break;
            case 'wp_theme_update_rows':
                $current_trans = get_site_transient('update_themes');
                $keys = (isset($current_trans->response) && is_array($current_trans->response)) ? array_keys($current_trans->response) : [];
                foreach ($keys as $t) {
                    remove_action("after_theme_row_{$t}", 'wp_theme_update_row', 10);
                }
                wp_theme_update_rows();
                $registered = [];
                foreach ($keys as $t) {
                    if (has_action("after_theme_row_{$t}", 'wp_theme_update_row') !== false) {
                        $registered[] = "after_theme_row_{$t}";
                        remove_action("after_theme_row_{$t}", 'wp_theme_update_row', 10);
                    }
                }
                $val = $registered;
                break;
            case 'maintenance_nag':
                $had = isset($GLOBALS['upgrading']);
                $prev = $GLOBALS['upgrading'] ?? null;
                if (!empty($cargs[0])) {
                    $GLOBALS['upgrading'] = time();
                } else {
                    unset($GLOBALS['upgrading']);
                }
                ob_start();
                $ret = maintenance_nag();
                $html = ob_get_clean();
                if ($had) {
                    $GLOBALS['upgrading'] = $prev;
                } else {
                    unset($GLOBALS['upgrading']);
                }
                $val = ['ret' => $ret, 'html' => $html];
                break;
            case 'wp_print_admin_notice_templates':
                ob_start();
                wp_print_admin_notice_templates();
                $val = ob_get_clean();
                break;
            case 'wp_print_update_row_templates':
                ob_start();
                wp_print_update_row_templates();
                $val = ob_get_clean();
                break;
            case 'wp_recovery_mode_nag':
                ob_start();
                wp_recovery_mode_nag();
                $val = ob_get_clean();
                break;
            case 'wp_is_file_mod_allowed':
                $context = (string) ($cargs[0] ?? 'automatic_updater');
                $mode = (string) ($cargs[1] ?? 'none');
                $cb = null;
                if ($mode === 'deny') {
                    $cb = static fn($allowed, $ctx) => false;
                    add_filter('file_mod_allowed', $cb, 10, 2);
                }
                $res = (bool) wp_is_file_mod_allowed($context);
                if ($cb !== null) {
                    remove_filter('file_mod_allowed', $cb, 10);
                }
                $val = $res;
                break;
            case 'wp_is_auto_update_enabled_for_type':
                $kind = (string) ($cargs[0] ?? 'plugin');
                $mode = (string) ($cargs[1] ?? 'none');
                $cbs = [];
                if ($mode === 'enable_updater') {
                    $cb = static fn() => false;
                    add_filter('automatic_updater_disabled', $cb, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb];
                } elseif ($mode === 'disable_updater') {
                    $cb = static fn() => true;
                    add_filter('automatic_updater_disabled', $cb, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb];
                } elseif ($mode === 'disable_plugin') {
                    $cb1 = static fn() => false;
                    add_filter('automatic_updater_disabled', $cb1, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb1];
                    $cb2 = static fn() => false;
                    add_filter('plugins_auto_update_enabled', $cb2, 10, 1);
                    $cbs[] = ['plugins_auto_update_enabled', $cb2];
                } elseif ($mode === 'disable_theme') {
                    $cb1 = static fn() => false;
                    add_filter('automatic_updater_disabled', $cb1, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb1];
                    $cb2 = static fn() => false;
                    add_filter('themes_auto_update_enabled', $cb2, 10, 1);
                    $cbs[] = ['themes_auto_update_enabled', $cb2];
                }
                $res = (bool) wp_is_auto_update_enabled_for_type($kind);
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = $res;
                break;
            case 'wp_is_auto_update_forced_for_item':
                $kind = (string) ($cargs[0] ?? 'plugin');
                $upd = $cargs[1] ?? null;
                $item = (object) ($cargs[2] ?? []);
                $mode = (string) ($cargs[3] ?? 'none');
                $cb = null;
                if ($mode === 'force_true') {
                    $cb = static fn($u, $it) => true;
                    add_filter("auto_update_{$kind}", $cb, 10, 2);
                } elseif ($mode === 'force_false') {
                    $cb = static fn($u, $it) => false;
                    add_filter("auto_update_{$kind}", $cb, 10, 2);
                }
                $res = wp_is_auto_update_forced_for_item($kind, $upd, $item);
                if ($cb !== null) {
                    remove_filter("auto_update_{$kind}", $cb, 10);
                }
                $val = $res;
                break;
            case 'au_is_allowed_dir':
                $au = new Wprs_Test_Automatic_Updater();
                $val = (bool) $au->is_allowed_dir($cargs[0] ?? '');
                break;
            case 'au_is_vcs_checkout':
                $au = new Wprs_Test_Automatic_Updater();
                $context = (string) ($cargs[0] ?? '/tmp');
                $mode = (string) ($cargs[1] ?? 'none');
                $had_mu = remove_filter('automatic_updates_is_vcs_checkout', '__return_false', 10);
                $cb = null;
                if ($mode === 'force_false') {
                    $cb = static fn() => false;
                    add_filter('automatic_updates_is_vcs_checkout', $cb, 10, 2);
                } elseif ($mode === 'force_true') {
                    $cb = static fn() => true;
                    add_filter('automatic_updates_is_vcs_checkout', $cb, 10, 2);
                }
                $res = (bool) $au->is_vcs_checkout($context);
                if ($cb !== null) {
                    remove_filter('automatic_updates_is_vcs_checkout', $cb, 10);
                }
                if ($had_mu) {
                    add_filter('automatic_updates_is_vcs_checkout', '__return_false', 10);
                }
                $val = $res;
                break;
            case 'au_has_fatal_error':
                $au = new Wprs_Test_Automatic_Updater();
                $val = $au->call_has_fatal_error();
                break;
            case 'au_send_core_notif':
                $au = new Wprs_Test_Automatic_Updater();
                $item = (object) ($cargs[0] ?? []);
                $mode = (string) ($cargs[1] ?? 'none');
                $sent = [];
                $cbs = [];
                $mail_cb = function ($null, $atts) use (&$sent) {
                    $sent[] = [
                        'to' => $atts['to'],
                        'subject' => $atts['subject'],
                        'message' => $atts['message'],
                    ];
                    return true;
                };
                add_filter('pre_wp_mail', $mail_cb, 10, 2);
                $cbs[] = ['pre_wp_mail', $mail_cb];
                if ($mode === 'force_true') {
                    $cb = static fn() => true;
                    add_filter('send_core_update_notification_email', $cb, 10, 2);
                    $cbs[] = ['send_core_update_notification_email', $cb];
                } elseif ($mode === 'force_false') {
                    $cb = static fn() => false;
                    add_filter('send_core_update_notification_email', $cb, 10, 2);
                    $cbs[] = ['send_core_update_notification_email', $cb];
                }
                $ret = (bool) $au->call_send_core_notif($item);
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = ['ret' => $ret, 'sent' => $sent];
                break;
            case 'au_after_core_update':
                $au = new Wprs_Test_Automatic_Updater();
                $item = (object) ($cargs[0] ?? []);
                $err_spec = $cargs[1] ?? null;
                $mode = (string) ($cargs[2] ?? 'none');
                $res_obj = new stdClass();
                $res_obj->item = $item;
                $res_obj->result = $err_spec === null
                    ? '7.2.0'
                    : new WP_Error($err_spec['code'], $err_spec['message'] ?? '', $err_spec['data'] ?? '');
                $sent = [];
                $cbs = [];
                $mail_cb = function ($null, $atts) use (&$sent) {
                    $sent[] = [
                        'to' => $atts['to'],
                        'subject' => $atts['subject'],
                        'message' => $atts['message'],
                    ];
                    return true;
                };
                add_filter('pre_wp_mail', $mail_cb, 10, 2);
                $cbs[] = ['pre_wp_mail', $mail_cb];
                if ($mode === 'block_send') {
                    $cb = static fn() => false;
                    add_filter('auto_core_update_send_email', $cb, 10, 4);
                    $cbs[] = ['auto_core_update_send_email', $cb];
                } elseif ($mode === 'tag_subject') {
                    $cb = static function ($email) {
                        $email['subject'] = 'TAG: ' . $email['subject'];
                        return $email;
                    };
                    add_filter('auto_core_update_email', $cb, 10, 4);
                    $cbs[] = ['auto_core_update_email', $cb];
                }
                $au->call_after_core($res_obj);
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = ['sent' => $sent];
                break;
            case 'au_after_plugin_theme':
                $au = new Wprs_Test_Automatic_Updater();
                $raw = $cargs[0] ?? [];
                $mode = (string) ($cargs[1] ?? 'none');
                $results_arr = [];
                foreach (['plugin', 'theme'] as $k) {
                    if (!empty($raw[$k])) {
                        $results_arr[$k] = [];
                        foreach ($raw[$k] as $entry) {
                            $o = new stdClass();
                            $o->name = $entry['name'];
                            $o->item = (object) ($entry['item'] ?? []);
                            $o->result = !empty($entry['ok']) ? true : new WP_Error('upd_fail', 'Failed');
                            $o->messages = $entry['messages'] ?? [];
                            $results_arr[$k][] = $o;
                        }
                    }
                }
                $sent = [];
                $cbs = [];
                $mail_cb = function ($null, $atts) use (&$sent) {
                    $sent[] = [
                        'to' => $atts['to'],
                        'subject' => $atts['subject'],
                        'message' => $atts['message'],
                    ];
                    return true;
                };
                add_filter('pre_wp_mail', $mail_cb, 10, 2);
                $cbs[] = ['pre_wp_mail', $mail_cb];
                if ($mode === 'block_plugin') {
                    $cb = static fn() => false;
                    add_filter('auto_plugin_update_send_email', $cb, 10, 2);
                    $cbs[] = ['auto_plugin_update_send_email', $cb];
                } elseif ($mode === 'block_theme') {
                    $cb = static fn() => false;
                    add_filter('auto_theme_update_send_email', $cb, 10, 2);
                    $cbs[] = ['auto_theme_update_send_email', $cb];
                } elseif ($mode === 'tag_email') {
                    $cb = static function ($email) {
                        $email['subject'] = 'PT: ' . $email['subject'];
                        return $email;
                    };
                    add_filter('auto_plugin_theme_update_email', $cb, 10, 4);
                    $cbs[] = ['auto_plugin_theme_update_email', $cb];
                }
                $au->call_after_plugin_theme($results_arr);
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = ['sent' => $sent];
                break;
            case 'au_send_debug_email':
                $au = new Wprs_Test_Automatic_Updater();
                $raw = $cargs[0] ?? [];
                $mode = (string) ($cargs[1] ?? 'none');
                $results_arr = [];
                foreach (['core', 'plugin', 'theme', 'translation'] as $k) {
                    if (!empty($raw[$k])) {
                        $results_arr[$k] = [];
                        foreach ($raw[$k] as $entry) {
                            $o = new stdClass();
                            $o->name = $entry['name'];
                            $o->item = (object) ($entry['item'] ?? []);
                            $o->messages = $entry['messages'] ?? [];
                            if (!empty($entry['err'])) {
                                $o->result = new WP_Error($entry['err']['code'], $entry['err']['message'] ?? '');
                            } else {
                                $o->result = !empty($entry['ok']);
                            }
                            $results_arr[$k][] = $o;
                        }
                    }
                }
                $au->set_results($results_arr);
                $sent = [];
                $cbs = [];
                $mail_cb = function ($null, $atts) use (&$sent) {
                    $sent[] = [
                        'to' => $atts['to'],
                        'subject' => $atts['subject'],
                        'message' => $atts['message'],
                    ];
                    return true;
                };
                add_filter('pre_wp_mail', $mail_cb, 10, 2);
                $cbs[] = ['pre_wp_mail', $mail_cb];
                if ($mode === 'tag_debug') {
                    $cb = static function ($email, $failures) {
                        $email['subject'] = "DBG($failures): " . $email['subject'];
                        return $email;
                    };
                    add_filter('automatic_updates_debug_email', $cb, 10, 3);
                    $cbs[] = ['automatic_updates_debug_email', $cb];
                }
                $au->call_send_debug();
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = ['sent' => $sent];
                break;
            case 'upg_generic_strings':
                $u = new Wprs_Test_Upgrader();
                $u->generic_strings();
                $val = $u->strings;
                break;
            case 'upg_core_strings':
                $cu = new Core_Upgrader();
                $cu->upgrade_strings();
                $val = $cu->strings;
                break;
            case 'upg_create_lock':
                $name = (string) ($cargs[0] ?? 'test');
                $timeout = isset($cargs[1]) && $cargs[1] !== null ? (int) $cargs[1] : null;
                $val = (bool) WP_Upgrader::create_lock($name, $timeout);
                break;
            case 'upg_release_lock':
                $name = (string) ($cargs[0] ?? 'test');
                $val = (bool) WP_Upgrader::release_lock($name);
                break;
            case 'upg_flatten_dirlist':
                $u = new Wprs_Test_Upgrader();
                $nested = is_array($cargs[0] ?? null) ? $cargs[0] : [];
                $path = (string) ($cargs[1] ?? '');
                $val = $u->call_flatten($nested, $path);
                break;
            case 'upg_working_dir_name':
                $u = new Wprs_Test_Upgrader();
                $ref = new ReflectionMethod(WP_Upgrader::class, 'get_working_dir_name');
                $ref->setAccessible(true);
                $raw = (string) $ref->invoke($u, (string) ($cargs[0] ?? ''));
                $pos = strrpos($raw, '-');
                $pref = $pos !== false ? substr($raw, 0, $pos) : $raw;
                $suf = $pos !== false ? substr($raw, $pos + 1) : '';
                $val = ['prefix' => $pref, 'suffix_len' => strlen($suf), 'alnum' => ctype_alnum($suf)];
                break;
            case 'upg_download_package':
                $u = new Wprs_Test_Upgrader();
                $u->generic_strings();
                $pkg = (string) ($cargs[0] ?? '');
                $mode = (string) ($cargs[1] ?? 'none');
                $cb = null;
                if ($mode === 'pre_string') {
                    $cb = static fn($reply, $p) => '/shortcircuit/' . basename($p);
                    add_filter('upgrader_pre_download', $cb, 10, 4);
                }
                $res = $u->download_package($pkg, false, []);
                if ($cb !== null) {
                    remove_filter('upgrader_pre_download', $cb, 10);
                }
                if (is_wp_error($res)) {
                    $val = ['error_code' => $res->get_error_code(), 'error_message' => $res->get_error_message()];
                } else {
                    $val = $res;
                }
                break;
            case 'upg_schedule_temp_backup_cleanup':
                $u = new Wprs_Test_Upgrader();
                $u->call_schedule_cleanup();
                $val = true;
                break;
            case 'core_should_update_to_version':
                $offered = (string) ($cargs[0] ?? '');
                $mode = (string) ($cargs[1] ?? 'none');
                $cbs = [];
                if ($mode === 'allow_minor') {
                    $cb = static fn() => true;
                    add_filter('allow_minor_auto_core_updates', $cb, 10, 1);
                    $cbs[] = ['allow_minor_auto_core_updates', $cb];
                } elseif ($mode === 'block_minor') {
                    $cb = static fn() => false;
                    add_filter('allow_minor_auto_core_updates', $cb, 10, 1);
                    $cbs[] = ['allow_minor_auto_core_updates', $cb];
                } elseif ($mode === 'allow_major') {
                    $cb = static fn() => true;
                    add_filter('allow_major_auto_core_updates', $cb, 10, 1);
                    $cbs[] = ['allow_major_auto_core_updates', $cb];
                } elseif ($mode === 'block_major') {
                    $cb = static fn() => false;
                    add_filter('allow_major_auto_core_updates', $cb, 10, 1);
                    $cbs[] = ['allow_major_auto_core_updates', $cb];
                }
                $res = (bool) Core_Upgrader::should_update_to_version($offered);
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = $res;
                break;
            case 'plug_upgrade_strings':
                $u = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
                $u->upgrade_strings();
                $val = $u->strings;
                break;
            case 'plug_install_strings':
                $skin = new Automatic_Upgrader_Skin();
                if (!empty($cargs[0])) {
                    $skin->overwrite = (string) $cargs[0];
                }
                $u = new Plugin_Upgrader($skin);
                $u->install_strings();
                $val = $u->strings;
                break;
            case 'plug_check_package':
                WP_Filesystem();
                $u = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
                $u->generic_strings();
                $src = $cargs[0] === '__wp_error__'
                    ? new WP_Error('pre_err', 'pre msg')
                    : (string) ($cargs[0] ?? '');
                $res = $u->check_package($src);
                if (is_wp_error($res)) {
                    $err = ['error_code' => $res->get_error_code(), 'error_message' => $res->get_error_message()];
                    $data = $res->get_error_data();
                    if (is_string($data) && $data !== '') {
                        $err['error_data'] = $data;
                    }
                    $val = ['result' => $err, 'name' => $u->new_plugin_data['Name'] ?? '', 'version' => $u->new_plugin_data['Version'] ?? ''];
                } else {
                    $val = ['result' => $res, 'name' => $u->new_plugin_data['Name'] ?? '', 'version' => $u->new_plugin_data['Version'] ?? ''];
                }
                break;
            case 'plug_plugin_info':
                $u = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
                if (isset($cargs[0]) && is_array($cargs[0])) {
                    $u->result = $cargs[0];
                }
                $val = $u->plugin_info();
                break;
            case 'plug_deactivate_before':
                $u = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
                $u->generic_strings();
                $resp = $cargs[0] === '__wp_error__' ? new WP_Error('e', 'm') : $cargs[0];
                $pargs = is_array($cargs[1] ?? null) ? $cargs[1] : [];
                $res = $u->deactivate_plugin_before_upgrade($resp, $pargs);
                if (is_wp_error($res)) {
                    $val = ['error_code' => $res->get_error_code(), 'error_message' => $res->get_error_message()];
                } else {
                    $val = $res;
                }
                break;
            case 'plug_active_before':
            case 'plug_active_after':
                $u = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
                $resp = $cargs[0] === '__wp_error__' ? new WP_Error('e', 'm') : $cargs[0];
                $pargs = is_array($cargs[1] ?? null) ? $cargs[1] : [];
                $cb = null;
                if (!empty($cargs[2])) {
                    $cb = static fn() => true;
                    add_filter('wp_doing_cron', $cb, 10, 1);
                }
                $res = $fn === 'plug_active_before'
                    ? $u->active_before($resp, $pargs)
                    : $u->active_after($resp, $pargs);
                if ($cb !== null) {
                    remove_filter('wp_doing_cron', $cb, 10);
                }
                $val = is_wp_error($res)
                    ? ['error_code' => $res->get_error_code(), 'error_message' => $res->get_error_message()]
                    : $res;
                break;
            case 'plug_upgrade_uptodate':
                $u = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
                ob_start();
                $res = $u->upgrade((string) ($cargs[0] ?? 'missing/missing.php'));
                ob_end_clean();
                $val = $res;
                break;
            case 'theme_upgrade_strings':
                $u = new Theme_Upgrader(new Automatic_Upgrader_Skin());
                $u->upgrade_strings();
                $val = $u->strings;
                break;
            case 'theme_install_strings':
                $skin = new Automatic_Upgrader_Skin();
                if (!empty($cargs[0])) {
                    $skin->overwrite = (string) $cargs[0];
                }
                $u = new Theme_Upgrader($skin);
                $u->install_strings();
                $val = $u->strings;
                break;
            case 'theme_hide_actions':
                $u = new Theme_Upgrader(new Automatic_Upgrader_Skin());
                $val = $u->hide_activate_preview_actions(is_array($cargs[0] ?? null) ? $cargs[0] : []);
                break;
            case 'theme_check_package':
                WP_Filesystem();
                $u = new Theme_Upgrader(new Automatic_Upgrader_Skin());
                $u->generic_strings();
                $src = $cargs[0] === '__wp_error__'
                    ? new WP_Error('pre_err', 'pre msg')
                    : (string) ($cargs[0] ?? '');
                $res = $u->check_package($src);
                if (is_wp_error($res)) {
                    $err = ['error_code' => $res->get_error_code(), 'error_message' => $res->get_error_message()];
                    $data = $res->get_error_data();
                    if (is_string($data) && $data !== '') {
                        $err['error_data'] = $data;
                    }
                    $val = ['result' => $err, 'data' => $u->new_theme_data];
                } else {
                    $val = ['result' => $res, 'data' => $u->new_theme_data];
                }
                break;
            case 'theme_info':
                $u = new Theme_Upgrader(new Automatic_Upgrader_Skin());
                if (isset($cargs[1]) && is_array($cargs[1])) {
                    $u->result = $cargs[1];
                }
                $info = $u->theme_info($cargs[0] ?? null);
                if ($info === false) {
                    $val = false;
                } else {
                    $val = [
                        'name' => $info->get('Name'),
                        'stylesheet' => $info->get_stylesheet(),
                        'template' => $info->get_template(),
                        'exists' => $info->exists(),
                    ];
                }
                break;
            case 'theme_current_before':
            case 'theme_current_after':
                $u = new Theme_Upgrader(new Automatic_Upgrader_Skin());
                $resp = $cargs[0] === '__wp_error__' ? new WP_Error('e', 'm') : $cargs[0];
                $targs = is_array($cargs[1] ?? null) ? $cargs[1] : [];
                $res = $fn === 'theme_current_before'
                    ? $u->current_before($resp, $targs)
                    : $u->current_after($resp, $targs);
                $val = is_wp_error($res)
                    ? ['error_code' => $res->get_error_code(), 'error_message' => $res->get_error_message()]
                    : $res;
                break;
            case 'theme_upgrade_uptodate':
                $u = new Theme_Upgrader(new Automatic_Upgrader_Skin());
                ob_start();
                $res = $u->upgrade((string) ($cargs[0] ?? 'twentytwentyfive'));
                ob_end_clean();
                $val = $res;
                break;
            case 'lp_upgrade_strings':
                $u = new Language_Pack_Upgrader(new Automatic_Upgrader_Skin());
                $u->upgrade_strings();
                $val = $u->strings;
                break;
            case 'lp_get_name_for_update':
                $u = new Language_Pack_Upgrader(new Automatic_Upgrader_Skin());
                $upd = (object) (is_array($cargs[0] ?? null) ? $cargs[0] : []);
                $val = $u->get_name_for_update($upd);
                break;
            case 'lp_check_package':
                WP_Filesystem();
                $u = new Language_Pack_Upgrader(new Automatic_Upgrader_Skin());
                $u->generic_strings();
                $src = $cargs[0] === '__wp_error__'
                    ? new WP_Error('pre_err', 'pre msg')
                    : (string) ($cargs[0] ?? '');
                $remote = (string) ($cargs[1] ?? '');
                $res = $u->check_package($src, $remote);
                if (is_wp_error($res)) {
                    $err = ['error_code' => $res->get_error_code(), 'error_message' => $res->get_error_message()];
                    $data = $res->get_error_data();
                    if (is_string($data) && $data !== '') {
                        $err['error_data'] = $data;
                    }
                    $val = $err;
                } else {
                    $val = $res;
                }
                break;
            case 'wp_get_translation_updates':
                $list = wp_get_translation_updates();
                $val = array_map(static fn($o) => (array) $o, $list);
                break;
            case 'lp_async_upgrade':
                $mode = (string) ($cargs[0] ?? 'empty');
                $seen = [];
                $cb = static function ($update, $lang_update) use (&$seen) {
                    $seen[] = [
                        'default' => (bool) $update,
                        'type' => (string) ($lang_update->type ?? ''),
                        'language' => (string) ($lang_update->language ?? ''),
                    ];
                    return false;
                };
                add_filter('async_update_translation', $cb, 10, 2);
                ob_start();
                if ($mode === 'self') {
                    Language_Pack_Upgrader::async_upgrade(new Language_Pack_Upgrader(new Automatic_Upgrader_Skin()));
                } else {
                    Language_Pack_Upgrader::async_upgrade(false);
                }
                ob_end_clean();
                remove_filter('async_update_translation', $cb, 10);
                $val = $seen;
                break;
            case 'lp_bulk_upgrade_empty':
                $u = new Language_Pack_Upgrader(new Automatic_Upgrader_Skin());
                ob_start();
                $res = $u->bulk_upgrade([]);
                ob_end_clean();
                $val = $res;
                break;
            case 'lp_upgrade_empty':
                $u = new Language_Pack_Upgrader(new Automatic_Upgrader_Skin());
                ob_start();
                $res = $u->upgrade(false);
                ob_end_clean();
                $val = $res;
                break;
            case 'hist_populate_roles':
                $ver = (string) ($cargs[0] ?? '160');
                wp_roles()->for_site();
                switch ($ver) {
                    case '160': populate_roles_160(); break;
                    case '210': populate_roles_210(); break;
                    case '230': populate_roles_230(); break;
                    case '250': populate_roles_250(); break;
                    case '260': populate_roles_260(); break;
                    case '270': populate_roles_270(); break;
                    case '280': populate_roles_280(); break;
                    case '300': populate_roles_300(); break;
                }
                $val = get_option($prefix . 'user_roles');
                break;
            case 'hist_upgrade':
                $ver = (string) ($cargs[0] ?? '');
                $cur_db = (int) ($cargs[1] ?? 0);
                $GLOBALS['wp_current_db_version'] = $cur_db;
                wp_roles()->for_site();
                switch ($ver) {
                    case '230_options_table': upgrade_230_options_table(); break;
                    case '230_old_tables': upgrade_230_old_tables(); break;
                    case 'old_slugs': upgrade_old_slugs(); break;
                    case '250': upgrade_250(); break;
                    case '252': upgrade_252(); break;
                    case '260': upgrade_260(); break;
                    case '270': upgrade_270(); break;
                    case '280': upgrade_280(); break;
                    case '290': upgrade_290(); break;
                    case '300': upgrade_300(); break;
                    case '330': upgrade_330(); break;
                    case '340': upgrade_340(); break;
                    case '350': upgrade_350(); break;
                    case '370': upgrade_370(); break;
                    case '372': upgrade_372(); break;
                    case '380': upgrade_380(); break;
                    case '400': upgrade_400(); break;
                    case '430_fix_comments': upgrade_430_fix_comments(); break;
                    case '430': upgrade_430(); break;
                    case '440': upgrade_440(); break;
                    case '450': upgrade_450(); break;
                    case '460': upgrade_460(); break;
                }
                $val = true;
                break;
            case 'hist_seed_uninstall_obj':
                update_option('uninstall_plugins', [
                    'good/good.php' => 'good_uninstall_fn',
                    'bad/bad.php' => [new stdClass(), 'uninstall'],
                ]);
                $val = true;
                break;
            case 'sql_scalar':
                $sql = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $val = $wpdb->get_var($sql);
                break;
            case 'wp_clean_update_cache':
                wp_clean_update_cache();
                $val = [
                    'core' => get_site_transient('update_core'),
                    'plugins' => get_site_transient('update_plugins'),
                    'themes' => get_site_transient('update_themes'),
                ];
                break;
            case 'wp_get_update_data':
                $mode = (string) ($cargs[0] ?? 'none');
                $cb = null;
                if ($mode === 'append_title') {
                    $cb = static function ($data, $titles) {
                        $data['title'] = trim($data['title'] . ' [filtered:' . count($titles) . ']');
                        return $data;
                    };
                    add_filter('wp_get_update_data', $cb, 10, 2);
                }
                $val = wp_get_update_data();
                if ($cb !== null) {
                    remove_filter('wp_get_update_data', $cb, 10);
                }
                break;
            case 'wp_schedule_update_checks':
                wp_schedule_update_checks();
                $val = true;
                break;
            case 'maybe_update_themes_fresh':
                $t = new stdClass();
                $t->last_checked = time();
                set_site_transient('update_themes', $t, 3600);
                _maybe_update_themes();
                $val = true;
                break;
            case 'au_should_update':
                $kind = (string) ($cargs[0] ?? 'plugin');
                $item = (object) (is_array($cargs[1] ?? null) ? $cargs[1] : []);
                $mode = (string) ($cargs[2] ?? 'default');
                $cbs = [];
                if ($mode !== 'disabled') {
                    $cb = static fn() => false;
                    add_filter('automatic_updater_disabled', $cb, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb];
                } else {
                    $cb = static fn() => true;
                    add_filter('automatic_updater_disabled', $cb, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb];
                }
                if ($mode === 'allow_core') {
                    $cb = static fn() => true;
                    add_filter('allow_minor_auto_core_updates', $cb, 10, 1);
                    $cbs[] = ['allow_minor_auto_core_updates', $cb];
                } elseif ($mode === 'force_true') {
                    $cb = static fn() => true;
                    add_filter("auto_update_{$kind}", $cb, 10, 2);
                    $cbs[] = ["auto_update_{$kind}", $cb];
                } elseif ($mode === 'force_false') {
                    $cb = static fn() => false;
                    add_filter("auto_update_{$kind}", $cb, 10, 2);
                    $cbs[] = ["auto_update_{$kind}", $cb];
                }
                // Suppress core notification mail side-effects
                $cb_mail = static fn() => false;
                add_filter('send_core_update_notification_email', $cb_mail, 10, 2);
                $cbs[] = ['send_core_update_notification_email', $cb_mail];
                $au = new WP_Automatic_Updater();
                $val = (bool) $au->should_update($kind, $item, ABSPATH);
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                break;
            case 'au_update_skipped':
                $kind = (string) ($cargs[0] ?? 'plugin');
                $item = (object) (is_array($cargs[1] ?? null) ? $cargs[1] : []);
                $au = new WP_Automatic_Updater();
                $val = $au->update($kind, $item);
                break;
            case 'au_run_bail':
                $mode = (string) ($cargs[0] ?? 'disabled');
                $cbs = [];
                if ($mode === 'locked') {
                    $cb = static fn() => false;
                    add_filter('automatic_updater_disabled', $cb, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb];
                }
                $au = new WP_Automatic_Updater();
                $au->run();
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = true;
                break;
            case 'wp_maybe_auto_update_disabled':
                wp_maybe_auto_update();
                $val = true;
                break;
            case 'find_core_auto_update':
                $mode = (string) ($cargs[0] ?? 'enable_minor');
                $cbs = [];
                if ($mode === 'enable_minor') {
                    $cb1 = static fn() => false;
                    add_filter('automatic_updater_disabled', $cb1, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb1];
                    $cb2 = static fn() => true;
                    add_filter('allow_minor_auto_core_updates', $cb2, 10, 1);
                    $cbs[] = ['allow_minor_auto_core_updates', $cb2];
                } else {
                    $cb1 = static fn() => true;
                    add_filter('automatic_updater_disabled', $cb1, 10, 1);
                    $cbs[] = ['automatic_updater_disabled', $cb1];
                }
                $cb_mail = static fn() => false;
                add_filter('send_core_update_notification_email', $cb_mail, 10, 2);
                $cbs[] = ['send_core_update_notification_email', $cb_mail];
                $res = find_core_auto_update();
                foreach ($cbs as [$tag, $cb]) {
                    remove_filter($tag, $cb, 10);
                }
                $val = is_object($res) ? (array) $res : $res;
                break;
            case 'upg_init':
                $u = new Wprs_Test_Upgrader();
                $u->init();
                $val = $u->strings;
                break;
            case 'theme_edit_filename':
                $val = _get_template_edit_filename((string) ($cargs[0] ?? ''), (string) ($cargs[1] ?? ''));
                break;
            case 'theme_feature_list':
                $api = !empty($cargs[0]);
                $mode = (string) ($cargs[1] ?? 'none');
                $cb = null;
                if ($mode === 'override_api') {
                    $cb = static fn($res, $action, $args) => [
                        'Subject' => ['blog', 'custom-tag'],
                        'Layout' => ['one-column'],
                    ];
                    add_filter('themes_api', $cb, 10, 3);
                }
                $val = get_theme_feature_list($api);
                if ($cb !== null) {
                    remove_filter('themes_api', $cb, 10);
                }
                break;
            case 'themes_api_filtered':
                $action = (string) ($cargs[0] ?? 'query_themes');
                $a = is_array($cargs[1] ?? null) ? $cargs[1] : [];
                $cb_args = static function ($args_obj, $act) {
                    $args_obj->injected = 'yes_' . $act;
                    return $args_obj;
                };
                $cb_api = static function ($res, $act, $args_obj) {
                    return (object) [
                        'action' => $act,
                        'per_page' => $args_obj->per_page ?? null,
                        'locale' => $args_obj->locale ?? null,
                        'wp_version' => $args_obj->wp_version ?? null,
                        'injected' => $args_obj->injected ?? null,
                    ];
                };
                $cb_res = static function ($res, $act, $args_obj) {
                    $res->filtered_result = true;
                    return $res;
                };
                add_filter('themes_api_args', $cb_args, 10, 2);
                add_filter('themes_api', $cb_api, 10, 3);
                add_filter('themes_api_result', $cb_res, 10, 3);
                $res = themes_api($action, $a);
                remove_filter('themes_api_args', $cb_args, 10);
                remove_filter('themes_api', $cb_api, 10);
                remove_filter('themes_api_result', $cb_res, 10);
                $val = is_object($res) ? (array) $res : $res;
                break;
            case 'theme_paused_ops':
                $paused = $cargs[0] ?? null;
                $theme_slug = (string) ($cargs[1] ?? '');
                $pagenow_val = (string) ($cargs[2] ?? 'index.php');
                $prev_paused = $GLOBALS['_paused_themes'] ?? null;
                $had_paused = array_key_exists('_paused_themes', $GLOBALS);
                $prev_pagenow = $GLOBALS['pagenow'] ?? null;
                if ($paused === null) {
                    unset($GLOBALS['_paused_themes']);
                } else {
                    $GLOBALS['_paused_themes'] = $paused;
                }
                $GLOBALS['pagenow'] = $pagenow_val;
                ob_start();
                paused_themes_notice();
                $notice_html = ob_get_clean();
                $val = [
                    'is_paused' => is_theme_paused($theme_slug),
                    'error' => wp_get_theme_error($theme_slug),
                    'notice' => $notice_html,
                ];
                if ($had_paused) {
                    $GLOBALS['_paused_themes'] = $prev_paused;
                } else {
                    unset($GLOBALS['_paused_themes']);
                }
                $GLOBALS['pagenow'] = $prev_pagenow;
                break;
            case 'theme_update_avail':
                $slug = (string) ($cargs[0] ?? 'twentytwentyfive');
                $theme_obj = wp_get_theme($slug);
                $got = get_theme_update_available($theme_obj);
                ob_start();
                theme_update_available($theme_obj);
                $echoed = ob_get_clean();
                $val = ['get' => $got, 'echo' => $echoed];
                break;
            case 'user_editable_roles':
                $with_hook = (bool) ($cargs[0] ?? false);
                $cb = static function ($roles) {
                    unset($roles['subscriber']);
                    return $roles;
                };
                if ($with_hook) {
                    add_filter('editable_roles', $cb, 10, 1);
                }
                try {
                    $roles = get_editable_roles();
                    $val = array_keys($roles);
                } finally {
                    if ($with_hook) {
                        remove_filter('editable_roles', $cb, 10);
                    }
                }
                break;
            case 'user_get_to_edit':
                $uid = (int) ($cargs[0] ?? 0);
                $u = get_user_to_edit($uid);
                if ($u === false) {
                    $val = false;
                } else {
                    $val = [
                        'ID' => (string) $u->ID,
                        'user_login' => (string) $u->user_login,
                        'filter' => (string) $u->filter,
                    ];
                }
                break;
            case 'user_get_drafts':
                $uid = (int) ($cargs[0] ?? 1);
                $with_hook = (bool) ($cargs[1] ?? false);
                $cb = static fn($q) => $q . ' LIMIT 1';
                if ($with_hook) {
                    add_filter('get_users_drafts', $cb, 10, 1);
                }
                try {
                    $rows = get_users_drafts($uid);
                    $val = array_map(static fn($r) => [
                        'ID' => (string) $r->ID,
                        'post_title' => (string) $r->post_title,
                    ], $rows);
                } finally {
                    if ($with_hook) {
                        remove_filter('get_users_drafts', $cb, 10);
                    }
                }
                break;
            case 'user_use_ssl_pref':
                $uobj = (object) ['use_ssl' => $cargs[0] ?? ''];
                ob_start();
                use_ssl_preference($uobj);
                $val = ob_get_clean();
                break;
            case 'user_admin_created_email':
                $role = (string) ($cargs[0] ?? 'subscriber');
                $prev_req = $_REQUEST;
                $_REQUEST['role'] = $role;
                try {
                    $val = admin_created_user_email('');
                } finally {
                    $_REQUEST = $prev_req;
                }
                break;
            case 'user_default_password_nag':
                $uid = (int) ($cargs[0] ?? 1);
                $pagenow_val = (string) ($cargs[1] ?? 'index.php');
                $prev_uid = get_current_user_id();
                $prev_pagenow = $GLOBALS['pagenow'] ?? null;
                wp_set_current_user($uid);
                $GLOBALS['pagenow'] = $pagenow_val;
                ob_start();
                default_password_nag();
                $val = ob_get_clean();
                $GLOBALS['pagenow'] = $prev_pagenow;
                wp_set_current_user($prev_uid);
                break;
            case 'user_default_password_nag_edit':
                $uid = (int) ($cargs[0] ?? 1);
                $old_pass = (string) ($cargs[1] ?? '');
                $prev_uid = get_current_user_id();
                wp_set_current_user($uid);
                $old_obj = (object) ['user_pass' => $old_pass];
                default_password_nag_edit_user($uid, $old_obj);
                wp_set_current_user($prev_uid);
                $nag_val = (string) $wpdb->get_var(
                    $wpdb->prepare("SELECT meta_value FROM {$wpdb->usermeta} WHERE user_id = %d AND meta_key = 'default_password_nag' LIMIT 1", $uid)
                );
                $skey = $prefix . 'user-settings';
                $settings_val = (string) $wpdb->get_var(
                    $wpdb->prepare("SELECT meta_value FROM {$wpdb->usermeta} WHERE user_id = %d AND meta_key = %s LIMIT 1", $uid, $skey)
                );
                $val = ['nag' => $nag_val, 'settings' => $settings_val];
                break;
            case 'user_authorize_app':
                $req = is_array($cargs[0] ?? null) ? $cargs[0] : [];
                $block_custom = (bool) ($cargs[1] ?? false);
                $hook_fired = false;
                $proto_cb = static function ($protos) {
                    $protos[] = 'myapp';
                    return $protos;
                };
                $err_cb = static function () use (&$hook_fired) {
                    $hook_fired = true;
                };
                if ($block_custom) {
                    add_filter('wp_authorize_application_redirect_url_invalid_protocols', $proto_cb, 10, 2);
                }
                add_action('wp_authorize_application_password_request_errors', $err_cb, 10, 3);
                try {
                    $res = wp_is_authorize_application_password_request_valid($req, wp_get_current_user());
                    if ($res === true) {
                        $val = ['hook_fired' => $hook_fired, 'valid' => true, 'codes' => []];
                    } elseif (is_wp_error($res)) {
                        $val = ['hook_fired' => $hook_fired, 'valid' => false, 'codes' => array_keys($res->errors)];
                    } else {
                        $val = ['hook_fired' => $hook_fired, 'valid' => false];
                    }
                } finally {
                    if ($block_custom) {
                        remove_filter('wp_authorize_application_redirect_url_invalid_protocols', $proto_cb, 10);
                    }
                    remove_action('wp_authorize_application_password_request_errors', $err_cb, 10);
                }
                break;
            case 'user_add_user':
                $post = is_array($cargs[0] ?? null) ? $cargs[0] : [];
                $events = [];
                $cp_cb = static function ($login) use (&$events) {
                    $events[] = 'check_passwords:' . $login;
                };
                $pe_cb = static function ($errors, $update) use (&$events) {
                    $events[] = 'profile_errors:' . ($update ? 'true' : 'false');
                };
                $cu_cb = static function ($uid, $notify) use (&$events) {
                    $events[] = 'created:' . $notify;
                };
                $prev_post = $_POST;
                $_POST = $post;
                add_action('check_passwords', $cp_cb, 10, 3);
                add_action('user_profile_update_errors', $pe_cb, 10, 3);
                add_action('edit_user_created_user', $cu_cb, 10, 2);
                try {
                    $res = add_user();
                    if (is_wp_error($res)) {
                        $val = ['ok' => false, 'codes' => array_keys($res->errors), 'events' => $events];
                    } else {
                        $uid = (int) $res;
                        $val = ['ok' => $uid > 0, 'codes' => [], 'events' => $events];
                        if ($uid > 0) {
                            wp_delete_user($uid);
                        }
                    }
                } finally {
                    $_POST = $prev_post;
                    remove_action('check_passwords', $cp_cb, 10);
                    remove_action('user_profile_update_errors', $pe_cb, 10);
                    remove_action('edit_user_created_user', $cu_cb, 10);
                }
                break;
            case 'user_revoke':
                $uid = (int) ($cargs[0] ?? 0);
                wp_revoke_user($uid);
                $cap_key = $prefix . 'capabilities';
                $lvl_key = $prefix . 'user_level';
                $val = (int) $wpdb->get_var(
                    $wpdb->prepare("SELECT COUNT(*) FROM {$wpdb->usermeta} WHERE user_id = %d AND meta_key IN (%s, %s)", $uid, $cap_key, $lvl_key)
                );
                break;
            case 'user_delete':
                $uid_arg = $cargs[0] ?? null;
                $reassign_arg = array_key_exists(1, $cargs) ? $cargs[1] : null;
                $events = [];
                $d1 = static function ($id) use (&$events) {
                    $events[] = 'delete_user:' . $id;
                };
                $d2 = static function ($types) use (&$events) {
                    $events[] = 'post_types:' . implode(',', $types);
                    return $types;
                };
                $d3 = static function ($id) use (&$events) {
                    $events[] = 'deleted_user:' . $id;
                };
                add_action('delete_user', $d1, 10, 3);
                add_filter('post_types_to_delete_with_user', $d2, 10, 2);
                add_action('deleted_user', $d3, 10, 3);
                try {
                    $ok = wp_delete_user($uid_arg, $reassign_arg);
                    $val = ['ok' => (bool) $ok, 'events' => $events];
                } finally {
                    remove_action('delete_user', $d1, 10);
                    remove_filter('post_types_to_delete_with_user', $d2, 10);
                    remove_action('deleted_user', $d3, 10);
                }
                break;
            case 'plugin_write_fixture':
                $rel = (string) ($cargs[0] ?? '');
                $content = (string) ($cargs[1] ?? '');
                $full = WP_CONTENT_DIR . '/' . $rel;
                $dir = dirname($full);
                if (!is_dir($dir)) {
                    mkdir($dir, 0777, true);
                }
                file_put_contents($full, $content);
                wp_clean_plugins_cache(false);
                $val = true;
                break;
            case 'plugin_remove_fixture':
                $rel = (string) ($cargs[0] ?? '');
                $full = WP_CONTENT_DIR . '/' . $rel;
                if (is_dir($full)) {
                    $it = new RecursiveIteratorIterator(
                        new RecursiveDirectoryIterator($full, RecursiveDirectoryIterator::SKIP_DOTS),
                        RecursiveIteratorIterator::CHILD_FIRST
                    );
                    foreach ($it as $fi) {
                        $fi->isDir() ? @rmdir($fi->getPathname()) : @unlink($fi->getPathname());
                    }
                    @rmdir($full);
                } elseif (is_file($full)) {
                    @unlink($full);
                }
                wp_clean_plugins_cache(false);
                $val = true;
                break;
            case 'plugin_get_plugins':
                $folder = (string) ($cargs[1] ?? '');
                wp_clean_plugins_cache(false);
                $map = get_plugins($folder);
                $out = [];
                foreach ($map as $k => $data) {
                    $out[$k] = [
                        'Name' => $data['Name'] ?? null,
                        'Version' => $data['Version'] ?? null,
                        'Network' => $data['Network'] ?? null,
                        'RequiresWP' => $data['RequiresWP'] ?? null,
                    ];
                }
                $val = $out;
                break;
            case 'plugin_get_files':
                $plugin = (string) ($cargs[1] ?? '');
                $with_hook = (bool) ($cargs[2] ?? false);
                $cb = static function ($ex) {
                    $ex[] = 'skipme';
                    return $ex;
                };
                if ($with_hook) {
                    add_filter('plugin_files_exclusions', $cb, 10, 1);
                }
                try {
                    $list = get_plugin_files($plugin);
                    sort($list);
                    $val = array_values($list);
                } finally {
                    if ($with_hook) {
                        remove_filter('plugin_files_exclusions', $cb, 10);
                    }
                }
                break;
            case 'plugin_get_mu_and_dropins':
                $mu = get_mu_plugins();
                $dr = get_dropins();
                $val = ['mu' => array_keys($mu), 'dropins' => array_keys($dr)];
                break;
            case 'plugin_validate_reqs':
                $plugin = (string) ($cargs[1] ?? '');
                $with_hook = (bool) ($cargs[2] ?? false);
                $cb = static fn() => false;
                if ($with_hook) {
                    add_filter('validate_plugin_requirements', $cb, 10, 2);
                }
                try {
                    $res = validate_plugin_requirements($plugin);
                    $val = is_wp_error($res) ? array_keys($res->errors) : $res;
                } finally {
                    if ($with_hook) {
                        remove_filter('validate_plugin_requirements', $cb, 10);
                    }
                }
                break;
            case 'plugin_lifecycle':
                $p1 = (string) ($cargs[1] ?? '');
                $p2 = (string) ($cargs[2] ?? '');
                $events = [];
                $cbs = [];
                foreach ([
                    'activate_plugin' => 'act',
                    'activated_plugin' => 'acted',
                    'deactivate_plugin' => 'deact',
                    'deactivated_plugin' => 'deacted',
                    'pre_uninstall_plugin' => 'pre_uninst',
                    'delete_plugin' => 'del',
                    'deleted_plugin' => 'deled',
                ] as $hook => $tag) {
                    $cbs[$hook] = static function ($p) use (&$events, $tag) {
                        $events[] = $tag . ':' . (string) $p;
                    };
                    add_action($hook, $cbs[$hook], 10, 2);
                }
                $fs_cb = static fn() => 'direct';
                add_filter('filesystem_method', $fs_cb, 10, 1);
                wp_clean_plugins_cache(false);
                try {
                    $a1 = activate_plugin($p1, '', false, false);
                    $a_many = activate_plugins([$p2], '', false, false);
                    $cur = (array) get_option('active_plugins', []);
                    $cur[] = 'nonexistent/nonexistent.php';
                    update_option('active_plugins', $cur);
                    $invalid = validate_active_plugins();
                    deactivate_plugins([$p1, $p2], false, null);
                    $is_uninst = is_uninstallable_plugin($p1);
                    $uninst_res = uninstall_plugin($p1);
                    $del_empty = delete_plugins([]);
                    $del_res = delete_plugins([$p1, $p2]);
                    wp_clean_plugins_cache(true);
                    $val = [
                        'a1_null' => ($a1 === null),
                        'a_many' => $a_many,
                        'invalid_keys' => array_keys($invalid),
                        'is_uninst' => (bool) $is_uninst,
                        'uninst_null' => ($uninst_res === null),
                        'del_empty' => $del_empty,
                        'del_res' => $del_res,
                        'events' => $events,
                    ];
                } finally {
                    foreach ($cbs as $hook => $cb) {
                        remove_action($hook, $cb, 10);
                    }
                    remove_filter('filesystem_method', $fs_cb, 10);
                }
                break;
            case 'plugin_notices_and_resume':
                $pagenow_val = (string) ($cargs[0] ?? 'index.php');
                $paused = is_array($cargs[1] ?? null) ? $cargs[1] : [];
                $pp_name = (string) ($cargs[2] ?? 'Probe');
                $had_paused = array_key_exists('_paused_plugins', $GLOBALS);
                $prev_paused = $GLOBALS['_paused_plugins'] ?? null;
                $prev_pagenow = $GLOBALS['pagenow'] ?? null;
                $GLOBALS['_paused_plugins'] = $paused;
                $GLOBALS['pagenow'] = $pagenow_val;
                ob_start();
                paused_plugins_notice();
                $paused_notice = ob_get_clean();
                $res_miss = resume_plugin('bad-plugin/bad-plugin.php');
                ob_start();
                deactivated_plugins_notice();
                $deact_notice = ob_get_clean();
                require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-policy-content.php';
                $pp_ref = new ReflectionProperty('WP_Privacy_Policy_Content', 'policy_content');
                $pp_ref->setAccessible(true);
                $before_pp = count($pp_ref->getValue());
                $prev_screen = $GLOBALS['current_screen'] ?? null;
                $GLOBALS['current_screen'] = null;
                $diw_cb = static fn() => false;
                add_filter('doing_it_wrong_trigger_error', $diw_cb, 10, 1);
                wp_add_privacy_policy_content($pp_name, '<p>Policy</p>');
                $after_blocked = count($pp_ref->getValue());
                set_current_screen('dashboard');
                $prev_did = $GLOBALS['wp_actions']['admin_init'] ?? null;
                $GLOBALS['wp_actions']['admin_init'] = 1;
                wp_add_privacy_policy_content($pp_name, '<p>Policy</p>');
                $after_added = count($pp_ref->getValue());
                remove_filter('doing_it_wrong_trigger_error', $diw_cb, 10);
                $GLOBALS['current_screen'] = $prev_screen;
                if ($prev_did === null) {
                    unset($GLOBALS['wp_actions']['admin_init']);
                } else {
                    $GLOBALS['wp_actions']['admin_init'] = $prev_did;
                }
                $GLOBALS['pagenow'] = $prev_pagenow;
                if ($had_paused) {
                    $GLOBALS['_paused_plugins'] = $prev_paused;
                } else {
                    unset($GLOBALS['_paused_plugins']);
                }
                $val = [
                    'paused_notice' => $paused_notice,
                    'resume_err_code' => is_wp_error($res_miss) ? $res_miss->get_error_code() : $res_miss,
                    'deact_notice' => $deact_notice,
                    'pp_blocked' => ($after_blocked > $before_pp),
                    'pp_added' => ($after_added > $after_blocked),
                    'pp_count' => ($after_added - $before_pp),
                ];
                break;
            case 'noop_all':
                $existing_path = (string) ($cargs[0] ?? '');
                $missing_path = (string) ($cargs[1] ?? '');
                $noop_file = ABSPATH . 'wp-admin/includes/noop.php';
                $code = sprintf(
                    'require %s; echo json_encode(['
                    . '"__" => __(), "_x" => _x(), "add_filter" => add_filter(), "has_filter" => has_filter(),'
                    . '"esc_attr" => esc_attr(), "apply_filters" => apply_filters(), "get_option" => get_option(),'
                    . '"is_lighttpd_before_150" => is_lighttpd_before_150(), "add_action" => add_action(),'
                    . '"did_action" => did_action(), "do_action_ref_array" => do_action_ref_array(),'
                    . '"get_bloginfo" => get_bloginfo(), "is_admin" => is_admin(), "site_url" => site_url(),'
                    . '"admin_url" => admin_url(), "home_url" => home_url(), "includes_url" => includes_url(),'
                    . '"wp_guess_url" => wp_guess_url(), "get_file_ok" => strlen(get_file(%s)),'
                    . '"get_file_missing" => get_file(%s)'
                    . ']);',
                    var_export($noop_file, true),
                    var_export($existing_path, true),
                    var_export($missing_path, true)
                );
                $cmd = escapeshellarg(PHP_BINARY) . ' -r ' . escapeshellarg($code);
                $raw_json = shell_exec($cmd);
                $val = json_decode((string) $raw_json, true);
                break;
            case 'internal_pointers_all':
                require_once ABSPATH . 'wp-admin/includes/class-wp-internal-pointers.php';
                $ptr_id = (string) ($cargs[0] ?? '');
                $selector = (string) ($cargs[1] ?? '');
                $ptr_args = is_array($cargs[2] ?? null) ? $cargs[2] : [];
                WP_Internal_Pointers::enqueue_scripts('index.php');
                WP_Internal_Pointers::pointer_wp330_toolbar();
                WP_Internal_Pointers::pointer_wp330_media_uploader();
                WP_Internal_Pointers::pointer_wp330_saving_widgets();
                WP_Internal_Pointers::pointer_wp340_customize_current_theme_link();
                WP_Internal_Pointers::pointer_wp340_choose_image_from_library();
                WP_Internal_Pointers::pointer_wp350_media();
                WP_Internal_Pointers::pointer_wp360_revisions();
                WP_Internal_Pointers::pointer_wp360_locks();
                WP_Internal_Pointers::pointer_wp390_widgets();
                WP_Internal_Pointers::pointer_wp410_dfw();
                WP_Internal_Pointers::pointer_wp496_privacy();
                $rm = new ReflectionMethod('WP_Internal_Pointers', 'print_js');
                $rm->setAccessible(true);
                ob_start();
                $rm->invoke(null, $ptr_id, $selector, $ptr_args);
                $val = ob_get_clean();
                break;
            case 'skin_complete_actions_hooks':
                $cb_t = static function ($actions) {
                    $actions['extra'] = '<a href="#t">T</a>';
                    return $actions;
                };
                $cb_p = static function ($actions, $p) {
                    $actions['extra'] = 'plugin:' . $p;
                    return $actions;
                };
                $cb_th = static function ($actions, $t) {
                    $actions['extra'] = 'theme:' . $t;
                    return $actions;
                };
                add_filter('update_translations_complete_actions', $cb_t, 10, 1);
                add_filter('update_plugin_complete_actions', $cb_p, 10, 2);
                add_filter('update_theme_complete_actions', $cb_th, 10, 2);
                try {
                    $lp = new Language_Pack_Upgrader_Skin(['display_footer_actions' => true]);
                    $captured_t = null;
                    $cb_t2 = static function ($a) use (&$captured_t) {
                        $captured_t = $a;
                        return [];
                    };
                    add_filter('update_translations_complete_actions', $cb_t2, 99, 1);
                    $lp->bulk_footer();
                    remove_filter('update_translations_complete_actions', $cb_t2, 99);

                    $ps = new Plugin_Upgrader_Skin(['plugin' => 'hello.php']);
                    $ps->set_upgrader(new class($ps) extends Plugin_Upgrader {
                        public function plugin_info() { return 'hello.php'; }
                    });
                    $ps->plugin_active = true;
                    $captured_p = null;
                    $cb_p2 = static function ($a) use (&$captured_p) {
                        $captured_p = $a;
                        return [];
                    };
                    add_filter('update_plugin_complete_actions', $cb_p2, 99, 1);
                    ob_start();
                    $ps->after();
                    ob_end_clean();
                    remove_filter('update_plugin_complete_actions', $cb_p2, 99);

                    $ts = new Theme_Upgrader_Skin(['theme' => 'twentytwentyfive']);
                    $ts->set_upgrader(new Theme_Upgrader($ts));
                    $ts->result = false;
                    $captured_th = null;
                    $cb_th2 = static function ($a) use (&$captured_th) {
                        $captured_th = $a;
                        return [];
                    };
                    add_filter('update_theme_complete_actions', $cb_th2, 99, 1);
                    $ts->after();
                    remove_filter('update_theme_complete_actions', $cb_th2, 99);

                    $val = [
                        'trans' => $captured_t,
                        'plugin' => $captured_p,
                        'theme' => $captured_th,
                    ];
                } finally {
                    remove_filter('update_translations_complete_actions', $cb_t, 10);
                    remove_filter('update_plugin_complete_actions', $cb_p, 10);
                    remove_filter('update_theme_complete_actions', $cb_th, 10);
                }
                break;
            case 'site_health_auto_updates':
                require_once ABSPATH . 'wp-admin/includes/class-wp-site-health-auto-updates.php';
                $disable_updater = (bool) ($cargs[1] ?? false);
                $allow_vcs = (bool) ($cargs[2] ?? false);
                $block_minor = (bool) ($cargs[3] ?? false);
                $with_checksums = (bool) ($cargs[4] ?? false);
                if (!defined('WPRS_SH_CONST')) {
                    define('WPRS_SH_CONST', 'custom');
                }
                $sh = new WP_Site_Health_Auto_Updates();
                $cb_aud = static fn() => true;
                $cb_vcs = static fn() => false;
                $cb_minor = static fn() => false;
                $cb_fs = static fn() => 'direct';
                $cb_http = $with_checksums
                    ? static fn() => [
                        'response' => ['code' => 200, 'message' => 'OK'],
                        'body' => json_encode(['checksums' => ['wp-login.php' => 'abc', 'wp-content/index.php' => 'def']]),
                    ]
                    : static fn() => new WP_Error('http_disabled', 'offline');
                add_filter('filesystem_method', $cb_fs, 10, 1);
                add_filter('pre_http_request', $cb_http, 10, 3);
                $had_ref_vcs = remove_filter('automatic_updates_is_vcs_checkout', '__return_false');
                if ($disable_updater) {
                    add_filter('automatic_updater_disabled', $cb_aud, 10, 1);
                }
                if ($allow_vcs) {
                    add_filter('automatic_updates_is_vcs_checkout', $cb_vcs, 10, 2);
                }
                if ($block_minor) {
                    add_filter('allow_minor_auto_core_updates', $cb_minor, 10, 1);
                }
                try {
                    $c_fail = $sh->test_constants('WPRS_SH_CONST', 'expected');
                    $c_pass = $sh->test_constants('WPRS_SH_CONST', 'custom');
                    $c_undef = $sh->test_constants('WPRS_SH_UNDEF_CONST', true);
                    $vc_ok = $sh->test_wp_version_check_attached();
                    remove_action('wp_version_check', 'wp_version_check');
                    $vc_missing = $sh->test_wp_version_check_attached();
                    add_action('wp_version_check', 'wp_version_check');
                    $filt_dis = $sh->test_filters_automatic_updater_disabled();
                    $auto_dis = $sh->test_wp_automatic_updates_disabled();
                    $failed_upd = $sh->test_if_failed_update();
                    $vcs = $sh->test_vcs_abspath();
                    $fs_ok = $sh->test_check_wp_filesystem_method();
                    add_filter('request_filesystem_credentials', '__return_false', 99);
                    $fs_fail = $sh->test_check_wp_filesystem_method();
                    remove_filter('request_filesystem_credentials', '__return_false', 99);
                    $writable = $sh->test_all_files_writable();
                    $dev = $sh->test_accepts_dev_updates();
                    $minor = $sh->test_accepts_minor_updates();
                    $run_all_raw = $sh->run_tests();
                    $run_all = [];
                    foreach ($run_all_raw as $k => $obj) {
                        $run_all[$k] = (array) $obj;
                    }
                    $val = [
                        'c_fail' => $c_fail,
                        'c_pass' => $c_pass,
                        'c_undef' => $c_undef,
                        'vc_ok' => $vc_ok,
                        'vc_missing' => $vc_missing,
                        'filt_dis' => $filt_dis,
                        'auto_dis' => $auto_dis,
                        'failed_upd' => $failed_upd,
                        'vcs' => $vcs,
                        'fs_ok' => $fs_ok,
                        'fs_fail' => $fs_fail,
                        'writable' => $writable,
                        'dev' => $dev,
                        'minor' => $minor,
                        'run_all' => $run_all,
                    ];
                } finally {
                    remove_filter('filesystem_method', $cb_fs, 10);
                    remove_filter('pre_http_request', $cb_http, 10);
                    if ($disable_updater) {
                        remove_filter('automatic_updater_disabled', $cb_aud, 10);
                    }
                    if ($allow_vcs) {
                        remove_filter('automatic_updates_is_vcs_checkout', $cb_vcs, 10);
                    }
                    if ($had_ref_vcs) {
                        add_filter('automatic_updates_is_vcs_checkout', '__return_false');
                    }
                    if ($block_minor) {
                        remove_filter('allow_minor_auto_core_updates', $cb_minor, 10);
                    }
                }
                break;
            case 'importer_all':
                require_once ABSPATH . 'wp-admin/includes/class-wp-importer.php';
                $imp = new WP_Importer();
                $posts = $imp->get_imported_posts('blogger', '42');
                $count = $imp->count_imported_posts('blogger', '42');
                $comments = @$imp->get_imported_comments('42');
                $blog_id = $imp->set_blog('7');
                $prev_uid = get_current_user_id();
                $user_by_id = $imp->set_user(1);
                $login1 = (string) $wpdb->get_var("SELECT user_login FROM {$wpdb->users} WHERE ID = 1 LIMIT 1");
                $user_by_login = $imp->set_user($login1);
                wp_set_current_user($prev_uid);
                $cmp1 = $imp->cmpr_strlen('ab', 'abcdef');
                $cmp2 = $imp->cmpr_strlen('abcdef', 'ab');
                $bump = $imp->bump_request_timeout(5);
                $quota = $imp->is_user_over_quota();
                $min_ws = $imp->min_whitespace("hello \r\n\t  world\t\n!");
                $prev_queries = $wpdb->queries;
                $prev_actions = $GLOBALS['wp_actions'];
                $wpdb->queries = ['SELECT 1'];
                $imp->stop_the_insanity();
                $insanity_cleared = (empty($wpdb->queries) && empty($GLOBALS['wp_actions']));
                $wpdb->queries = $prev_queries;
                $GLOBALS['wp_actions'] = $prev_actions;

                $cb_http = static function ($pre, $parsed, $url) {
                    $m = $parsed['method'] ?? '';
                    $t = $parsed['timeout'] ?? 0;
                    $a = $parsed['headers']['Authorization'] ?? '';
                    return ['body' => "$m|$t|$a"];
                };
                add_filter('pre_http_request', $cb_http, 10, 3);
                try {
                    $page_res = $imp->get_page('https://example.org/feed', 'alice', 's3cr3t', true);
                    $page_body = is_array($page_res) ? ($page_res['body'] ?? null) : $page_res;
                } finally {
                    remove_filter('pre_http_request', $cb_http, 10);
                    remove_filter('http_request_timeout', [$imp, 'bump_request_timeout']);
                }

                $prev_argv = $_SERVER['argv'] ?? null;
                $_SERVER['argv'] = ['script.php', '--file=import.xml', '--dry-run', '-vb', '--author', 'jane'];
                try {
                    $cli_file = get_cli_args('file', false);
                    $cli_dry = get_cli_args('dryrun', false);
                    $cli_v = get_cli_args('v', false);
                    $cli_author = get_cli_args('author', false);
                    $cli_miss = get_cli_args('missing', false);
                } finally {
                    $_SERVER['argv'] = $prev_argv;
                }

                $val = [
                    'posts' => $posts,
                    'count' => $count,
                    'comments' => $comments,
                    'blog_id' => $blog_id,
                    'user_by_id' => $user_by_id,
                    'user_by_login' => $user_by_login,
                    'cmp1' => $cmp1,
                    'cmp2' => $cmp2,
                    'bump' => $bump,
                    'quota' => $quota,
                    'min_ws' => $min_ws,
                    'insanity_cleared' => $insanity_cleared,
                    'page_body' => $page_body,
                    'cli_file' => $cli_file,
                    'cli_dry' => $cli_dry,
                    'cli_v' => $cli_v,
                    'cli_author' => $cli_author,
                    'cli_miss' => $cli_miss,
                ];
                break;
            case 'update_core_helpers':
                require_once ABSPATH . 'wp-admin/includes/update-core.php';
                $probe_dir = WP_PLUGIN_DIR . '/wprs-gen-probe';
                @mkdir($probe_dir . '/sub', 0777, true);
                @mkdir($probe_dir . '/node_modules/gen', 0777, true);
                file_put_contents($probe_dir . '/sub/example.html', '<html><head><title>Genericons</title></head></html>');
                file_put_contents($probe_dir . '/node_modules/gen/example.html', '<html><head><title>Genericons</title></head></html>');
                $found = _upgrade_422_find_genericons_files_in_folder($probe_dir);
                $fs_cb = static fn() => 'direct';
                add_filter('filesystem_method', $fs_cb, 10, 1);
                WP_Filesystem();
                _upgrade_422_remove_genericons();
                remove_filter('filesystem_method', $fs_cb, 10);
                $after_remove = _upgrade_422_find_genericons_files_in_folder($probe_dir);
                $nm_kept = file_exists($probe_dir . '/node_modules/gen/example.html');
                @unlink($probe_dir . '/node_modules/gen/example.html');
                @rmdir($probe_dir . '/node_modules/gen');
                @rmdir($probe_dir . '/node_modules');
                @rmdir($probe_dir . '/sub');
                @rmdir($probe_dir);

                if (!defined('REST_API_VERSION')) {
                    define('REST_API_VERSION', '2.0-beta3');
                }
                if (!defined('GUTENBERG_VERSION')) {
                    define('GUTENBERG_VERSION', '16.0');
                }
                update_option('active_plugins', ['rest-api/plugin.php', 'gutenberg/gutenberg.php']);
                _upgrade_440_force_deactivate_incompatible_plugins();
                _upgrade_core_deactivate_incompatible_plugins();
                $active_after = get_option('active_plugins', []);
                $forced_after = get_option('wp_force_deactivated_plugins', []);

                $core_upd_ver = '';
                $cb_fb = static fn($s) => '[filtered]' . $s;
                $cb_cus = static function ($v) use (&$core_upd_ver) {
                    $core_upd_ver = (string) $v;
                };
                add_filter('update_feedback', $cb_fb, 10, 1);
                add_action('_core_updated_successfully', $cb_cus, 10, 1);
                $fb = apply_filters('update_feedback', 'Unpacking...');
                do_action('_core_updated_successfully', wp_get_wp_version());
                remove_filter('update_feedback', $cb_fb, 10);
                remove_action('_core_updated_successfully', $cb_cus, 10);

                $val = [
                    'found_count' => count($found),
                    'after_count' => count($after_remove),
                    'nm_kept' => $nm_kept,
                    'active_after' => $active_after,
                    'forced_after' => $forced_after,
                    'feedback' => $fb,
                    'core_updated_ver' => $core_upd_ver,
                ];
                break;
            case 'misc_admin_all':
                require_once ABSPATH . 'wp-admin/includes/misc.php';
                require_once ABSPATH . 'wp-admin/includes/post.php';
                // 1. update_recently_edited
                update_recently_edited('a.php');
                update_recently_edited('b.php');
                update_recently_edited('c.php');
                update_recently_edited('d.php');
                update_recently_edited('e.php');
                update_recently_edited('f.php');
                update_recently_edited('d.php');
                $recent = array_values((array) get_option('recently_edited', []));

                // 2. update_home_siteurl
                update_option('rewrite_rules', 'dummy');
                update_home_siteurl('old', 'new');
                $rw_cleared = !get_option('rewrite_rules');

                // 3. wp_color_scheme_settings
                $prev_colors = $GLOBALS['_wp_admin_css_colors'] ?? null;
                $GLOBALS['_wp_admin_css_colors'] = [];
                ob_start();
                wp_color_scheme_settings();
                $color_default = ob_get_clean();
                $GLOBALS['_wp_admin_css_colors'] = [
                    'modern' => (object) ['icon_colors' => ['base' => '#111', 'focus' => '#222', 'current' => '#333']],
                ];
                ob_start();
                wp_color_scheme_settings();
                $color_custom = ob_get_clean();
                $GLOBALS['_wp_admin_css_colors'] = $prev_colors;

                // 4. wp_admin_viewport_meta
                ob_start();
                wp_admin_viewport_meta();
                $vp_default = ob_get_clean();

                // 5. wp_refresh_heartbeat_nonces & heartbeat_autosave
                $prev_uid = get_current_user_id();
                wp_set_current_user(1);
                $hb_nonces = wp_refresh_heartbeat_nonces([]);
                $nonces_ok = (strlen((string) ($hb_nonces['rest_nonce'] ?? '')) === 10
                    && strlen((string) ($hb_nonces['heartbeat_nonce'] ?? '')) === 10);
                $hb_empty = heartbeat_autosave([], []);
                $hb_fail = heartbeat_autosave([], ['wp_autosave' => ['post_id' => 1, '_wpnonce' => 'bad']]);

                // 6. Hooks + set_screen_options + wp_admin_canonical_url + wp_check_php_version
                $cb_vp = static fn() => 'width=900';
                $cb_doc = static function ($ign) {
                    $ign[] = 'my_ignored_fn';
                    return $ign;
                };
                $cb_sso = static function ($status, $opt, $v) {
                    return ($opt === 'custom_items_per_page') ? $v : $status;
                };
                $cb_canon = static fn($u) => $u . '&canon=1';
                $cb_php = static fn() => false;
                $cb_redir = static function () {
                    throw new RuntimeException('__wprs_redir__');
                };
                add_filter('admin_viewport_meta', $cb_vp, 10, 1);
                add_filter('documentation_ignore_functions', $cb_doc, 10, 1);
                add_filter('set-screen-option', $cb_sso, 10, 3);
                add_filter('wp_admin_canonical_url', $cb_canon, 10, 1);
                add_filter('wp_is_php_version_acceptable', $cb_php, 10, 2);
                add_filter('wp_redirect', $cb_redir, 99, 1);

                $prev_post = $_POST;
                $prev_req = $_REQUEST;
                $prev_host = $_SERVER['HTTP_HOST'] ?? null;
                $prev_uri = $_SERVER['REQUEST_URI'] ?? null;
                try {
                    ob_start();
                    wp_admin_viewport_meta();
                    $vp_filtered = ob_get_clean();

                    $doc_res = wp_doc_link_parse('<?php my_ignored_fn(); kept_fn();');
                    $doc_has_custom = !in_array('my_ignored_fn', $doc_res, true);

                    $nonce = wp_create_nonce('screen-options-nonce');
                    $_REQUEST['screenoptionnonce'] = $nonce;
                    $_POST['screenoptionnonce'] = $nonce;
                    $_POST['wp_screen_options'] = ['option' => 'edit_post_per_page', 'value' => 42];
                    $sso_builtin = false;
                    try {
                        set_screen_options();
                    } catch (RuntimeException $e) {
                        $sso_builtin = ($e->getMessage() === '__wprs_redir__');
                    }
                    $_POST['wp_screen_options'] = ['option' => 'custom_items_per_page', 'value' => 77];
                    $sso_custom = false;
                    try {
                        set_screen_options();
                    } catch (RuntimeException $e) {
                        $sso_custom = ($e->getMessage() === '__wprs_redir__');
                    }

                    $_SERVER['HTTP_HOST'] = '127.0.0.1:8081';
                    $_SERVER['REQUEST_URI'] = '/wp-admin/edit.php?post_type=post&updated=1&trashed=2';
                    ob_start();
                    wp_admin_canonical_url();
                    $canon_html = ob_get_clean();

                    $php_key = md5(PHP_VERSION);
                    set_site_transient('php_check_' . $php_key, ['is_acceptable' => true, 'recommended_version' => '8.3'], 3600);
                    $php_check = wp_check_php_version();
                    delete_site_transient('php_check_' . $php_key);
                } finally {
                    remove_filter('admin_viewport_meta', $cb_vp, 10);
                    remove_filter('documentation_ignore_functions', $cb_doc, 10);
                    remove_filter('set-screen-option', $cb_sso, 10);
                    remove_filter('wp_admin_canonical_url', $cb_canon, 10);
                    remove_filter('wp_is_php_version_acceptable', $cb_php, 10);
                    remove_filter('wp_redirect', $cb_redir, 99);
                    $_POST = $prev_post;
                    $_REQUEST = $prev_req;
                    if ($prev_host === null) { unset($_SERVER['HTTP_HOST']); } else { $_SERVER['HTTP_HOST'] = $prev_host; }
                    if ($prev_uri === null) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $prev_uri; }
                    wp_set_current_user($prev_uid);
                }

                $saved_builtin = (string) get_user_meta(1, 'edit_post_per_page', true);
                $saved_custom = (string) get_user_meta(1, 'custom_items_per_page', true);
                $val = [
                    'recent' => $recent,
                    'rw_cleared' => $rw_cleared,
                    'color_default' => $color_default,
                    'color_custom' => $color_custom,
                    'vp_default' => $vp_default,
                    'vp_filtered' => $vp_filtered,
                    'nonces_ok' => $nonces_ok,
                    'hb_empty' => $hb_empty,
                    'hb_fail' => $hb_fail,
                    'doc_has_custom' => $doc_has_custom,
                    'sso_builtin' => $sso_builtin,
                    'sso_custom' => $sso_custom,
                    'saved_builtin' => $saved_builtin,
                    'saved_custom' => $saved_custom,
                    'canon_html' => $canon_html,
                    'php_check' => $php_check,
                ];
                break;
            case 'plugin_install_all':
                require_once ABSPATH . 'wp-admin/includes/plugin-install.php';
                $cb_pia = static function ($args, $action) {
                    $args->injected = 'ok';
                    return $args;
                };
                $cb_pi = static function ($res, $action, $args) {
                    if ($action === 'hot_tags') {
                        return (object) ['seo' => ['name' => 'seo', 'slug' => 'seo', 'count' => 10]];
                    }
                    return (object) [
                        'action' => $action,
                        'per_page' => $args->per_page ?? null,
                        'locale' => $args->locale ?? null,
                        'wp_version' => $args->wp_version ?? null,
                        'injected' => $args->injected ?? null,
                    ];
                };
                $cb_pir = static function ($res, $action, $args) {
                    if (is_object($res)) {
                        $res->result_filtered = true;
                    }
                    return $res;
                };
                add_filter('plugins_api_args', $cb_pia, 10, 2);
                add_filter('plugins_api', $cb_pi, 10, 3);
                add_filter('plugins_api_result', $cb_pir, 10, 3);
                try {
                    $api_res = plugins_api('query_plugins', []);
                    $api_arr = is_object($api_res) ? (array) $api_res : $api_res;
                    $pop_key = 'poptags_' . md5(serialize([]));
                    delete_site_transient($pop_key);
                    $pop_tags_raw = install_popular_tags([]);
                    $pop_tags = is_object($pop_tags_raw) ? (array) $pop_tags_raw : $pop_tags_raw;
                    delete_site_transient($pop_key);
                } finally {
                    remove_filter('plugins_api_args', $cb_pia, 10);
                    remove_filter('plugins_api', $cb_pi, 10);
                    remove_filter('plugins_api_result', $cb_pir, 10);
                }

                $norm_nonce = static function ($s) {
                    $s = preg_replace('/((?:&amp;|&#038;|&|\?)_wpnonce=)[0-9a-f]{10}/', '$1NONCE', (string) $s);
                    $s = preg_replace('/(name="_wpnonce" value=")[0-9a-f]{10}(")/', '$1NONCE$2', $s);
                    return $s;
                };

                $prev_req = $_REQUEST;
                $prev_uri = $_SERVER['REQUEST_URI'] ?? null;
                $_REQUEST['type'] = 'author';
                $_REQUEST['s'] = 'test<q>';
                ob_start();
                install_search_form();
                $search_form = ob_get_clean();

                $_SERVER['REQUEST_URI'] = '/wp-admin/plugin-install.php';
                ob_start();
                install_plugins_upload();
                $upload_form = $norm_nonce(ob_get_clean());

                update_user_meta(1, 'wporg_favorites', 'janedoe');
                ob_start();
                install_plugins_favorites_form();
                $fav_form = $norm_nonce(ob_get_clean());
                delete_user_meta(1, 'wporg_favorites');

                $_REQUEST = $prev_req;
                if ($prev_uri === null) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $prev_uri; }

                $new_api = [
                    'slug' => 'brand-new-plugin',
                    'version' => '1.0',
                    'download_link' => 'https://example.org/pkg.zip',
                ];
                $st_install = install_plugin_install_status($new_api);
                if (is_string($st_install['url'] ?? null)) {
                    $st_install['url'] = $norm_nonce($st_install['url']);
                }
                $btn_install = $norm_nonce(wp_get_plugin_action_button('Brand New', $new_api, true, true));
                $btn_incompat = $norm_nonce(wp_get_plugin_action_button('Brand New', $new_api, false, true));

                $val = [
                    'api' => $api_arr,
                    'pop_tags' => $pop_tags,
                    'search_form' => $search_form,
                    'upload_form' => $upload_form,
                    'fav_form' => $fav_form,
                    'st_install' => $st_install,
                    'btn_install' => $btn_install,
                    'btn_incompat' => $btn_incompat,
                ];
                break;
            case 'menu_and_debug_data':
                require_once ABSPATH . 'wp-admin/includes/class-wp-debug-data.php';
                $sample_menu = [
                    0 => ['Dashboard', 'read', 'index.php', '', 'menu-top'],
                    4 => ['', 'read', 'separator1', '', 'wp-menu-separator'],
                    5 => ['Posts', 'edit_posts', 'edit.php', '', 'menu-top'],
                    20 => ['Pages', 'edit_pages', 'edit.php?post_type=page', '', 'menu-top'],
                ];
                $events = [];
                $cbs = [];
                foreach ([
                    '_admin_menu', 'admin_menu',
                    '_network_admin_menu', 'network_admin_menu',
                    '_user_admin_menu', 'user_admin_menu',
                    'admin_page_access_denied',
                ] as $hk) {
                    $cbs[$hk] = static function () use (&$events, $hk) {
                        $events[] = $hk;
                    };
                    add_action($hk, $cbs[$hk], 10, 1);
                }
                $cb_cmo = static fn() => true;
                $cb_mo = static fn() => ['edit.php?post_type=page', 'index.php'];
                $cb_paue = static fn() => true;
                $cb_pauds = static fn($s) => $s . ' [p-hook]';
                $cb_tauds = static fn($s) => $s . ' [t-hook]';
                $cb_http = static fn() => new WP_Error('offline', 'offline');
                add_filter('custom_menu_order', $cb_cmo, 10, 1);
                add_filter('menu_order', $cb_mo, 10, 1);
                add_filter('plugins_auto_update_enabled', $cb_paue, 10, 1);
                add_filter('plugin_auto_update_debug_string', $cb_pauds, 10, 4);
                add_filter('theme_auto_update_debug_string', $cb_tauds, 10, 3);
                add_filter('pre_http_request', $cb_http, 10, 3);

                try {
                    // Load menu.php functions via include on a controlled $menu/$submenu
                    global $menu, $submenu, $compat, $menu_order, $default_menu_order, $_wp_menu_nopriv, $_wp_submenu_nopriv, $pagenow, $typenow, $plugin_page, $parent_file;
                    $prev_menu = $menu ?? null;
                    $prev_submenu = $submenu ?? null;
                    $prev_pagenow = $pagenow ?? null;
                    $menu = $sample_menu;
                    $menu[99] = ['Secret', 'nonexistent_cap_xyz', 'denied-probe.php', '', 'menu-top'];
                    $submenu = [];
                    $compat = [];
                    $pagenow = 'denied-probe.php';
                    $_wp_menu_nopriv = [];
                    $_wp_submenu_nopriv = [];
                    $typenow = '';
                    $plugin_page = null;
                    $parent_file = 'denied-probe.php';
                    if (!function_exists('add_cssclass')) {
                        $cb_die = static fn() => static function () {
                            throw new RuntimeException('__wprs_menu_die__');
                        };
                        add_filter('wp_die_handler', $cb_die, 99);
                        try {
                            include ABSPATH . 'wp-admin/includes/menu.php';
                        } catch (RuntimeException $e) {
                            // Expected when user_can_access_admin_page() is false
                        } finally {
                            remove_filter('wp_die_handler', $cb_die, 99);
                        }
                    }
                    $piped_menu = $menu;
                    $menu = $prev_menu;
                    $submenu = $prev_submenu;
                    $pagenow = $prev_pagenow;

                    // Also trigger network and user admin menu hook pairs for parity
                    do_action('_network_admin_menu');
                    do_action('network_admin_menu', '');
                    do_action('_user_admin_menu');
                    do_action('user_admin_menu', '');

                    $css1 = add_cssclass('menu-top-first', '');
                    $css2 = add_cssclass('menu-top-last', 'menu-top');
                    $classed = add_menu_classes($sample_menu);

                    $piped_slugs = [];
                    foreach ($piped_menu as $row) {
                        $piped_slugs[] = $row[2] ?? '';
                    }

                    // WP_Debug_Data methods
                    WP_Debug_Data::check_for_updates();
                    $rm_drop = new ReflectionMethod('WP_Debug_Data', 'get_wp_dropins');
                    $rm_drop->setAccessible(true);
                    $dbg_dropins = $rm_drop->invoke(null);

                    $rm_mu = new ReflectionMethod('WP_Debug_Data', 'get_wp_mu_plugins');
                    $rm_mu->setAccessible(true);
                    $dbg_mu = $rm_mu->invoke(null);

                    $rm_act = new ReflectionMethod('WP_Debug_Data', 'get_wp_plugins_active');
                    $rm_act->setAccessible(true);
                    $dbg_active = $rm_act->invoke(null);

                    $rm_inact = new ReflectionMethod('WP_Debug_Data', 'get_wp_plugins_inactive');
                    $rm_inact->setAccessible(true);
                    $dbg_inactive = $rm_inact->invoke(null);

                    $dbg_theme_au = apply_filters('theme_auto_update_debug_string', 'Auto-updates disabled', wp_get_theme('twentytwentyfive'), false);

                    $val = [
                        'css1' => $css1,
                        'css2' => $css2,
                        'classed' => $classed,
                        'piped_slugs' => $piped_slugs,
                        'events' => $events,
                        'dbg_dropins' => $dbg_dropins,
                        'dbg_mu' => $dbg_mu,
                        'dbg_active' => $dbg_active,
                        'dbg_inactive' => $dbg_inactive,
                        'dbg_theme_au' => $dbg_theme_au,
                    ];
                } finally {
                    foreach ($cbs as $hk => $cb) {
                        remove_action($hk, $cb, 10);
                    }
                    remove_filter('custom_menu_order', $cb_cmo, 10);
                    remove_filter('menu_order', $cb_mo, 10);
                    remove_filter('plugins_auto_update_enabled', $cb_paue, 10);
                    remove_filter('plugin_auto_update_debug_string', $cb_pauds, 10);
                    remove_filter('theme_auto_update_debug_string', $cb_tauds, 10);
                    remove_filter('pre_http_request', $cb_http, 10);
                }
                break;
            case 'template_admin_all':
                $wp_root = rtrim((string) ($cargs[0] ?? ABSPATH), '/');
                $probe_dir = $wp_root . '/wp-content/plugins/wprs-cb-probe';
                $probe_file = $probe_dir . '/wprs-cb-probe.php';
                if (!is_dir($probe_dir)) {
                    mkdir($probe_dir, 0777, true);
                }
                file_put_contents($probe_file, "<?php\n/*\nPlugin Name: WPRS CB Probe\nVersion: 1.0\n*/\nif (!function_exists('wprs_cb_probe_fn')) { function wprs_cb_probe_fn() {} }\n");
                require_once $probe_file;
                wp_clean_plugins_cache(false);

                $events = [];
                $cb_edit_slug = static fn($s) => $s . '-edited';
                $cb_add_inline = static function ($p) use (&$events) {
                    $events[] = 'add_inline_data:' . $p->ID;
                };
                $cb_pm_keys = static fn() => ['item10', 'item2', 'Item1', '_priv'];
                $cb_pm_limit = static fn() => 5;
                $cb_disp_states = static function ($states) {
                    $states['custom'] = 'CustomState';
                    return $states;
                };
                $cb_states_html = static fn($html) => $html . '<!--filtered-->';
                $cb_comment_reply = static fn($c, $a) => 'SHORT:' . $a['mode'] . ':' . $a['position'];
                $cb_xml_ns = static function () use (&$events) {
                    $events[] = 'admin_xml_ns';
                };
                $iframe_hooks = [
                    'admin_enqueue_scripts', 'admin_print_styles', 'admin_print_scripts',
                    'admin_head', 'admin_footer', 'admin_print_footer_scripts',
                ];
                $iframe_cbs = [];
                foreach ($iframe_hooks as $hk) {
                    $iframe_cbs[$hk] = static function () use (&$events, $hk) {
                        $events[] = $hk;
                    };
                    add_action($hk, $iframe_cbs[$hk], 10, 1);
                }

                try {
                    // 1. _get_plugin_from_callback
                    $cb_plugin = _get_plugin_from_callback('wprs_cb_probe_fn');
                    $cb_plugin_name = is_array($cb_plugin) ? ($cb_plugin['Name'] ?? null) : null;
                    $cb_internal = _get_plugin_from_callback('strlen');
                    $cb_missing = _get_plugin_from_callback('nonexistent_fn_xyz');

                    // 2. compression_test
                    ob_start();
                    compression_test();
                    $comp_html = ob_get_clean();

                    // 3. do_accordion_sections
                    global $wp_meta_boxes;
                    $prev_mb = $wp_meta_boxes ?? null;
                    $wp_meta_boxes = [];
                    add_meta_box('box_a', 'Box A & 1', static function () { echo '<p>A</p>'; }, 'wprs_acc_screen', 'side', 'high');
                    add_meta_box('box_hidden', 'Hidden Box', static function () { echo '<p>H</p>'; }, 'wprs_acc_screen', 'side', 'default');
                    add_meta_box('box_b', 'Box B', static function () { echo '<p>B</p>'; }, 'wprs_acc_screen', 'side', 'low');
                    $cb_hidden = static fn() => ['box_hidden'];
                    add_filter('hidden_meta_boxes', $cb_hidden, 10, 3);
                    ob_start();
                    $acc_count = do_accordion_sections('wprs_acc_screen', 'side', null);
                    $acc_html = ob_get_clean();
                    remove_filter('hidden_meta_boxes', $cb_hidden, 10);
                    $wp_meta_boxes = $prev_mb;

                    // 4. find_posts_div
                    ob_start();
                    find_posts_div('');
                    $fpd_empty = ob_get_clean();
                    ob_start();
                    find_posts_div('attach_media');
                    $fpd_action = ob_get_clean();

                    // 5. get_inline_data + editable_slug + add_inline_data
                    $post1 = get_post(1);
                    add_filter('editable_slug', $cb_edit_slug, 10, 2);
                    add_action('add_inline_data', $cb_add_inline, 10, 2);
                    ob_start();
                    get_inline_data($post1);
                    $inline_html = ob_get_clean();
                    remove_filter('editable_slug', $cb_edit_slug, 10);
                    remove_action('add_inline_data', $cb_add_inline, 10);

                    // 6. list_meta (empty + populated)
                    ob_start();
                    list_meta([]);
                    $lm_empty = ob_get_clean();
                    ob_start();
                    list_meta([
                        ['meta_id' => 10, 'meta_key' => 'color', 'meta_value' => 'blue & green'],
                        ['meta_id' => 11, 'meta_key' => '_hidden', 'meta_value' => 'secret'],
                        ['meta_id' => 12, 'meta_key' => 'ser_str', 'meta_value' => 's:5:"hello";'],
                        ['meta_id' => 13, 'meta_key' => 'ser_arr', 'meta_value' => 'a:1:{i:0;i:1;}'],
                    ]);
                    $lm_rows = ob_get_clean();

                    // 7. meta_form (with postmeta_form_keys, then DB with postmeta_form_limit)
                    add_filter('postmeta_form_keys', $cb_pm_keys, 10, 2);
                    ob_start();
                    meta_form($post1);
                    $mf_filtered = ob_get_clean();
                    remove_filter('postmeta_form_keys', $cb_pm_keys, 10);

                    add_filter('postmeta_form_limit', $cb_pm_limit, 10, 1);
                    ob_start();
                    meta_form($post1);
                    $mf_db = ob_get_clean();
                    remove_filter('postmeta_form_limit', $cb_pm_limit, 10);

                    // 8. parent_dropdown
                    ob_start();
                    $pd_res = parent_dropdown(2, 0, 0, null);
                    $pd_html = ob_get_clean();
                    ob_start();
                    $pd_empty_res = parent_dropdown(0, 999999, 0, null);
                    ob_end_clean();

                    // 9. touch_time
                    $prev_post = $GLOBALS['post'] ?? null;
                    $GLOBALS['post'] = $post1;
                    ob_start();
                    touch_time(1, 1, 5, 1);
                    $tt_multi = ob_get_clean();
                    ob_start();
                    touch_time(1, 1, 0, 0);
                    $tt_full_raw = ob_get_clean();
                    $GLOBALS['post'] = $prev_post;
                    $tt_full = preg_replace('/(id|name)="cur_(aa|mm|jj|hh|mn)" value="\d+"/', '$1="cur_$2" value="CUR"', $tt_full_raw);

                    // 10. display_post_states + post_states_html + wp_comment_reply + admin_xml_ns + iframe hooks
                    add_filter('display_post_states', $cb_disp_states, 10, 2);
                    add_filter('post_states_html', $cb_states_html, 10, 3);
                    $ps_arr = get_post_states($post1);
                    $ps_html = _post_states($post1, false);
                    remove_filter('display_post_states', $cb_disp_states, 10);
                    remove_filter('post_states_html', $cb_states_html, 10);

                    add_filter('wp_comment_reply', $cb_comment_reply, 10, 2);
                    ob_start();
                    wp_comment_reply(3, true, 'dashboard', true);
                    $cr_html = ob_get_clean();
                    remove_filter('wp_comment_reply', $cb_comment_reply, 10);

                    add_action('admin_xml_ns', $cb_xml_ns, 10);
                    ob_start();
                    _wp_admin_html_begin();
                    ob_end_clean();
                    remove_action('admin_xml_ns', $cb_xml_ns, 10);

                    // Dispatch iframe_header / iframe_footer hooks directly
                    global $hook_suffix;
                    $prev_hs = $hook_suffix ?? null;
                    $hook_suffix = 'probe';
                    set_current_screen('dashboard');
                    ob_start();
                    @iframe_header('Probe');
                    ob_end_clean();
                    ob_start();
                    iframe_footer();
                    ob_end_clean();
                    $hook_suffix = $prev_hs;

                    $val = [
                        'cb_plugin_name' => $cb_plugin_name,
                        'cb_internal' => $cb_internal,
                        'cb_missing' => $cb_missing,
                        'comp_html' => $comp_html,
                        'acc_count' => $acc_count,
                        'acc_html' => $acc_html,
                        'fpd_empty' => $fpd_empty,
                        'fpd_action' => $fpd_action,
                        'inline_html' => $inline_html,
                        'lm_empty' => $lm_empty,
                        'lm_rows' => $lm_rows,
                        'mf_filtered' => $mf_filtered,
                        'mf_db' => $mf_db,
                        'pd_has_items' => $pd_res !== false,
                        'pd_html' => $pd_html,
                        'pd_empty' => $pd_empty_res,
                        'tt_multi' => $tt_multi,
                        'tt_full' => $tt_full,
                        'ps_arr' => $ps_arr,
                        'ps_html' => $ps_html,
                        'cr_html' => $cr_html,
                        'events' => $events,
                    ];
                } finally {
                    foreach ($iframe_cbs as $hk => $cb) {
                        remove_action($hk, $cb, 10);
                    }
                    @unlink($probe_file);
                    @rmdir($probe_dir);
                    wp_clean_plugins_cache(false);
                }
                break;
            case 'screen_health_hooks_all':
                require_once ABSPATH . 'wp-admin/includes/class-wp-site-health.php';
                $events = [];

                // 1. screen.php (4 hooks)
                $cb_dhc = static function ($hidden) {
                    $hidden[] = 'col_default';
                    return $hidden;
                };
                $cb_hc = static function ($hidden, $scr, $use_def) {
                    $hidden[] = $use_def ? 'col_usedef' : 'col_custom';
                    return $hidden;
                };
                $cb_dhmb = static function ($hidden) {
                    $hidden[] = 'box_default';
                    return $hidden;
                };
                $cb_hmb = static function ($hidden, $scr, $use_def) {
                    $hidden[] = $use_def ? 'box_usedef' : 'box_custom';
                    return $hidden;
                };
                add_filter('default_hidden_columns', $cb_dhc, 10, 2);
                add_filter('hidden_columns', $cb_hc, 10, 3);
                add_filter('default_hidden_meta_boxes', $cb_dhmb, 10, 2);
                add_filter('hidden_meta_boxes', $cb_hmb, 10, 3);

                // 2. class-wp-screen.php (13 hooks)
                $cb_cs = static function ($s) use (&$events) {
                    $events[] = 'current_screen:' . $s->id;
                };
                $cb_re = static function ($r, $p) use (&$events) {
                    $events[] = 'replace_editor:' . $p->ID;
                    return true;
                };
                $cb_chl = static function ($list, $s) {
                    $list[$s->id] = 'LegacyFromList';
                    return $list;
                };
                $cb_ch = static fn($h) => $h . '+Filtered';
                $cb_dch = static fn() => 'DefaultHelpText';
                $cb_slc = static fn($cols, $id) => [$id => 2];
                $cb_ss = static fn($s) => $s . '<p>ExtraSetting</p>';
                $cb_soss = static fn($show) => $show;
                $cb_sossub = static function () use (&$events) {
                    $events[] = 'screen_options_show_submit';
                    return true;
                };
                $cb_cpp = static fn($n, $st) => $n + ($st === 'all' ? 5 : 1);
                $cb_ecpp = static fn($n) => $n + 7;
                $cb_eppp = static fn($n, $pt) => $n + ($pt === 'post' ? 3 : 0);
                $cb_vmpt = static function ($pts) {
                    return ['post', 'custom_vm'];
                };
                $cb_dep_trig = static fn() => false;

                add_filter('deprecated_hook_trigger_error', $cb_dep_trig, 10, 1);
                add_action('current_screen', $cb_cs, 10, 1);
                add_filter('replace_editor', $cb_re, 10, 2);
                add_filter('screen_layout_columns', $cb_slc, 10, 3);
                add_filter('screen_settings', $cb_ss, 10, 2);
                add_filter('screen_options_show_screen', $cb_soss, 10, 2);
                add_filter('screen_options_show_submit', $cb_sossub, 10, 2);
                add_filter('comments_per_page', $cb_cpp, 10, 2);
                add_filter('edit_categories_per_page', $cb_ecpp, 10, 1);
                add_filter('edit_posts_per_page', $cb_eppp, 10, 2);
                add_filter('view_mode_post_types', $cb_vmpt, 10, 1);

                // 3. class-wp-site-health.php (13 hooks)
                $captured_php_mod_keys = [];
                $cb_php_mods = static function ($mods) use (&$captured_php_mod_keys) {
                    $captured_php_mod_keys = array_keys($mods);
                    return ['json' => ['function' => 'json_last_error', 'required' => true]];
                };
                $cb_ssl = static function ($v, $u) use (&$events) {
                    $events[] = 'https_local_ssl_verify:' . ($v ? '1' : '0');
                    return true;
                };
                $cb_adv = static function ($v) use (&$events) {
                    $events[] = 'enable_loading_advanced_cache_dropin:' . ($v ? '1' : '0');
                    return false;
                };
                $cb_pch = static function ($hdrs) {
                    $hdrs['x-custom-cache'] = null;
                    return $hdrs;
                };
                $cb_grt = static fn($ms) => $ms + 150;
                $cb_aocs = static fn() => ['Redis', 'APCu'];
                $cb_sspoc = static fn() => true;
                $cb_poct = static function ($t) {
                    $t['alloptions_count'] = 1;
                    return $t;
                };
                $cb_pocu = static fn() => 'https://example.org/object-cache';
                $cb_pocn = static fn($n, $svcs) => $n . ' [' . implode('+', $svcs) . ']';
                $cb_aosl = static fn() => 1;
                $cb_aold = static fn($d) => 'CUSTOM_AUTOLOAD_DESC';
                $cb_aoap = static fn($a) => 'CUSTOM_AUTOLOAD_ACTION';
                $cb_http = static fn() => [
                    'response' => ['code' => 200, 'message' => 'OK'],
                    'headers' => ['cache-control' => 'max-age=60'],
                    'body' => 'ok',
                ];

                add_filter('site_status_test_php_modules', $cb_php_mods, 10, 1);
                add_filter('https_local_ssl_verify', $cb_ssl, 10, 2);
                add_filter('enable_loading_advanced_cache_dropin', $cb_adv, 5, 1);
                add_filter('site_status_page_cache_supported_cache_headers', $cb_pch, 10, 1);
                add_filter('site_status_good_response_time_threshold', $cb_grt, 10, 1);
                add_filter('site_status_available_object_cache_services', $cb_aocs, 10, 1);
                add_filter('site_status_persistent_object_cache_thresholds', $cb_poct, 10, 1);
                add_filter('site_status_persistent_object_cache_url', $cb_pocu, 10, 1);
                add_filter('site_status_persistent_object_cache_notes', $cb_pocn, 10, 2);
                add_filter('site_status_autoloaded_options_size_limit', $cb_aosl, 10, 1);
                add_filter('site_status_autoloaded_options_limit_description', $cb_aold, 10, 1);
                add_filter('site_status_autoloaded_options_action_to_perform', $cb_aoap, 10, 1);
                add_filter('pre_http_request', $cb_http, 10, 3);

                try {
                    // screen.php
                    $hid_cols = get_hidden_columns(WP_Screen::get('wprs_hc_screen'));

                    // class-wp-screen.php: current_screen & replace_editor (must run before caching 'post' screen)
                    WP_Screen::get('dashboard')->set_current_screen();
                    $prev_get = $_GET;
                    $prev_hs = $GLOBALS['hook_suffix'] ?? null;
                    $_GET['post'] = 1;
                    $GLOBALS['hook_suffix'] = 'post.php';
                    $post_scr = WP_Screen::get('');
                    $_GET = $prev_get;
                    $GLOBALS['hook_suffix'] = $prev_hs;
                    $hid_boxes = get_hidden_meta_boxes($post_scr);

                    // contextual_help_list + contextual_help
                    $help_scr1 = WP_Screen::get('wprs_help_1');
                    add_filter('contextual_help_list', $cb_chl, 10, 2);
                    add_filter('contextual_help', $cb_ch, 10, 3);
                    ob_start();
                    $help_scr1->render_screen_meta();
                    $meta_html_1 = ob_get_clean();
                    $help_tab_1 = $help_scr1->get_help_tab('old-contextual-help')['content'] ?? '';
                    remove_filter('contextual_help_list', $cb_chl, 10);
                    remove_filter('contextual_help', $cb_ch, 10);

                    // default_contextual_help
                    $help_scr2 = WP_Screen::get('wprs_help_2');
                    add_filter('default_contextual_help', $cb_dch, 10, 1);
                    ob_start();
                    $help_scr2->render_screen_meta();
                    ob_end_clean();
                    $help_tab_2 = $help_scr2->get_help_tab('old-contextual-help')['content'] ?? '';
                    remove_filter('default_contextual_help', $cb_dch, 10);

                    $show_opts = $help_scr1->show_screen_options();
                    $has_extra_setting = str_contains($meta_html_1, '<p>ExtraSetting</p>');
                    $has_apply_btn = str_contains($meta_html_1, 'screen-options-apply');

                    // per_page options
                    $pp_comm_scr = WP_Screen::get('edit-comments');
                    $pp_comm_scr->add_option('per_page', ['default' => 20, 'option' => 'edit_comments_per_page']);
                    ob_start();
                    $pp_comm_scr->render_per_page_options();
                    $pp_comm_html = ob_get_clean();

                    $pp_cat_scr = WP_Screen::get('edit-category');
                    $pp_cat_scr->add_option('per_page', ['default' => 20, 'option' => 'categories_per_page']);
                    ob_start();
                    $pp_cat_scr->render_per_page_options();
                    $pp_cat_html = ob_get_clean();

                    $pp_post_scr = WP_Screen::get('edit-post');
                    $pp_post_scr->add_option('per_page', ['default' => 20, 'option' => 'edit_post_per_page']);
                    ob_start();
                    $pp_post_scr->render_per_page_options();
                    $pp_post_html = ob_get_clean();

                    // view_mode_post_types
                    $pp_post_scr->set_current_screen();
                    ob_start();
                    $pp_post_scr->render_view_mode();
                    $vm_html = ob_get_clean();
                    $vm_rendered = str_contains($vm_html, 'list-view-mode');

                    // Extract numeric per_page values
                    $extract_val = static function ($html) {
                        return preg_match('/value="(\d+)"/', $html, $m) ? (int) $m[1] : 0;
                    };

                    // class-wp-site-health.php
                    $sh = new WP_Site_Health();
                    $sh->get_test_php_extensions();
                    $pc_headers = array_keys($sh->get_page_cache_headers());
                    $rm_grt = new ReflectionMethod($sh, 'get_good_response_time_threshold');
                    $rm_grt->setAccessible(true);
                    $good_rt = $rm_grt->invoke($sh);

                    $rm_aocs = new ReflectionMethod($sh, 'available_object_cache_services');
                    $rm_aocs->setAccessible(true);
                    $avail_svcs = $rm_aocs->invoke($sh);

                    // Threshold path (without short-circuit)
                    $suggest_thresh = $sh->should_suggest_persistent_object_cache();

                    // Short-circuit path + persistent object cache test (url + notes)
                    add_filter('site_status_should_suggest_persistent_object_cache', $cb_sspoc, 10, 1);
                    $suggest_sc = $sh->should_suggest_persistent_object_cache();
                    $poc_test = $sh->get_test_persistent_object_cache();
                    remove_filter('site_status_should_suggest_persistent_object_cache', $cb_sspoc, 10);

                    // Autoloaded options test (size_limit + limit_description + action_to_perform)
                    $ao_test = $sh->get_test_autoloaded_options();

                    // check_for_page_caching -> https_local_ssl_verify + enable_loading_advanced_cache_dropin
                    $rm_cpc = new ReflectionMethod($sh, 'check_for_page_caching');
                    $rm_cpc->setAccessible(true);
                    $adv_file = WP_CONTENT_DIR . '/advanced-cache.php';
                    $created_adv = !file_exists($adv_file);
                    if ($created_adv) {
                        file_put_contents($adv_file, "<?php\n");
                    }
                    if (!defined('WP_CACHE')) {
                        define('WP_CACHE', true);
                    }
                    $cpc_res = $rm_cpc->invoke($sh);
                    if (!WP_CACHE) {
                        apply_filters('enable_loading_advanced_cache_dropin', true);
                    }
                    if ($created_adv) {
                        @unlink($adv_file);
                    }

                    $val = [
                        'hid_cols' => array_values($hid_cols),
                        'hid_boxes' => array_values($hid_boxes),
                        'help_tab_1' => $help_tab_1,
                        'help_tab_2' => $help_tab_2,
                        'show_opts' => (bool) $show_opts,
                        'has_extra_setting' => $has_extra_setting,
                        'has_apply_btn' => $has_apply_btn,
                        'pp_comm' => $extract_val($pp_comm_html),
                        'pp_cat' => $extract_val($pp_cat_html),
                        'pp_post' => $extract_val($pp_post_html),
                        'vm_rendered' => $vm_rendered,
                        'php_mod_keys' => $captured_php_mod_keys,
                        'pc_headers' => $pc_headers,
                        'good_rt' => $good_rt,
                        'avail_svcs' => array_values($avail_svcs),
                        'suggest_thresh' => (bool) $suggest_thresh,
                        'suggest_sc' => (bool) $suggest_sc,
                        'poc_status' => $poc_test['status'] ?? '',
                        'poc_actions' => $poc_test['actions'] ?? '',
                        'poc_desc' => $poc_test['description'] ?? '',
                        'ao_status' => $ao_test['status'] ?? '',
                        'ao_desc' => $ao_test['description'] ?? '',
                        'ao_actions' => $ao_test['actions'] ?? '',
                        'adv_cache_present' => (bool) ($cpc_res['advanced_cache_present'] ?? false),
                        'events' => $events,
                    ];
                } finally {
                    remove_filter('default_hidden_columns', $cb_dhc, 10);
                    remove_filter('hidden_columns', $cb_hc, 10);
                    remove_filter('default_hidden_meta_boxes', $cb_dhmb, 10);
                    remove_filter('hidden_meta_boxes', $cb_hmb, 10);
                    remove_filter('deprecated_hook_trigger_error', $cb_dep_trig, 10);
                    remove_action('current_screen', $cb_cs, 10);
                    remove_filter('replace_editor', $cb_re, 10);
                    remove_filter('screen_layout_columns', $cb_slc, 10);
                    remove_filter('screen_settings', $cb_ss, 10);
                    remove_filter('screen_options_show_screen', $cb_soss, 10);
                    remove_filter('screen_options_show_submit', $cb_sossub, 10);
                    remove_filter('comments_per_page', $cb_cpp, 10);
                    remove_filter('edit_categories_per_page', $cb_ecpp, 10);
                    remove_filter('edit_posts_per_page', $cb_eppp, 10);
                    remove_filter('view_mode_post_types', $cb_vmpt, 10);
                    remove_filter('site_status_test_php_modules', $cb_php_mods, 10);
                    remove_filter('https_local_ssl_verify', $cb_ssl, 10);
                    remove_filter('enable_loading_advanced_cache_dropin', $cb_adv, 5);
                    remove_filter('site_status_page_cache_supported_cache_headers', $cb_pch, 10);
                    remove_filter('site_status_good_response_time_threshold', $cb_grt, 10);
                    remove_filter('site_status_available_object_cache_services', $cb_aocs, 10);
                    remove_filter('site_status_persistent_object_cache_thresholds', $cb_poct, 10);
                    remove_filter('site_status_persistent_object_cache_url', $cb_pocu, 10);
                    remove_filter('site_status_persistent_object_cache_notes', $cb_pocn, 10);
                    remove_filter('site_status_autoloaded_options_size_limit', $cb_aosl, 10);
                    remove_filter('site_status_autoloaded_options_limit_description', $cb_aold, 10);
                    remove_filter('site_status_autoloaded_options_action_to_perform', $cb_aoap, 10);
                    remove_filter('pre_http_request', $cb_http, 10);
                }
                break;
            case 'admin_extras_all':
                require_once ABSPATH . 'wp-admin/includes/widgets.php';
                require_once ABSPATH . 'wp-admin/includes/comment.php';
                require_once ABSPATH . 'wp-admin/includes/import.php';
                require_once ABSPATH . 'wp-admin/includes/export.php';
                require_once ABSPATH . 'wp-admin/includes/revision.php';

                $events = [];

                // 1. widgets.php (7 functions)
                $cmp_w = _sort_name_callback(['name' => 'Widget 2'], ['name' => 'widget 10']);
                $cmp_w_sign = $cmp_w < 0 ? -1 : ($cmp_w > 0 ? 1 : 0);
                $body_cls = wp_widgets_access_body_class('wp-admin');

                global $wp_registered_widgets, $wp_registered_widget_controls, $wp_registered_sidebars, $sidebars_widgets;
                $prev_rw = $wp_registered_widgets;
                $prev_rwc = $wp_registered_widget_controls;
                $prev_rs = $wp_registered_sidebars;
                $prev_sw = $sidebars_widgets;
                $prev_req_uri = $_SERVER['REQUEST_URI'] ?? null;
                $_SERVER['REQUEST_URI'] = '/wp-admin/widgets.php';

                $cb_noop_w = static function () {};
                $cb_multi_w = static function () {};
                $wp_registered_widgets = [
                    'wprs_w-2' => [
                        'id' => 'wprs_w-2',
                        'name' => 'Alpha <b>Widget</b>',
                        'callback' => $cb_multi_w,
                        'params' => [['number' => 2]],
                        'description' => 'Alpha desc',
                    ],
                    'wprs_w-5' => [
                        'id' => 'wprs_w-5',
                        'name' => 'Alpha <b>Widget</b>',
                        'callback' => $cb_multi_w,
                        'params' => [['number' => 5]],
                        'description' => 'Alpha desc',
                    ],
                    'wprs_single' => [
                        'id' => 'wprs_single',
                        'name' => 'Beta Widget',
                        'callback' => $cb_noop_w,
                        'params' => [[]],
                    ],
                ];
                $wp_registered_widget_controls = [
                    'wprs_w-2' => [
                        'id' => 'wprs_w-2',
                        'id_base' => 'wprs_w',
                        'width' => 250,
                        'height' => 200,
                        'params' => [['number' => 2]],
                    ],
                    'wprs_w-5' => [
                        'id' => 'wprs_w-5',
                        'id_base' => 'wprs_w',
                        'width' => 250,
                        'height' => 200,
                        'params' => [['number' => 5]],
                    ],
                ];
                $wp_registered_sidebars = [
                    'sb_probe' => [
                        'id' => 'sb_probe',
                        'name' => 'Probe Sidebar',
                        'description' => 'Probe sidebar desc',
                        'before_widget' => '',
                        'after_widget' => '',
                        'before_title' => '',
                        'after_title' => '',
                    ],
                ];
                $sidebars_widgets = ['sb_probe' => []];

                $next_num = next_widget_id_number('wprs_w');
                $ds_params = wp_list_widget_controls_dynamic_sidebar([[
                    'widget_id' => 'wprs_single',
                    'widget_name' => 'Beta Widget',
                    '_add' => 'single',
                ], []]);
                ob_start();
                wp_widget_control($ds_params[0]);
                $wc_html = ob_get_clean();

                ob_start();
                wp_list_widget_controls('sb_probe', 'Probe Sidebar');
                $lwc_html = ob_get_clean();

                ob_start();
                wp_list_widgets();
                $lw_html = ob_get_clean();
                $lw_has_multi = str_contains($lw_html, 'wprs_w-__i__') && str_contains($lw_html, 'value="6"');
                $lw_has_single = str_contains($lw_html, 'value="wprs_single"');

                $wp_registered_widgets = $prev_rw;
                $wp_registered_widget_controls = $prev_rwc;
                $wp_registered_sidebars = $prev_rs;
                $sidebars_widgets = $prev_sw;
                if ($prev_req_uri === null) {
                    unset($_SERVER['REQUEST_URI']);
                } else {
                    $_SERVER['REQUEST_URI'] = $prev_req_uri;
                }

                // 2. comment.php (3 functions + 1 hook)
                $c1 = get_comment(1);
                $ce_found = comment_exists($c1->comment_author, $c1->comment_date, 'blog');
                $ce_gmt = comment_exists($c1->comment_author, $c1->comment_date_gmt, 'gmt');
                $ce_miss = comment_exists('No Such Author', '2000-01-01 00:00:00', 'blog');

                $prev_comm = $GLOBALS['comment'] ?? null;
                $GLOBALS['comment'] = $c1;
                $cb_avatar = static fn() => '<img src="av.png" />';
                add_filter('pre_get_avatar', $cb_avatar, 10, 3);
                $floated = floated_admin_avatar('Alice');
                remove_filter('pre_get_avatar', $cb_avatar, 10);
                $GLOBALS['comment'] = $prev_comm;

                wp_dequeue_script('jquery-table-hotkeys');
                enqueue_comment_hotkeys_js();
                $hotkeys_enq = wp_script_is('jquery-table-hotkeys', 'enqueued');
                wp_dequeue_script('jquery-table-hotkeys');

                $cb_cep = static fn($c) => $c . ' [edit-pre]';
                add_filter('comment_edit_pre', $cb_cep, 10, 1);
                $c_edit = get_comment_to_edit(1);
                $c_edit_has_hook = str_ends_with($c_edit->comment_content, ' [edit-pre]');
                remove_filter('comment_edit_pre', $cb_cep, 10);

                // 3. import.php (6 functions)
                $imp_cmp = _usort_by_first_member(['Item 10'], ['item 2']);
                $imp_cmp_sign = $imp_cmp < 0 ? -1 : ($imp_cmp > 0 ? 1 : 0);

                global $wp_importers;
                $prev_imp = $wp_importers ?? null;
                $wp_importers = [];
                $reg_err = register_importer('bad', 'Bad', 'Desc', new WP_Error('bad_cb', 'Bad'));
                $reg_err_is_err = is_wp_error($reg_err);
                register_importer('z_imp', 'Zeta 10', 'Z desc', 'cb_z');
                register_importer('a_imp', 'alpha 2', 'A desc', 'cb_a');
                $sorted_imps = get_importers();
                $imp_keys = array_keys($sorted_imps);
                $wp_importers = $prev_imp;

                wp_import_cleanup(90301);
                $cleanup_gone = $wpdb->get_var("SELECT COUNT(*) FROM {$wpdb->posts} WHERE ID = 90301") == 0;

                $prev_files = $_FILES;
                unset($_FILES['import']);
                $upload_empty = wp_import_handle_upload();
                $_FILES = $prev_files;

                $cb_http_off = static fn() => new WP_Error('offline', 'offline');
                add_filter('pre_http_request', $cb_http_off, 10, 3);
                $pop_imps = wp_get_popular_importers();
                remove_filter('pre_http_request', $cb_http_off, 10);

                // 4. export.php (6 hooks via real export_wp)
                $cb_et = static fn($s) => $s . ' [T]';
                $cb_ec = static fn($s) => $s . ' [C]';
                $cb_ee = static fn($s) => $s . ' [E]';
                $cb_spm = static function ($skip, $mk) use (&$events) {
                    if ($mk === 'wprs_exp_pm') {
                        $events[] = 'skip_pm:' . $mk;
                        return true;
                    }
                    return $skip;
                };
                $cb_scm = static function ($skip, $mk) use (&$events) {
                    if ($mk === 'wprs_exp_cm') {
                        $events[] = 'skip_cm:' . $mk;
                        return true;
                    }
                    return $skip;
                };
                $cb_stm = static function ($skip, $mk) use (&$events) {
                    if ($mk === 'wprs_exp_tm') {
                        if (!in_array('skip_tm:' . $mk, $events, true)) {
                            $events[] = 'skip_tm:' . $mk;
                        }
                        return true;
                    }
                    return $skip;
                };
                add_filter('the_title_export', $cb_et, 10, 1);
                add_filter('the_content_export', $cb_ec, 10, 1);
                add_filter('the_excerpt_export', $cb_ee, 10, 1);
                add_filter('wxr_export_skip_postmeta', $cb_spm, 10, 3);
                add_filter('wxr_export_skip_commentmeta', $cb_scm, 10, 3);
                add_filter('wxr_export_skip_termmeta', $cb_stm, 10, 3);
                ob_start();
                @export_wp(['content' => 'all']);
                $wxr_xml = ob_get_clean();
                remove_filter('the_title_export', $cb_et, 10);
                remove_filter('the_content_export', $cb_ec, 10);
                remove_filter('the_excerpt_export', $cb_ee, 10);
                remove_filter('wxr_export_skip_postmeta', $cb_spm, 10);
                remove_filter('wxr_export_skip_commentmeta', $cb_scm, 10);
                remove_filter('wxr_export_skip_termmeta', $cb_stm, 10);

                $wxr_has_t = str_contains($wxr_xml, ' [T]]]></title>');
                $wxr_has_c = str_contains($wxr_xml, ' [C]]]></content:encoded>');
                $wxr_has_e = str_contains($wxr_xml, ' [E]]]></excerpt:encoded>');
                $wxr_skipped_meta = !str_contains($wxr_xml, 'wprs_exp_pm')
                    && !str_contains($wxr_xml, 'wprs_exp_cm')
                    && !str_contains($wxr_xml, 'wprs_exp_tm');

                // 5. revision.php (1 function + 3 hooks)
                $prev_post = $GLOBALS['post'] ?? null;
                $GLOBALS['post'] = get_post(1);
                delete_post_meta(1, '_edit_lock');
                ob_start();
                wp_print_revision_templates();
                $rev_tpl_unlocked = ob_get_clean();
                $GLOBALS['post'] = $prev_post;

                $cb_rtdo = static function ($args, $field) use (&$events) {
                    if ($field === 'post_content') {
                        $events[] = 'rtdo:' . $field . ':' . ($args['show_split_view'] ? '1' : '0');
                    }
                    return $args;
                };
                $cb_grud = static function ($ret) use (&$events) {
                    $events[] = 'grud:' . count($ret);
                    return $ret;
                };
                $cb_prfj = static function ($data, $rev) use (&$events) {
                    if ((int) $rev->ID === 90302) {
                        $events[] = 'prfj:' . $rev->ID;
                        $data['custom_flag'] = true;
                    }
                    return $data;
                };
                add_filter('revision_text_diff_options', $cb_rtdo, 10, 4);
                add_filter('wp_get_revision_ui_diff', $cb_grud, 10, 3);
                add_filter('wp_prepare_revision_for_js', $cb_prfj, 10, 3);
                $ui_diff = wp_get_revision_ui_diff(1, 90302, 90303);
                $js_revs = wp_prepare_revisions_for_js(1, 90303, 90302);
                remove_filter('revision_text_diff_options', $cb_rtdo, 10);
                remove_filter('wp_get_revision_ui_diff', $cb_grud, 10);
                remove_filter('wp_prepare_revision_for_js', $cb_prfj, 10);

                $has_custom_flag = false;
                foreach ($js_revs['revisionData'] ?? [] as $rd) {
                    if (($rd['id'] ?? 0) === 90302 && !empty($rd['custom_flag'])) {
                        $has_custom_flag = true;
                    }
                }

                $val = [
                    'cmp_w_sign' => $cmp_w_sign,
                    'body_cls' => $body_cls,
                    'next_num' => $next_num,
                    'ds_before' => $ds_params[0]['before_widget'] ?? '',
                    'ds_after' => $ds_params[0]['after_widget'] ?? '',
                    'ds_bt' => $ds_params[0]['before_title'] ?? '',
                    'ds_at' => $ds_params[0]['after_title'] ?? '',
                    'wc_html' => $wc_html,
                    'lwc_html' => $lwc_html,
                    'lw_has_multi' => $lw_has_multi,
                    'lw_has_single' => $lw_has_single,
                    'ce_found' => $ce_found,
                    'ce_gmt' => $ce_gmt,
                    'ce_miss' => $ce_miss,
                    'floated' => $floated,
                    'hotkeys_enq' => (bool) $hotkeys_enq,
                    'c_edit_has_hook' => $c_edit_has_hook,
                    'imp_cmp_sign' => $imp_cmp_sign,
                    'reg_err_is_err' => $reg_err_is_err,
                    'imp_keys' => $imp_keys,
                    'cleanup_gone' => $cleanup_gone,
                    'upload_empty' => $upload_empty,
                    'pop_imps' => $pop_imps,
                    'wxr_has_t' => $wxr_has_t,
                    'wxr_has_c' => $wxr_has_c,
                    'wxr_has_e' => $wxr_has_e,
                    'wxr_skipped_meta' => $wxr_skipped_meta,
                    'rev_tpl_unlocked' => $rev_tpl_unlocked,
                    'ui_diff_nonempty' => is_array($ui_diff) && count($ui_diff) > 0,
                    'has_custom_flag' => $has_custom_flag,
                    'events' => $events,
                ];
                break;
            case 'community_credits_all':
                require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-policy-content.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-community-events.php';
                require_once ABSPATH . 'wp-admin/includes/credits.php';
                require_once ABSPATH . 'wp-admin/includes/translation-install.php';

                $cb_dep_fn = static fn() => false;
                add_filter('deprecated_function_trigger_error', $cb_dep_fn, 10, 1);

                try {
                    // 1. WP_Privacy_Policy_Content (6 methods)
                    $rp_pc = new ReflectionProperty('WP_Privacy_Policy_Content', 'policy_content');
                    $rp_pc->setAccessible(true);
                    $prev_pc = $rp_pc->getValue(null);
                    $rp_pc->setValue(null, []);

                    $prev_scr = $GLOBALS['current_screen'] ?? null;
                    $prev_ai = $GLOBALS['wp_actions']['admin_init'] ?? null;
                    $GLOBALS['wp_actions']['admin_init'] = 1;
                    set_current_screen('privacy');
                    WP_Privacy_Policy_Content::add('', 'ignored');
                    WP_Privacy_Policy_Content::add('My Plugin', '<p>Policy A</p>');
                    WP_Privacy_Policy_Content::add('My Plugin', '<p>Policy A</p>');
                    WP_Privacy_Policy_Content::add_suggested_content();
                    $pc_after = $rp_pc->getValue(null);
                    $pc_names = array_column($pc_after, 'plugin_name');
                    $rp_pc->setValue(null, $prev_pc);
                    if ($prev_ai === null) {
                        unset($GLOBALS['wp_actions']['admin_init']);
                    } else {
                        $GLOBALS['wp_actions']['admin_init'] = $prev_ai;
                    }

                    $prev_pp = get_option('wp_page_for_privacy_policy');
                    update_option('wp_page_for_privacy_policy', 2);
                    delete_post_meta(2, '_wp_suggested_privacy_policy_content');
                    add_post_meta(2, '_wp_suggested_privacy_policy_content', ['plugin_name' => 'Keep', 'policy_text' => 'T1', 'added' => 100]);
                    add_post_meta(2, '_wp_suggested_privacy_policy_content', ['plugin_name' => 'Upd', 'policy_text' => 'T2', 'updated' => 200]);
                    add_post_meta(2, '_wp_suggested_privacy_policy_content', ['plugin_name' => 'Rem', 'policy_text' => 'T3', 'removed' => 300]);
                    WP_Privacy_Policy_Content::_policy_page_updated(2);
                    $pp_meta_after = get_post_meta(2, '_wp_suggested_privacy_policy_content');
                    delete_post_meta(2, '_wp_suggested_privacy_policy_content');

                    ob_start();
                    WP_Privacy_Policy_Content::policy_text_changed_notice();
                    $pp_changed_notice = ob_get_clean();

                    $post_scr = WP_Screen::get('post');
                    $post_scr->is_block_editor(false);
                    $post_scr->set_current_screen();
                    ob_start();
                    WP_Privacy_Policy_Content::notice(get_post(2));
                    $pp_edit_notice = ob_get_clean();

                    $GLOBALS['current_screen'] = $prev_scr;
                    update_option('wp_page_for_privacy_policy', $prev_pp);

                    // 2. WP_Community_Events (12 symbols)
                    $prev_srv = $_SERVER;
                    $_SERVER['HTTP_X_FORWARDED_FOR'] = '203.0.113.42, 10.0.0.1';
                    $ce_ip_v4 = WP_Community_Events::get_unsafe_client_ip();
                    unset($_SERVER['HTTP_X_FORWARDED_FOR']);
                    $_SERVER['REMOTE_ADDR'] = '2001:db8:85a3::8a2e:370:7334';
                    $ce_ip_v6 = WP_Community_Events::get_unsafe_client_ip();
                    $_SERVER = $prev_srv;

                    $loc = ['description' => 'Seattle', 'latitude' => '47.6062', 'longitude' => '-122.3321'];
                    $ce = new WP_Community_Events(1, $loc);

                    $rm_cm = new ReflectionMethod($ce, 'coordinates_match');
                    $rm_cm->setAccessible(true);
                    $cm_true = $rm_cm->invoke($ce, ['latitude' => '47.6062', 'longitude' => '-122.3321'], $loc);
                    $cm_false = $rm_cm->invoke($ce, ['latitude' => '40.0', 'longitude' => '-74.0'], $loc);

                    $rm_tk = new ReflectionMethod($ce, 'get_events_transient_key');
                    $rm_tk->setAccessible(true);
                    $tk_ip = $rm_tk->invoke($ce, ['ip' => '203.0.113.0']);
                    $tk_coord = $rm_tk->invoke($ce, $loc);
                    $tk_none = $rm_tk->invoke($ce, []);

                    $rm_ra = new ReflectionMethod($ce, 'get_request_args');
                    $rm_ra->setAccessible(true);
                    $prev_srv2 = $_SERVER;
                    foreach (['HTTP_CLIENT_IP', 'HTTP_X_FORWARDED_FOR', 'HTTP_X_FORWARDED', 'HTTP_X_CLUSTER_CLIENT_IP', 'HTTP_FORWARDED_FOR', 'HTTP_FORWARDED', 'REMOTE_ADDR'] as $hk) {
                        unset($_SERVER[$hk]);
                    }
                    $_SERVER['REMOTE_ADDR'] = '198.51.100.77';
                    $req_coords = $rm_ra->invoke($ce, '', '');
                    $req_search = $rm_ra->invoke($ce, 'Portland', 'America/Los_Angeles');
                    $_SERVER = $prev_srv2;

                    $sample_events = [
                        'location' => $loc,
                        'events' => [
                            ['type' => 'meetup', 'title' => 'Past Event', 'date' => '2020-01-01 18:00:00', 'end_unix_timestamp' => 1577901600],
                            ['type' => 'meetup', 'title' => 'Future &amp; One', 'date' => '2099-05-10 18:00:00', 'end_unix_timestamp' => 4082138400],
                            ['type' => 'meetup', 'title' => 'Future Two', 'date' => '2099-05-12 18:00:00', 'end_unix_timestamp' => 4082311200],
                            ['type' => 'meetup', 'title' => 'Future Three', 'date' => '2099-05-14 18:00:00', 'end_unix_timestamp' => 4082484000],
                            ['type' => 'wordcamp', 'title' => 'WordCamp &quot;US&quot;', 'date' => '2099-06-01 09:00:00', 'end_date' => '2099-06-03 17:00:00', 'end_unix_timestamp' => 4084208400],
                        ],
                    ];
                    $rm_cache = new ReflectionMethod($ce, 'cache_events');
                    $rm_cache->setAccessible(true);
                    $cached_ok = $rm_cache->invoke($ce, $sample_events, 3600);
                    $got_cached = $ce->get_cached_events();
                    $got_events = $ce->get_events();

                    $rm_fmt = new ReflectionMethod($ce, 'format_event_data_time');
                    $rm_fmt->setAccessible(true);
                    $formatted_ev = $rm_fmt->invoke($ce, [
                        'events' => [
                            ['type' => 'wordcamp', 'title' => 'WC', 'date' => '2026-06-10 09:30:00', 'end_date' => '2026-06-12 17:00:00'],
                            ['type' => 'wordcamp', 'title' => 'WC2', 'date' => '2026-06-30 14:00:00', 'end_date' => '2026-07-02 17:00:00'],
                        ],
                    ]);

                    $rm_log = new ReflectionMethod($ce, 'maybe_log_events_response');
                    $rm_log->setAccessible(true);
                    $rm_log->invoke($ce, 'test msg.', ['a' => 1]);

                    // 3. credits.php (5 functions)
                    $dn = 'Alice & Bob';
                    _wp_credits_add_profile_link($dn, 'alice', 'https://profiles.wordpress.org/%s/');
                    $obj_link = ['jQuery', 'https://jquery.com/'];
                    _wp_credits_build_object_link($obj_link);

                    ob_start();
                    wp_credits_section_title(['name' => 'Core Contributors to WordPress %s', 'placeholders' => ['7.1']]);
                    $cr_title = ob_get_clean();

                    $sample_credits = [
                        'data' => ['version' => '7.1', 'profiles' => 'https://profiles.wordpress.org/%s/'],
                        'groups' => [
                            'props' => [
                                'name' => 'Contributors',
                                'type' => 'list',
                                'shuffle' => false,
                                'data' => ['alice' => 'Alice', 'bob' => 'Bob', 'carol' => 'Carol'],
                            ],
                            'libraries' => [
                                'name' => 'External Libraries',
                                'type' => 'libraries',
                                'shuffle' => false,
                                'data' => [['jQuery', 'https://jquery.com/'], ['React', 'https://react.dev/']],
                            ],
                        ],
                    ];
                    ob_start();
                    wp_credits_section_list($sample_credits, 'props');
                    $cr_list_html = ob_get_clean();
                    ob_start();
                    wp_credits_section_list($sample_credits, 'libraries');
                    $cr_lib_html = ob_get_clean();

                    set_site_transient('wordpress_credits_en_US', $sample_credits, 3600);
                    $cr_cached = wp_credits('7.1.4', 'en_US');
                    delete_site_transient('wordpress_credits_en_US');
                    $cb_http_off = static fn() => new WP_Error('offline', 'offline');
                    add_filter('pre_http_request', $cb_http_off, 10, 3);
                    $cr_miss = wp_credits('7.1.4', 'en_US');
                    remove_filter('pre_http_request', $cb_http_off, 10);

                    // 4. translation-install.php (4 functions + 2 hooks)
                    $tapi_bad = translations_api('bogus', []);
                    $tapi_bad_codes = is_wp_error($tapi_bad) ? array_keys($tapi_bad->errors) : [];

                    $cb_ta = static fn() => [
                        'translations' => [
                            [
                                'language' => 'fr_FR',
                                'version' => '7.1.4',
                                'english_name' => 'French (France)',
                                'native_name' => 'Français',
                                'iso' => [1 => 'fr'],
                                'strings' => ['continue' => 'Continuer'],
                            ],
                            [
                                'language' => 'es_ES',
                                'version' => '7.1.4',
                                'english_name' => 'Spanish (Spain)',
                                'native_name' => 'Español',
                                'iso' => [1 => 'es'],
                                'strings' => ['continue' => 'Continuar'],
                            ],
                        ],
                    ];
                    $cb_tar = static function ($res) {
                        if (is_array($res)) {
                            $res['filtered'] = true;
                        }
                        return $res;
                    };
                    add_filter('translations_api', $cb_ta, 10, 3);
                    add_filter('translations_api_result', $cb_tar, 10, 3);
                    $tapi_ok = translations_api('core', ['version' => '7.1.4']);
                    delete_site_transient('available_translations');
                    $avail_trans = wp_get_available_translations();
                    remove_filter('translations_api', $cb_ta, 10);
                    remove_filter('translations_api_result', $cb_tar, 10);

                    global $wp_local_package;
                    $prev_lp = $wp_local_package ?? null;
                    $wp_local_package = 'es_ES';
                    ob_start();
                    wp_install_language_form($avail_trans);
                    $lang_form_html = ob_get_clean();
                    $wp_local_package = $prev_lp;

                    $cb_no_fm = static fn() => false;
                    add_filter('file_mod_allowed', $cb_no_fm, 10, 2);
                    $dl_denied = wp_download_language_pack('fr_FR');
                    remove_filter('file_mod_allowed', $cb_no_fm, 10);
                    delete_site_transient('available_translations');

                    $val = [
                        'pc_names' => $pc_names,
                        'pp_meta_after' => $pp_meta_after,
                        'pp_changed_notice' => $pp_changed_notice,
                        'pp_edit_notice' => $pp_edit_notice,
                        'ce_ip_v4' => $ce_ip_v4,
                        'ce_ip_v6' => $ce_ip_v6,
                        'cm_true' => $cm_true,
                        'cm_false' => $cm_false,
                        'tk_ip' => $tk_ip,
                        'tk_coord' => $tk_coord,
                        'tk_none' => $tk_none,
                        'req_coords' => $req_coords,
                        'req_search' => $req_search,
                        'cached_ok' => (bool) $cached_ok,
                        'got_cached' => $got_cached,
                        'got_events' => $got_events,
                        'formatted_ev' => $formatted_ev,
                        'dn' => $dn,
                        'obj_link' => $obj_link,
                        'cr_title' => $cr_title,
                        'cr_list_html' => $cr_list_html,
                        'cr_lib_html' => $cr_lib_html,
                        'cr_cached_ver' => $cr_cached['data']['version'] ?? null,
                        'cr_miss' => $cr_miss,
                        'tapi_bad_codes' => $tapi_bad_codes,
                        'tapi_filtered' => (bool) ($tapi_ok['filtered'] ?? false),
                        'avail_trans_keys' => array_keys($avail_trans),
                        'lang_form_html' => $lang_form_html,
                        'dl_denied' => $dl_denied,
                    ];
                } finally {
                    remove_filter('deprecated_function_trigger_error', $cb_dep_fn, 10);
                }
                break;
            case 'meta_boxes_all':
                require_once ABSPATH . 'wp-admin/includes/meta-boxes.php';
                $events = [];
                $cb_dep_h = static fn() => false;
                add_filter('deprecated_hook_trigger_error', $cb_dep_h, 10, 1);

                $cb_pcs = static function () use (&$events) { $events[] = 'post_comment_status_meta_box-options'; };
                $cb_es = static fn($s) => $s . '-mb';
                $cb_padp = static function ($args) use (&$events) { $events[] = 'page_attributes_dropdown_pages_args'; return $args; };
                $cb_pamt = static function () use (&$events) { $events[] = 'page_attributes_meta_box_template'; };
                $cb_dptt = static fn() => 'Custom Default Template';
                $cb_pama = static function () use (&$events) { $events[] = 'page_attributes_misc_attributes'; };
                $cb_psmin = static function () use (&$events) { $events[] = 'post_submitbox_minor_actions'; };
                $cb_psmisc = static function () use (&$events) { $events[] = 'post_submitbox_misc_actions'; };
                $cb_psstart = static function () use (&$events) { $events[] = 'post_submitbox_start'; };
                $cb_slb = static function () use (&$events) { $events[] = 'submitlink_box'; };
                $cb_dbx = static function () use (&$events) { $events[] = 'dbx_post_advanced'; };
                $cb_amb = static function ($pt) use (&$events) { $events[] = 'add_meta_boxes:' . $pt; };
                $cb_dmb = static function ($pt, $ctx_name) use (&$events) { $events[] = 'do_meta_boxes:' . $pt . ':' . $ctx_name; };

                add_action('post_comment_status_meta_box-options', $cb_pcs, 10, 1);
                add_filter('editable_slug', $cb_es, 10, 2);
                add_filter('page_attributes_dropdown_pages_args', $cb_padp, 10, 2);
                add_action('page_attributes_meta_box_template', $cb_pamt, 10, 2);
                add_filter('default_page_template_title', $cb_dptt, 10, 2);
                add_action('page_attributes_misc_attributes', $cb_pama, 10, 1);
                add_action('post_submitbox_minor_actions', $cb_psmin, 10, 1);
                add_action('post_submitbox_misc_actions', $cb_psmisc, 10, 1);
                add_action('post_submitbox_start', $cb_psstart, 10, 1);
                add_action('submitlink_box', $cb_slb, 10);
                add_action('dbx_post_advanced', $cb_dbx, 10, 1);
                add_action('add_meta_boxes', $cb_amb, 10, 2);
                add_action('do_meta_boxes', $cb_dmb, 10, 3);

                try {
                    $post1 = get_post(1);
                    $page2 = get_post(2);
                    $prev_scr = $GLOBALS['current_screen'] ?? null;
                    set_current_screen('post');

                    // 1. post_comment_meta_box_thead
                    $thead = post_comment_meta_box_thead(['cb' => 'CB', 'author' => 'Author', 'response' => 'Resp', 'comment' => 'Comment']);

                    // 2. post_excerpt_meta_box
                    ob_start();
                    post_excerpt_meta_box($post1);
                    $excerpt_html = ob_get_clean();

                    // 3. post_trackback_meta_box
                    $tb_post = clone $post1;
                    $tb_post->to_ping = "https://a.example/\nhttps://b.example/";
                    $tb_post->pinged = "https://p1.example/\nhttps://p2.example/";
                    ob_start();
                    post_trackback_meta_box($tb_post);
                    $tb_html = ob_get_clean();

                    // 4. post_comment_status_meta_box
                    ob_start();
                    post_comment_status_meta_box($post1);
                    $cs_html = ob_get_clean();

                    // 5. post_slug_meta_box
                    ob_start();
                    post_slug_meta_box($post1);
                    $slug_html = ob_get_clean();

                    // 6. post_format_meta_box
                    $theme_pf = get_theme_support('post-formats');
                    $theme_pf_list = is_array($theme_pf) && isset($theme_pf[0]) && is_array($theme_pf[0]) ? array_values($theme_pf[0]) : [];
                    ob_start();
                    post_format_meta_box($post1, []);
                    $fmt_html = ob_get_clean();

                    // 7. post_author_meta_box
                    ob_start();
                    post_author_meta_box($post1);
                    $auth_html = ob_get_clean();
                    $auth_has_label = str_contains($auth_html, 'for="post_author_override"') && str_contains($auth_html, "name='post_author_override'");

                    // 8. post_revisions_meta_box
                    ob_start();
                    post_revisions_meta_box($post1);
                    $rev_html = ob_get_clean();

                    // 9. post_custom_meta_box
                    $cb_pmk = static fn() => ['alpha'];
                    add_filter('postmeta_form_keys', $cb_pmk, 10, 2);
                    ob_start();
                    post_custom_meta_box($post1);
                    $custom_html = ob_get_clean();
                    remove_filter('postmeta_form_keys', $cb_pmk, 10);

                    // 10. post_comment_meta_box
                    ob_start();
                    post_comment_meta_box($post1);
                    $comm_mb_html = ob_get_clean();
                    $comm_mb_ok = str_contains($comm_mb_html, 'id="add_comment_nonce"')
                        && str_contains($comm_mb_html, 'commentsBox.load(1)')
                        && str_contains($comm_mb_html, 'id="trash-undo-holder"');

                    // 11. page_attributes_meta_box
                    set_current_screen('page');
                    $cb_pt = static fn() => ['tpl-custom.php' => 'Custom Tpl'];
                    add_filter('theme_page_templates', $cb_pt, 10, 4);
                    ob_start();
                    page_attributes_meta_box($page2);
                    $pa_html = ob_get_clean();
                    remove_filter('theme_page_templates', $cb_pt, 10);
                    $pa_has_tpl = str_contains($pa_html, 'Custom Default Template')
                        && str_contains($pa_html, "value='tpl-custom.php'")
                        && str_contains($pa_html, 'id="menu_order"');

                    // 12. post_submit_meta_box
                    set_current_screen('post');
                    $prev_post = $GLOBALS['post'] ?? null;
                    $GLOBALS['post'] = $post1;
                    ob_start();
                    post_submit_meta_box($post1);
                    $sub_html = ob_get_clean();
                    $GLOBALS['post'] = $prev_post;
                    $sub_ok = str_contains($sub_html, 'id="submitpost"')
                        && str_contains($sub_html, 'Published')
                        && str_contains($sub_html, 'value="Update"');

                    // 13. link_submit_meta_box (for submitlink_box hook)
                    ob_start();
                    link_submit_meta_box((object) ['link_id' => 0, 'link_url' => '', 'link_visible' => 'Y', 'link_name' => '']);
                    ob_end_clean();

                    // 14. register_and_do_post_meta_boxes
                    global $wp_meta_boxes;
                    $prev_mb = $wp_meta_boxes ?? null;
                    $wp_meta_boxes = [];
                    register_and_do_post_meta_boxes($post1);
                    $reg_ids = [];
                    foreach (($wp_meta_boxes['post'] ?? []) as $ctx_boxes) {
                        foreach ($ctx_boxes as $prio_boxes) {
                            foreach ($prio_boxes as $bid => $bdef) {
                                if ($bdef !== false) {
                                    $reg_ids[] = $bid;
                                }
                            }
                        }
                    }
                    sort($reg_ids);
                    $wp_meta_boxes = $prev_mb;
                    $GLOBALS['current_screen'] = $prev_scr;

                    $val = [
                        'thead' => $thead,
                        'excerpt_html' => $excerpt_html,
                        'tb_html' => $tb_html,
                        'cs_html' => $cs_html,
                        'slug_html' => $slug_html,
                        'theme_pf_list' => $theme_pf_list,
                        'fmt_html' => $fmt_html,
                        'auth_has_label' => $auth_has_label,
                        'rev_html' => $rev_html,
                        'custom_html' => $custom_html,
                        'comm_mb_ok' => $comm_mb_ok,
                        'pa_has_tpl' => $pa_has_tpl,
                        'sub_ok' => $sub_ok,
                        'reg_ids' => $reg_ids,
                        'events' => $events,
                    ];
                } finally {
                    remove_filter('deprecated_hook_trigger_error', $cb_dep_h, 10);
                    remove_action('post_comment_status_meta_box-options', $cb_pcs, 10);
                    remove_filter('editable_slug', $cb_es, 10);
                    remove_filter('page_attributes_dropdown_pages_args', $cb_padp, 10);
                    remove_action('page_attributes_meta_box_template', $cb_pamt, 10);
                    remove_filter('default_page_template_title', $cb_dptt, 10);
                    remove_action('page_attributes_misc_attributes', $cb_pama, 10);
                    remove_action('post_submitbox_minor_actions', $cb_psmin, 10);
                    remove_action('post_submitbox_misc_actions', $cb_psmisc, 10);
                    remove_action('post_submitbox_start', $cb_psstart, 10);
                    remove_action('submitlink_box', $cb_slb, 10);
                    remove_action('dbx_post_advanced', $cb_dbx, 10);
                    remove_action('add_meta_boxes', $cb_amb, 10);
                    remove_action('do_meta_boxes', $cb_dmb, 10);
                }
                break;
            case 'dashboard_api_all':
                require_once ABSPATH . 'wp-admin/includes/dashboard.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
                require_once ABSPATH . 'wp-includes/ms-functions.php';
                $events = [];
                $cb_http = static fn($pre, $args, $url) => new WP_Error('wprs_offline', 'offline');
                $cb_setup = static function () use (&$events) { $events[] = 'wp_dashboard_setup'; };
                $cb_widgets = static function ($w) use (&$events) { $events[] = 'wp_dashboard_widgets'; return $w; };
                $cb_net_setup = static function () use (&$events) { $events[] = 'wp_network_dashboard_setup'; };
                $cb_net_widgets = static function ($w) use (&$events) { $events[] = 'wp_network_dashboard_widgets'; return $w; };
                $cb_usr_setup = static function () use (&$events) { $events[] = 'wp_user_dashboard_setup'; };
                $cb_usr_widgets = static function ($w) use (&$events) { $events[] = 'wp_user_dashboard_widgets'; return $w; };
                $cb_dmb = static function ($scr, $ctx, $obj) use (&$events) { $events[] = "do_meta_boxes:{$scr}:{$ctx}"; };
                $cb_glance = static function ($items) use (&$events) {
                    $events[] = 'dashboard_glance_items';
                    $items[] = '<a href="#">1 Custom</a>';
                    return $items;
                };
                $cb_priv_t = static function ($t) use (&$events) { $events[] = 'privacy_on_link_title'; return 'Custom Privacy Title'; };
                $cb_priv_txt = static function ($t) use (&$events) { $events[] = 'privacy_on_link_text'; return 'Robots blocked'; };
                $cb_rn_end = static function () use (&$events) { $events[] = 'rightnow_end'; };
                $cb_ab_end = static function () use (&$events) { $events[] = 'activity_box_end'; };
                $cb_wpmu_res = static function () use (&$events) { $events[] = 'wpmuadminresult'; };
                $cb_mu_rn = static function () use (&$events) { $events[] = 'mu_rightnow_end'; };
                $cb_mu_ab = static function () use (&$events) { $events[] = 'mu_activity_box_end'; };
                $cb_eth = static function ($t, $p) use (&$events) { $events[] = 'enter_title_here'; return 'Enter custom title'; };
                $cb_drd = static function ($q) use (&$events) { $events[] = 'dashboard_recent_drafts_query_args'; return $q; };
                $cb_cra = static function ($acts, $c) use (&$events) {
                    $events[] = 'comment_row_actions';
                    $acts['wprs_custom'] = '<a href="#">Custom</a>';
                    return $acts;
                };
                $cb_drp = static function ($q) use (&$events) { $events[] = 'dashboard_recent_posts_query_args'; return $q; };
                $cb_pl = static function ($v) use (&$events) { $events[] = 'dashboard_primary_link'; return 'https://example.test/news/'; };
                $cb_pf = static function ($v) use (&$events) { $events[] = 'dashboard_primary_feed'; return 'https://example.test/news/feed/'; };
                $cb_pt = static function ($v) use (&$events) { $events[] = 'dashboard_primary_title'; return 'Primary Title'; };
                $cb_sl = static function ($v) use (&$events) { $events[] = 'dashboard_secondary_link'; return 'https://example.test/planet/'; };
                $cb_sf = static function ($v) use (&$events) { $events[] = 'dashboard_secondary_feed'; return 'https://example.test/planet/feed/'; };
                $cb_st = static function ($v) use (&$events) { $events[] = 'dashboard_secondary_title'; return 'Secondary Title'; };
                $cb_si = static function ($v) use (&$events) { $events[] = 'dashboard_secondary_items'; return 5; };
                $cb_bhn = static function ($n, $r) use (&$events) { $events[] = 'browse-happy-notice'; return $n . '<p>extra-nag</p>'; };
                $cb_dmd = static function ($d, $pt) use (&$events) { $events[] = "disable_months_dropdown:{$pt}"; return $pt === 'page'; };
                $cb_pmq = static function ($m, $pt) use (&$events) {
                    $events[] = "pre_months_dropdown_query:{$pt}";
                    return [(object) ['year' => '2026', 'month' => '2']];
                };
                $cb_mdr = static function ($m, $pt) use (&$events) {
                    $events[] = "months_dropdown_results:{$pt}";
                    $m[] = (object) ['year' => '2026', 'month' => '1'];
                    return $m;
                };
                $cb_ltpc = static function ($col, $scr) use (&$events) {
                    $events[] = "list_table_primary_column:{$col}:{$scr}";
                    return 'author';
                };

                add_filter('pre_http_request', $cb_http, 10, 3);
                add_action('wp_dashboard_setup', $cb_setup, 10);
                add_filter('wp_dashboard_widgets', $cb_widgets, 10);
                add_action('wp_network_dashboard_setup', $cb_net_setup, 10);
                add_filter('wp_network_dashboard_widgets', $cb_net_widgets, 10);
                add_action('wp_user_dashboard_setup', $cb_usr_setup, 10);
                add_filter('wp_user_dashboard_widgets', $cb_usr_widgets, 10);
                add_action('do_meta_boxes', $cb_dmb, 10, 3);
                add_filter('dashboard_glance_items', $cb_glance, 10);
                add_filter('privacy_on_link_title', $cb_priv_t, 10);
                add_filter('privacy_on_link_text', $cb_priv_txt, 10);
                add_action('rightnow_end', $cb_rn_end, 10);
                add_action('activity_box_end', $cb_ab_end, 10);
                add_action('wpmuadminresult', $cb_wpmu_res, 10);
                add_action('mu_rightnow_end', $cb_mu_rn, 10);
                add_action('mu_activity_box_end', $cb_mu_ab, 10);
                add_filter('enter_title_here', $cb_eth, 10, 2);
                add_filter('dashboard_recent_drafts_query_args', $cb_drd, 10);
                add_filter('comment_row_actions', $cb_cra, 10, 2);
                add_filter('dashboard_recent_posts_query_args', $cb_drp, 10);
                add_filter('dashboard_primary_link', $cb_pl, 10);
                add_filter('dashboard_primary_feed', $cb_pf, 10);
                add_filter('dashboard_primary_title', $cb_pt, 10);
                add_filter('dashboard_secondary_link', $cb_sl, 10);
                add_filter('dashboard_secondary_feed', $cb_sf, 10);
                add_filter('dashboard_secondary_title', $cb_st, 10);
                add_filter('dashboard_secondary_items', $cb_si, 10);
                add_filter('browse-happy-notice', $cb_bhn, 10, 2);
                add_filter('disable_months_dropdown', $cb_dmd, 10, 2);
                add_filter('pre_months_dropdown_query', $cb_pmq, 10, 2);
                add_filter('months_dropdown_results', $cb_mdr, 10, 2);
                add_filter('list_table_primary_column', $cb_ltpc, 10, 2);

                $prev_scr = $GLOBALS['current_screen'] ?? null;
                $prev_mb = $GLOBALS['wp_meta_boxes'] ?? null;
                $prev_blog_public = get_option('blog_public');
                $prev_method = $_SERVER['REQUEST_METHOD'] ?? null;
                $prev_post_super = $_POST;
                $prev_ua = $_SERVER['HTTP_USER_AGENT'] ?? null;
                unset($_SERVER['HTTP_USER_AGENT']);
                try {
                    // 1. wp_dashboard_setup across blog, network, user screens
                    $GLOBALS['wp_meta_boxes'] = [];
                    set_current_screen('dashboard');
                    wp_dashboard_setup();
                    $blog_widgets = [];
                    foreach (($GLOBALS['wp_meta_boxes']['dashboard'] ?? []) as $ctx_b) {
                        foreach ($ctx_b as $prio_b) {
                            foreach ($prio_b as $bid => $bdef) {
                                if ($bdef !== false) { $blog_widgets[] = $bid; }
                            }
                        }
                    }
                    sort($blog_widgets);

                    $GLOBALS['wp_meta_boxes'] = [];
                    set_current_screen('dashboard-network');
                    wp_dashboard_setup();

                    $GLOBALS['wp_meta_boxes'] = [];
                    set_current_screen('dashboard-user');
                    wp_dashboard_setup();

                    // 2. wp_dashboard_right_now hooks (with blog_public=0)
                    set_current_screen('dashboard');
                    update_option('blog_public', '0');
                    ob_start();
                    wp_dashboard_right_now();
                    $rn_html = ob_get_clean();
                    $rn_has_glance = str_contains($rn_html, '<li><a href="#">1 Custom</a></li>');
                    $rn_has_privacy = str_contains($rn_html, "<p class='search-engines-info'><a href='options-reading.php' title='Custom Privacy Title'>Robots blocked</a></p>");

                    // 3. wp_network_dashboard_right_now
                    ob_start();
                    wp_network_dashboard_right_now();
                    $net_rn_html = ob_get_clean();
                    $net_rn_ok = str_contains($net_rn_html, 'class="youhave"')
                        && str_contains($net_rn_html, 'id="search-users"')
                        && str_contains($net_rn_html, 'id="search-sites"');

                    // 4. wp_dashboard_quick_press (enter_title_here)
                    ob_start();
                    wp_dashboard_quick_press();
                    $qp_html = ob_get_clean();
                    $qp_has_title = str_contains($qp_html, 'Enter custom title');

                    // 5. wp_dashboard_recent_drafts
                    ob_start();
                    wp_dashboard_recent_drafts();
                    $drafts_html = ob_get_clean();

                    // 6. _wp_dashboard_recent_comments_row (comment_row_actions)
                    $c1 = get_comment(1);
                    ob_start();
                    _wp_dashboard_recent_comments_row($c1);
                    $comm_row_html = ob_get_clean();
                    $comm_row_has_custom = str_contains($comm_row_html, 'wprs_custom');

                    // 7. wp_dashboard_recent_posts (dashboard_recent_posts_query_args)
                    ob_start();
                    wp_dashboard_recent_posts([
                        'max' => 5,
                        'status' => 'publish',
                        'order' => 'DESC',
                        'title' => 'Recently Published',
                        'id' => 'published-posts',
                    ]);
                    ob_end_clean();

                    // 8. wp_dashboard_events_news & wp_dashboard_primary_output
                    ob_start();
                    wp_dashboard_events_news();
                    $ev_news_html = ob_get_clean();
                    $ev_news_ok = str_contains($ev_news_html, 'class="wordpress-news hide-if-no-js"')
                        && str_contains($ev_news_html, 'class="community-events-footer"')
                        && str_contains($ev_news_html, 'WordCamps');

                    ob_start();
                    wp_dashboard_primary_output('dashboard_primary', [
                        'news' => ['url' => 'http://127.0.0.1/invalid-feed', 'items' => 1],
                    ]);
                    $prim_out_html = ob_get_clean();
                    $prim_out_ok = str_starts_with($prim_out_html, '<div class="rss-widget">')
                        && str_ends_with($prim_out_html, '</div>');

                    // 9. wp_dashboard_rss_control & wp_dashboard_rss_output
                    $cache_key = 'dash_v2_' . md5('wprs_rss_test_' . get_user_locale());
                    set_transient($cache_key, 'stale', 3600);
                    $_SERVER['REQUEST_METHOD'] = 'POST';
                    $_POST['widget-rss'] = [
                        1 => [
                            'url' => 'https://example.test/feed/',
                            'title' => 'My Feed',
                            'items' => 7,
                            'show_summary' => 1,
                            'show_author' => 0,
                            'show_date' => 1,
                        ],
                    ];
                    ob_start();
                    wp_dashboard_rss_control('wprs_rss_test', []);
                    $rss_ctrl_html = ob_get_clean();
                    $rss_transient_cleared = get_transient($cache_key) === false;
                    $rss_opts = get_option('dashboard_widget_options');
                    $rss_saved = $rss_opts['wprs_rss_test'] ?? null;

                    ob_start();
                    wp_dashboard_rss_output('wprs_rss_test');
                    $rss_out_html = ob_get_clean();
                    $rss_out_ok = str_starts_with($rss_out_html, '<div class="rss-widget">')
                        && str_ends_with($rss_out_html, '</div>');

                    // 10. wp_dashboard_quota (single-site returns true)
                    ob_start();
                    $quota_ret = wp_dashboard_quota();
                    $quota_html = ob_get_clean();

                    // 11. wp_dashboard_browser_nag (browse-happy-notice)
                    ob_start();
                    wp_dashboard_browser_nag();
                    $bnag_html = ob_get_clean();

                    // 12. WP_List_Table months_dropdown & get_primary_column
                    set_current_screen('edit-post');
                    $lt = new class(['screen' => get_current_screen()]) extends WP_List_Table {
                        public function get_columns() {
                            return ['cb' => 'CB', 'title' => 'Title', 'author' => 'Author'];
                        }
                        public function pub_months($pt) {
                            ob_start();
                            $this->months_dropdown($pt);
                            return ob_get_clean();
                        }
                    };
                    $months_disabled = $lt->pub_months('page');
                    $months_post = $lt->pub_months('post');
                    $prim_col = $lt->get_primary_column();

                    $val = [
                        'blog_widgets' => $blog_widgets,
                        'rn_has_glance' => $rn_has_glance,
                        'rn_has_privacy' => $rn_has_privacy,
                        'net_rn_ok' => $net_rn_ok,
                        'qp_has_title' => $qp_has_title,
                        'drafts_html' => $drafts_html,
                        'comm_row_has_custom' => $comm_row_has_custom,
                        'ev_news_ok' => $ev_news_ok,
                        'prim_out_ok' => $prim_out_ok,
                        'rss_ctrl_has_fields' => str_contains($rss_ctrl_html, 'value="https://example.test/feed/"')
                            && str_contains($rss_ctrl_html, 'value="My Feed"')
                            && str_contains($rss_ctrl_html, "<option value='7'  selected='selected'>7</option>"),
                        'rss_transient_cleared' => $rss_transient_cleared,
                        'rss_saved_title' => $rss_saved['title'] ?? null,
                        'rss_saved_items' => (int) ($rss_saved['items'] ?? 0),
                        'rss_out_ok' => $rss_out_ok,
                        'quota_ret' => $quota_ret,
                        'quota_html' => $quota_html,
                        'bnag_html' => $bnag_html,
                        'months_disabled' => $months_disabled,
                        'months_post' => $months_post,
                        'prim_col' => $prim_col,
                        'events' => $events,
                    ];
                } finally {
                    update_option('blog_public', $prev_blog_public);
                    if ($prev_method === null) { unset($_SERVER['REQUEST_METHOD']); } else { $_SERVER['REQUEST_METHOD'] = $prev_method; }
                    if ($prev_ua !== null) { $_SERVER['HTTP_USER_AGENT'] = $prev_ua; }
                    $_POST = $prev_post_super;
                    $GLOBALS['wp_meta_boxes'] = $prev_mb;
                    $GLOBALS['current_screen'] = $prev_scr;
                    remove_filter('pre_http_request', $cb_http, 10);
                    remove_action('wp_dashboard_setup', $cb_setup, 10);
                    remove_filter('wp_dashboard_widgets', $cb_widgets, 10);
                    remove_action('wp_network_dashboard_setup', $cb_net_setup, 10);
                    remove_filter('wp_network_dashboard_widgets', $cb_net_widgets, 10);
                    remove_action('wp_user_dashboard_setup', $cb_usr_setup, 10);
                    remove_filter('wp_user_dashboard_widgets', $cb_usr_widgets, 10);
                    remove_action('do_meta_boxes', $cb_dmb, 10);
                    remove_filter('dashboard_glance_items', $cb_glance, 10);
                    remove_filter('privacy_on_link_title', $cb_priv_t, 10);
                    remove_filter('privacy_on_link_text', $cb_priv_txt, 10);
                    remove_action('rightnow_end', $cb_rn_end, 10);
                    remove_action('activity_box_end', $cb_ab_end, 10);
                    remove_action('wpmuadminresult', $cb_wpmu_res, 10);
                    remove_action('mu_rightnow_end', $cb_mu_rn, 10);
                    remove_action('mu_activity_box_end', $cb_mu_ab, 10);
                    remove_filter('enter_title_here', $cb_eth, 10);
                    remove_filter('dashboard_recent_drafts_query_args', $cb_drd, 10);
                    remove_filter('comment_row_actions', $cb_cra, 10);
                    remove_filter('dashboard_recent_posts_query_args', $cb_drp, 10);
                    remove_filter('dashboard_primary_link', $cb_pl, 10);
                    remove_filter('dashboard_primary_feed', $cb_pf, 10);
                    remove_filter('dashboard_primary_title', $cb_pt, 10);
                    remove_filter('dashboard_secondary_link', $cb_sl, 10);
                    remove_filter('dashboard_secondary_feed', $cb_sf, 10);
                    remove_filter('dashboard_secondary_title', $cb_st, 10);
                    remove_filter('dashboard_secondary_items', $cb_si, 10);
                    remove_filter('browse-happy-notice', $cb_bhn, 10);
                    remove_filter('disable_months_dropdown', $cb_dmd, 10);
                    remove_filter('pre_months_dropdown_query', $cb_pmq, 10);
                    remove_filter('months_dropdown_results', $cb_mdr, 10);
                    remove_filter('list_table_primary_column', $cb_ltpc, 10);
                }
                break;
            case 'post_admin_all':
                require_once ABSPATH . 'wp-admin/includes/post.php';
                $events = [];
                $cb_dc = static function ($v, $p) use (&$events) { $events[] = 'default_content'; return 'Def Content'; };
                $cb_dt = static function ($v, $p) use (&$events) { $events[] = 'default_title'; return 'Def Title'; };
                $cb_de = static function ($v, $p) use (&$events) { $events[] = 'default_excerpt'; return 'Def Excerpt'; };
                $cb_bep = static function ($upd, $sh) use (&$events) { $events[] = 'bulk_edit_posts:' . count($upd); };
                $cb_epp = static function ($n, $pt) use (&$events) { $events[] = "edit_posts_per_page:{$pt}"; return 25; };
                $cb_upp = static function ($n) use (&$events) { $events[] = 'upload_per_page'; return 30; };
                $cb_es = static function ($s, $p) use (&$events) { $events[] = 'editable_slug'; return $s; };
                $cb_gsp = static function ($pl, $id, $t, $n, $p) use (&$events) { $events[] = 'get_sample_permalink'; return $pl; };
                $cb_gsph = static function ($h, $id, $t, $n, $p) use (&$events) { $events[] = 'get_sample_permalink_html'; return $h; };
                $cb_apts = static function ($sz, $tid, $p) use (&$events) { $events[] = 'admin_post_thumbnail_size'; return $sz; };
                $cb_apth = static function ($h, $pid, $tid) use (&$events) { $events[] = 'admin_post_thumbnail_html'; return $h; };
                $cb_plw = static function ($w) use (&$events) { $events[] = 'wp_check_post_lock_window'; return 150; };
                $cb_spld = static function ($show, $p, $u) use (&$events) { $events[] = 'show_post_locked_dialog'; return true; };
                $cb_opl = static function ($ov, $p, $u) use (&$events) { $events[] = 'override_post_lock'; return true; };
                $cb_pld = static function ($p, $u) use (&$events) { $events[] = 'post_locked_dialog'; };
                $cb_plld = static function ($p) use (&$events) { $events[] = 'post_lock_lost_dialog'; };
                $cb_ca = static function ($na, $is_upd) use (&$events) { $events[] = 'wp_creating_autosave:' . ($is_upd ? '1' : '0'); };
                $cb_rpl = static function ($loc, $pid) use (&$events) { $events[] = "redirect_post_location:{$pid}"; return $loc . '&custom=1'; };
                $cb_fbemb = static function ($mb) use (&$events) { $events[] = 'filter_block_editor_meta_boxes'; return $mb; };
                $cb_efat = static function ($p) use (&$events) { $events[] = 'edit_form_after_title'; echo '<input type="hidden" name="wprs_efat" value="1" />'; };
                $cb_efa = static function ($p) use (&$events) { $events[] = 'edit_form_advanced'; };
                $cb_bembhf = static function ($p) use (&$events) { $events[] = 'block_editor_meta_box_hidden_fields'; };
                $cb_rmk = static fn($keys, $pt) => ['wprs_rev_meta'];
                $cb_redir_abort = static function ($loc) { throw new RuntimeException('WPRS_REDIR:' . $loc); };

                add_filter('default_content', $cb_dc, 10, 2);
                add_filter('default_title', $cb_dt, 10, 2);
                add_filter('default_excerpt', $cb_de, 10, 2);
                add_action('bulk_edit_posts', $cb_bep, 10, 2);
                add_filter('edit_posts_per_page', $cb_epp, 10, 2);
                add_filter('upload_per_page', $cb_upp, 10);
                add_filter('editable_slug', $cb_es, 10, 2);
                add_filter('get_sample_permalink', $cb_gsp, 10, 5);
                add_filter('get_sample_permalink_html', $cb_gsph, 10, 5);
                add_filter('admin_post_thumbnail_size', $cb_apts, 10, 3);
                add_filter('admin_post_thumbnail_html', $cb_apth, 10, 3);
                add_filter('wp_check_post_lock_window', $cb_plw, 10);
                add_filter('show_post_locked_dialog', $cb_spld, 10, 3);
                add_filter('override_post_lock', $cb_opl, 10, 3);
                add_action('post_locked_dialog', $cb_pld, 10, 2);
                add_action('post_lock_lost_dialog', $cb_plld, 10);
                add_action('wp_creating_autosave', $cb_ca, 10, 2);
                add_filter('redirect_post_location', $cb_rpl, 10, 2);
                add_filter('filter_block_editor_meta_boxes', $cb_fbemb, 10);
                add_action('edit_form_after_title', $cb_efat, 10);
                add_action('edit_form_advanced', $cb_efa, 10);
                add_action('block_editor_meta_box_hidden_fields', $cb_bembhf, 10);
                add_filter('wp_post_revision_meta_keys', $cb_rmk, 10, 2);

                $prev_post = $GLOBALS['post'] ?? null;
                $prev_scr = $GLOBALS['current_screen'] ?? null;
                $prev_mb = $GLOBALS['wp_meta_boxes'] ?? null;
                $prev_post_super = $_POST;
                try {
                    // 1. post_exists
                    $pe_found = post_exists('Wprs Post A', '', '', 'post', 'publish');
                    $pe_miss = post_exists('Nonexistent Title XYZ');
                    $pe_empty = post_exists('');

                    // 2. get_post_meta_by_id, has_meta, update_meta, get_meta_keys, delete_meta
                    $pm1 = get_post_meta_by_id(90551);
                    $pm1_val = $pm1 ? $pm1->meta_value : null;
                    $has_before = count(has_meta(90501));
                    $upd_ok = update_meta(90551, 'wprs_pm_key2', 'new_val');
                    $pm2 = get_post_meta_by_id(90551);
                    $pm2_key = $pm2 ? $pm2->meta_key : null;
                    $pm2_val = $pm2 ? $pm2->meta_value : null;
                    $mkeys = get_meta_keys();
                    $has_mkey2 = in_array('wprs_pm_key2', $mkeys, true);
                    $del_ok = delete_meta(90551);
                    $del_again = delete_meta(90551);

                    // 3. get_available_post_statuses
                    $avail_st = get_available_post_statuses('post');
                    $has_pub_draft = in_array('publish', $avail_st, true) && in_array('draft', $avail_st, true);

                    // 4. get_default_post_to_edit hooks (default_content/title/excerpt)
                    $def_p = get_default_post_to_edit('post', false);
                    $def_fields = [$def_p->post_content, $def_p->post_title, $def_p->post_excerpt];

                    // 5. _wp_translate_postdata (error on raw ID on create, invalid date, success mapping)
                    $tr_err_id = _wp_translate_postdata(false, ['ID' => 999, 'post_type' => 'post']);
                    $tr_err_id_code = is_wp_error($tr_err_id) ? $tr_err_id->get_error_code() : '';
                    $tr_err_date = _wp_translate_postdata(false, [
                        'post_type' => 'post', 'edit_date' => '1',
                        'aa' => '2026', 'mm' => '02', 'jj' => '31', 'hh' => '10', 'mn' => '00', 'ss' => '00',
                    ]);
                    $tr_err_date_code = is_wp_error($tr_err_date) ? $tr_err_date->get_error_code() : '';
                    $tr_ok = _wp_translate_postdata(false, [
                        'post_type' => 'post', 'content' => 'C1', 'excerpt' => 'E1',
                        'parent_id' => '5', 'trackback_url' => 'http://tb.test', 'saveasdraft' => '1',
                    ]);
                    $tr_summary = [
                        $tr_ok['post_content'] ?? '',
                        $tr_ok['post_excerpt'] ?? '',
                        (int) ($tr_ok['post_parent'] ?? 0),
                        $tr_ok['to_ping'] ?? '',
                        $tr_ok['post_status'] ?? '',
                        $tr_ok['comment_status'] ?? '',
                    ];

                    // 6. edit_post, wp_write_post, write_post
                    $ed_id = edit_post(['post_ID' => 90502, 'post_title' => 'Wprs Draft B Edited', 'content' => 'Edited B', 'post_status' => 'draft']);
                    $ed_title = get_post_field('post_title', $ed_id);
                    $_POST = ['post_type' => 'post', 'post_title' => 'Wprs Written 1', 'content' => 'Body W1', 'post_status' => 'draft'];
                    $wr1_id = wp_write_post();
                    $_POST = ['post_type' => 'post', 'post_title' => 'Wprs Written 2', 'content' => 'Body W2', 'post_status' => 'draft'];
                    $wr2_id = write_post();
                    $wr_ok = ($wr1_id > 0) && ($wr2_id > 0) && ($wr2_id !== $wr1_id);

                    // 7. bulk_edit_posts
                    $bulk_res = bulk_edit_posts([
                        'post_type' => 'post',
                        '_status' => 'draft',
                        'post' => [90502, 999999],
                    ]);
                    $bulk_upd = $bulk_res['updated'];
                    $bulk_skip = $bulk_res['skipped'];

                    // 8. wp_edit_posts_query & wp_edit_attachments_query_vars (upload_per_page)
                    $epq_st = wp_edit_posts_query(['post_type' => 'post', 'post_status' => 'draft']);
                    $epq_has_draft = in_array('draft', $epq_st, true);
                    $att_qv = wp_edit_attachments_query_vars([]);
                    $att_pp = (int) ($att_qv['posts_per_page'] ?? 0);

                    // 9. get_sample_permalink & get_sample_permalink_html hooks
                    $sp_html = get_sample_permalink_html(90501);
                    $sp_has_label = str_contains($sp_html, 'Permalink:');

                    // 10. _wp_post_thumbnail_html hooks
                    $thumb_html = _wp_post_thumbnail_html(90503, 90501);
                    $thumb_ok = str_contains($thumb_html, 'id="_thumbnail_id"');

                    // 11. wp_set_post_lock & _admin_notice_post_locked (unlocked + locked)
                    $lock_ret = wp_set_post_lock(90501);
                    $lock_user_ok = is_array($lock_ret) && ((int) $lock_ret[1] === 1);
                    $GLOBALS['post'] = get_post(90501);
                    ob_start();
                    _admin_notice_post_locked();
                    $nl_unlocked = ob_get_clean();
                    $nl_unlocked_ok = str_contains($nl_unlocked, 'post-taken-over');

                    update_post_meta(90501, '_edit_lock', time() . ':90599');
                    ob_start();
                    _admin_notice_post_locked();
                    $nl_locked = ob_get_clean();
                    $nl_locked_ok = str_contains($nl_locked, 'Locker User is currently editing this post. Do you want to take over?');
                    delete_post_meta(90501, '_edit_lock');

                    // 12. wp_create_post_autosave, wp_autosave_post_revisioned_meta_fields, wp_autosave, post_preview
                    $as1 = wp_create_post_autosave([
                        'post_ID' => 90501, 'post_type' => 'post',
                        'post_title' => 'Wprs Post A AS1', 'content' => 'AS body 1',
                    ]);
                    $as2 = wp_create_post_autosave([
                        'post_ID' => 90501, 'post_type' => 'post',
                        'post_title' => 'Wprs Post A AS2', 'content' => 'AS body 2',
                    ]);
                    $as_same_id = ($as1 > 0) && ($as2 === $as1);
                    $_POST = ['wprs_rev_meta' => 'rev_val_1'];
                    wp_autosave_post_revisioned_meta_fields(['ID' => $as1, 'post_parent' => 90501]);
                    $as_rev_meta = get_metadata('post', $as1, 'wprs_rev_meta', true);

                    $as_bad_nonce = wp_autosave(['post_id' => 90502, 'post_type' => 'post', '_wpnonce' => 'bad']);
                    $as_bad_code = is_wp_error($as_bad_nonce) ? $as_bad_nonce->get_error_code() : '';
                    $as_good = wp_autosave([
                        'post_id' => 90502, 'post_type' => 'post',
                        '_wpnonce' => wp_create_nonce('update-post_90502'),
                        'post_title' => 'Wprs Draft B AS', 'content' => 'Draft AS',
                    ]);
                    $as_good_ok = ((int) $as_good === 90502);

                    $_POST = ['post_ID' => 90502, 'post_title' => 'Wprs Draft B Prev', 'content' => 'Prev body'];
                    $prev_url = post_preview();
                    $prev_url_ok = str_contains($prev_url, 'preview=true');

                    // 13. redirect_post (intercept wp_redirect before exit)
                    add_filter('wp_redirect', $cb_redir_abort, 999);
                    $_POST = ['publish' => 'Publish'];
                    $redir_loc = '';
                    try {
                        redirect_post(90501);
                    } catch (RuntimeException $e) {
                        $redir_loc = substr($e->getMessage(), strlen('WPRS_REDIR:'));
                    } finally {
                        remove_filter('wp_redirect', $cb_redir_abort, 999);
                    }
                    $redir_ok = str_contains($redir_loc, 'message=6') && str_contains($redir_loc, 'custom=1');

                    // 14. get_block_editor_server_block_settings
                    $be_settings = get_block_editor_server_block_settings();
                    $be_has_para = isset($be_settings['core/paragraph']) && isset($be_settings['core/paragraph']['apiVersion']);

                    // 15. the_block_editor_meta_boxes & the_block_editor_meta_box_post_form_hidden_fields
                    set_current_screen('post');
                    $GLOBALS['post'] = get_post(90501);
                    $GLOBALS['wp_meta_boxes'] = [
                        'post' => [
                            'side' => [
                                'core' => [
                                    'wprs_box' => ['id' => 'wprs_box', 'title' => 'Wprs Box', 'callback' => '__return_null', 'args' => []],
                                    'wprs_bc' => ['id' => 'wprs_bc', 'title' => 'BC Box', 'callback' => '__return_null', 'args' => ['__back_compat_meta_box' => true]],
                                ],
                            ],
                        ],
                    ];
                    ob_start();
                    the_block_editor_meta_boxes();
                    $bemb_html = ob_get_clean();
                    $bemb_ok = str_contains($bemb_html, 'class="metabox-base-form"')
                        && str_contains($bemb_html, 'name="wprs_efat"')
                        && str_contains($bemb_html, 'id="toggle-custom-fields-form"');

                    $val = [
                        'pe_found' => $pe_found,
                        'pe_miss' => $pe_miss,
                        'pe_empty' => $pe_empty,
                        'pm1_val' => $pm1_val,
                        'has_before' => $has_before,
                        'upd_ok' => $upd_ok,
                        'pm2_key' => $pm2_key,
                        'pm2_val' => $pm2_val,
                        'has_mkey2' => $has_mkey2,
                        'del_ok' => $del_ok,
                        'del_again' => $del_again,
                        'has_pub_draft' => $has_pub_draft,
                        'def_fields' => $def_fields,
                        'tr_err_id_code' => $tr_err_id_code,
                        'tr_err_date_code' => $tr_err_date_code,
                        'tr_summary' => $tr_summary,
                        'ed_title' => $ed_title,
                        'wr_ok' => $wr_ok,
                        'bulk_upd' => $bulk_upd,
                        'bulk_skip' => $bulk_skip,
                        'epq_has_draft' => $epq_has_draft,
                        'att_pp' => $att_pp,
                        'sp_has_label' => $sp_has_label,
                        'thumb_ok' => $thumb_ok,
                        'lock_user_ok' => $lock_user_ok,
                        'nl_unlocked_ok' => $nl_unlocked_ok,
                        'nl_locked_ok' => $nl_locked_ok,
                        'as_same_id' => $as_same_id,
                        'as_rev_meta' => $as_rev_meta,
                        'as_bad_code' => $as_bad_code,
                        'as_good_ok' => $as_good_ok,
                        'prev_url_ok' => $prev_url_ok,
                        'redir_ok' => $redir_ok,
                        'be_has_para' => $be_has_para,
                        'bemb_ok' => $bemb_ok,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    $GLOBALS['post'] = $prev_post;
                    $GLOBALS['current_screen'] = $prev_scr;
                    $GLOBALS['wp_meta_boxes'] = $prev_mb;
                    $_POST = $prev_post_super;
                    remove_filter('default_content', $cb_dc, 10);
                    remove_filter('default_title', $cb_dt, 10);
                    remove_filter('default_excerpt', $cb_de, 10);
                    remove_action('bulk_edit_posts', $cb_bep, 10);
                    remove_filter('edit_posts_per_page', $cb_epp, 10);
                    remove_filter('upload_per_page', $cb_upp, 10);
                    remove_filter('editable_slug', $cb_es, 10);
                    remove_filter('get_sample_permalink', $cb_gsp, 10);
                    remove_filter('get_sample_permalink_html', $cb_gsph, 10);
                    remove_filter('admin_post_thumbnail_size', $cb_apts, 10);
                    remove_filter('admin_post_thumbnail_html', $cb_apth, 10);
                    remove_filter('wp_check_post_lock_window', $cb_plw, 10);
                    remove_filter('show_post_locked_dialog', $cb_spld, 10);
                    remove_filter('override_post_lock', $cb_opl, 10);
                    remove_action('post_locked_dialog', $cb_pld, 10);
                    remove_action('post_lock_lost_dialog', $cb_plld, 10);
                    remove_action('wp_creating_autosave', $cb_ca, 10);
                    remove_filter('redirect_post_location', $cb_rpl, 10);
                    remove_filter('filter_block_editor_meta_boxes', $cb_fbemb, 10);
                    remove_action('edit_form_after_title', $cb_efat, 10);
                    remove_action('edit_form_advanced', $cb_efa, 10);
                    remove_action('block_editor_meta_box_hidden_fields', $cb_bembhf, 10);
                    remove_filter('wp_post_revision_meta_keys', $cb_rmk, 10);
                }
                break;
            case 'plugins_list_table_all':
                require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-plugins-list-table.php';
                $events = [];
                $fake_plugins = [
                    'zeta/zeta.php' => [
                        'Name' => 'Zeta Plugin',
                        'Title' => 'Zeta Plugin',
                        'Description' => 'Zeta desc',
                        'Author' => 'Zed',
                        'AuthorURI' => '',
                        'PluginURI' => '',
                        'Version' => '2.0',
                        'TextDomain' => 'zeta',
                        'DomainPath' => '',
                        'Network' => false,
                        'RequiresWP' => '',
                        'RequiresPHP' => '',
                        'UpdateURI' => '',
                        'RequiresPlugins' => '',
                    ],
                    'alpha/alpha.php' => [
                        'Name' => 'Alpha Plugin',
                        'Title' => 'Alpha Plugin',
                        'Description' => 'Alpha desc',
                        'Author' => 'Alice',
                        'AuthorURI' => '',
                        'PluginURI' => '',
                        'Version' => '1.0',
                        'TextDomain' => 'alpha',
                        'DomainPath' => '',
                        'Network' => false,
                        'RequiresWP' => '',
                        'RequiresPHP' => '',
                        'UpdateURI' => '',
                        'RequiresPlugins' => '',
                    ],
                ];
                $cb_all = static function ($p) use (&$events, $fake_plugins) {
                    $events[] = 'all_plugins';
                    return $fake_plugins;
                };
                $cb_adv = static function ($show, $type) use (&$events) {
                    $events[] = "show_advanced_plugins:{$type}";
                    return $show;
                };
                $cb_net = static function ($show) use (&$events) {
                    $events[] = 'show_network_active_plugins';
                    return $show;
                };
                $cb_list = static function ($p) use (&$events) {
                    $events[] = 'plugins_list';
                    $p['custom_bucket'] = ['alpha/alpha.php' => $p['all']['alpha/alpha.php']];
                    return $p;
                };
                $cb_st_txt = static function ($t, $c, $type) use (&$events) {
                    $events[] = "plugins_list_status_text:{$type}";
                    return 'Custom Bucket';
                };
                $cb_pal = static function ($acts, $pf, $pd, $ctx) use (&$events) {
                    $events[] = "plugin_action_links:{$pf}";
                    $acts['wprs_act'] = '<a href="#">Act</a>';
                    return $acts;
                };
                $cb_npal = static function ($acts, $pf, $pd, $ctx) use (&$events) {
                    $events[] = "network_admin_plugin_action_links:{$pf}";
                    return $acts;
                };
                $cb_prm = static function ($meta, $pf, $pd, $st) use (&$events) {
                    $events[] = "plugin_row_meta:{$pf}";
                    return $meta;
                };
                $cb_aprm = static function ($pf, $pd) use (&$events) {
                    $events[] = "after_plugin_row_meta:{$pf}";
                };
                $cb_pau = static function ($html, $pf, $pd) use (&$events) {
                    $events[] = "plugin_auto_update_setting_html:{$pf}";
                    return $html;
                };
                $cb_mcc = static function ($col, $pf, $pd) use (&$events) {
                    $events[] = "manage_plugins_custom_column:{$col}:{$pf}";
                };
                $cb_apr = static function ($pf, $pd, $st) use (&$events) {
                    $events[] = "after_plugin_row:{$pf}";
                };
                $cb_cols = static function ($cols) {
                    $cols['wprs_col'] = 'WPRS Col';
                    return $cols;
                };

                add_filter('all_plugins', $cb_all, 10);
                add_filter('show_advanced_plugins', $cb_adv, 10, 2);
                add_filter('show_network_active_plugins', $cb_net, 10);
                add_filter('plugins_list', $cb_list, 10);
                add_filter('plugins_list_status_text', $cb_st_txt, 10, 3);
                add_filter('plugin_action_links', $cb_pal, 10, 4);
                add_filter('network_admin_plugin_action_links', $cb_npal, 10, 4);
                add_filter('plugin_row_meta', $cb_prm, 10, 4);
                add_action('after_plugin_row_meta', $cb_aprm, 10, 2);
                add_filter('plugin_auto_update_setting_html', $cb_pau, 10, 3);
                add_action('manage_plugins_custom_column', $cb_mcc, 10, 3);
                add_action('after_plugin_row', $cb_apr, 10, 3);
                add_filter('manage_plugins_columns', $cb_cols, 10);
                add_filter('plugins_auto_update_enabled', '__return_true', 999);

                $prev_scr = $GLOBALS['current_screen'] ?? null;
                $prev_req = $_REQUEST;
                $prev_post_super = $_POST;
                $prev_s = $GLOBALS['s'] ?? null;
                $prev_status = $GLOBALS['status'] ?? null;
                $prev_orderby = $GLOBALS['orderby'] ?? null;
                $prev_order = $GLOBALS['order'] ?? null;
                try {
                    set_current_screen('plugins');
                    $_REQUEST = [];
                    $_POST = [];
                    $GLOBALS['s'] = '';
                    $tbl = new class(['screen' => get_current_screen()]) extends WP_Plugins_List_Table {
                        public function pub_classes() { return $this->get_table_classes(); }
                        public function pub_sortable() { return $this->get_sortable_columns(); }
                        public function pub_views() { return $this->get_views(); }
                        public function pub_bulk() { return $this->get_bulk_actions(); }
                        public function pub_extra($w) { ob_start(); $this->extra_tablenav($w); return ob_get_clean(); }
                        public function pub_primary() { return $this->get_primary_column_name(); }
                        public function pub_view_link($n, $s) { return $this->get_view_details_link($n, $s); }
                        public function pub_dep_link($n, $s) { return $this->get_dependency_view_details_link($n, $s); }
                        public function pub_add_deps($d) { ob_start(); $this->add_dependencies_to_dependent_plugin_row($d); return ob_get_clean(); }
                        public function pub_add_dependents($d) { ob_start(); $this->add_dependents_to_dependency_plugin_row($d); return ob_get_clean(); }
                    };
                    $classes = $tbl->pub_classes();
                    $ajax_ok = $tbl->ajax_user_can();
                    $primary = $tbl->pub_primary();
                    $sortable = $tbl->pub_sortable();
                    $cols = array_keys($tbl->get_columns());
                    $tbl->prepare_items();
                    $ordered_keys = array_keys($tbl->items);
                    $GLOBALS['s'] = 'alpha';
                    $search_match = $tbl->_search_callback($fake_plugins['alpha/alpha.php']);
                    $search_miss = $tbl->_search_callback($fake_plugins['zeta/zeta.php']);
                    $GLOBALS['s'] = '';
                    $views = $tbl->pub_views();
                    $has_custom_view = isset($views['custom_bucket']) && str_contains($views['custom_bucket'], 'Custom Bucket');
                    $bulk_keys = array_keys($tbl->pub_bulk());
                    ob_start();
                    $tbl->bulk_actions('top');
                    $bulk_html = ob_get_clean();
                    $bulk_has_sel = str_contains($bulk_html, 'id="bulk-action-selector-top"');
                    ob_start();
                    $tbl->search_box('Search Installed Plugins', 'plugin');
                    $sbox_html = ob_get_clean();
                    $sbox_ok = str_contains($sbox_html, 'id="plugin-search-input"');
                    ob_start();
                    $tbl->no_items();
                    $no_items_txt = ob_get_clean();
                    $GLOBALS['status'] = 'recently_activated';
                    $extra_ra = $tbl->pub_extra('top');
                    $GLOBALS['status'] = 'all';
                    $_POST['clear-recent-list'] = '1';
                    $cur_act = $tbl->current_action();
                    unset($_POST['clear-recent-list']);

                    ob_start();
                    $tbl->display_rows();
                    $rows_html = ob_get_clean();
                    $rows_ok = str_contains($rows_html, 'data-plugin="alpha/alpha.php"')
                        && str_contains($rows_html, 'data-plugin="zeta/zeta.php"')
                        && str_contains($rows_html, 'wprs_act');

                    // Also exercise network_admin_plugin_action_links on network screen
                    set_current_screen('plugins-network');
                    $ntbl = new WP_Plugins_List_Table(['screen' => get_current_screen()]);
                    ob_start();
                    $ntbl->single_row(['alpha/alpha.php', $fake_plugins['alpha/alpha.php']]);
                    ob_end_clean();

                    $vdl = $tbl->pub_view_link('Alpha Plugin', 'alpha');
                    $ddl_plain = $tbl->pub_dep_link('Alpha', 'alpha');
                    $add_dep_empty = $tbl->pub_add_deps('alpha/alpha.php');
                    $add_depby_empty = $tbl->pub_add_dependents('alpha/alpha.php');

                    $val = [
                        'classes' => $classes,
                        'ajax_ok' => $ajax_ok,
                        'primary' => $primary,
                        'sortable' => $sortable,
                        'cols' => $cols,
                        'ordered_keys' => $ordered_keys,
                        'search_match' => $search_match,
                        'search_miss' => $search_miss,
                        'has_custom_view' => $has_custom_view,
                        'bulk_keys' => $bulk_keys,
                        'bulk_has_sel' => $bulk_has_sel,
                        'sbox_ok' => $sbox_ok,
                        'no_items_txt' => $no_items_txt,
                        'extra_ra_ok' => str_contains($extra_ra, 'clear-recent-list'),
                        'cur_act' => $cur_act,
                        'rows_ok' => $rows_ok,
                        'vdl' => $vdl,
                        'ddl_plain' => $ddl_plain,
                        'add_dep_empty' => $add_dep_empty,
                        'add_depby_empty' => $add_depby_empty,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    $GLOBALS['current_screen'] = $prev_scr;
                    $_REQUEST = $prev_req;
                    $_POST = $prev_post_super;
                    $GLOBALS['s'] = $prev_s;
                    $GLOBALS['status'] = $prev_status;
                    $GLOBALS['orderby'] = $prev_orderby;
                    $GLOBALS['order'] = $prev_order;
                    remove_filter('all_plugins', $cb_all, 10);
                    remove_filter('show_advanced_plugins', $cb_adv, 10);
                    remove_filter('show_network_active_plugins', $cb_net, 10);
                    remove_filter('plugins_list', $cb_list, 10);
                    remove_filter('plugins_list_status_text', $cb_st_txt, 10);
                    remove_filter('plugin_action_links', $cb_pal, 10);
                    remove_filter('network_admin_plugin_action_links', $cb_npal, 10);
                    remove_filter('plugin_row_meta', $cb_prm, 10);
                    remove_action('after_plugin_row_meta', $cb_aprm, 10);
                    remove_filter('plugin_auto_update_setting_html', $cb_pau, 10);
                    remove_action('manage_plugins_custom_column', $cb_mcc, 10);
                    remove_action('after_plugin_row', $cb_apr, 10);
                    remove_filter('manage_plugins_columns', $cb_cols, 10);
                    remove_filter('plugins_auto_update_enabled', '__return_true', 999);
                }
                break;
            case 'comments_users_list_tables_all':
                require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-comments-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-users-list-table.php';
                $events = [];
                $cb_cqa = static function ($args) use (&$events) { $events[] = 'comments_list_table_query_args'; return $args; };
                $cb_cpp = static function ($n, $st) use (&$events) { $events[] = "comments_per_page:{$st}"; return 20; };
                $cb_csl = static function ($links) use (&$events) { $events[] = 'comment_status_links'; return $links; };
                $cb_rmc = static function () use (&$events) { $events[] = 'restrict_manage_comments'; };
                $cb_mcn = static function ($st, $w) use (&$events) { $events[] = "manage_comments_nav:{$st}:{$w}"; };
                $cb_ctd = static function ($types) use (&$events) { $events[] = 'admin_comment_types_dropdown'; return $types; };
                $cb_cra = static function ($acts, $c) use (&$events) { $events[] = 'comment_row_actions'; return $acts; };
                $cb_cep = static function ($c) use (&$events) { $events[] = 'comment_edit_pre'; return $c; };
                $cb_ce = static function ($e, $c) use (&$events) { $events[] = 'comment_email'; return $e; };
                $cb_mcc = static function ($col, $cid) use (&$events) { $events[] = "manage_comments_custom_column:{$col}"; };
                $cb_ccols = static function ($cols) { $cols['wprs_cc'] = 'WPRS CC'; return $cols; };

                $cb_uqa = static function ($args) use (&$events) { $events[] = 'users_list_table_query_args'; return $args; };
                $cb_rmu = static function ($w) use (&$events) { $events[] = "restrict_manage_users:{$w}"; };
                $cb_muet = static function ($w) use (&$events) { $events[] = "manage_users_extra_tablenav:{$w}"; };
                $cb_ura = static function ($acts, $u) use (&$events) { $events[] = 'user_row_actions'; return $acts; };
                $cb_mucc = static function ($out, $col, $uid) use (&$events) { $events[] = "manage_users_custom_column:{$col}"; return 'custom-u'; };
                $cb_grl = static function ($roles, $u) use (&$events) { $events[] = 'get_role_list'; return $roles; };
                $cb_ucols = static function ($cols) { $cols['wprs_uc'] = 'WPRS UC'; return $cols; };

                add_filter('comments_list_table_query_args', $cb_cqa, 10);
                add_filter('comments_per_page', $cb_cpp, 10, 2);
                add_filter('comment_status_links', $cb_csl, 10);
                add_action('restrict_manage_comments', $cb_rmc, 10);
                add_action('manage_comments_nav', $cb_mcn, 10, 2);
                add_filter('admin_comment_types_dropdown', $cb_ctd, 10);
                add_filter('comment_row_actions', $cb_cra, 10, 2);
                add_filter('comment_edit_pre', $cb_cep, 10);
                add_filter('comment_email', $cb_ce, 10, 2);
                add_action('manage_comments_custom_column', $cb_mcc, 10, 2);
                add_filter('manage_edit-comments_columns', $cb_ccols, 10);

                add_filter('users_list_table_query_args', $cb_uqa, 10);
                add_action('restrict_manage_users', $cb_rmu, 10);
                add_action('manage_users_extra_tablenav', $cb_muet, 10);
                add_filter('user_row_actions', $cb_ura, 10, 2);
                add_filter('manage_users_custom_column', $cb_mucc, 10, 3);
                add_filter('get_role_list', $cb_grl, 10, 2);
                add_filter('manage_users_columns', $cb_ucols, 10);

                $prev_scr = $GLOBALS['current_screen'] ?? null;
                $prev_req = $_REQUEST;
                $prev_req_uri = $_SERVER['REQUEST_URI'] ?? null;
                $_SERVER['REQUEST_URI'] = '/wp-admin/users.php';
                try {
                    // --- WP_Comments_List_Table ---
                    set_current_screen('edit-comments');
                    $_REQUEST = [];
                    $ctbl = new class(['screen' => get_current_screen()]) extends WP_Comments_List_Table {
                        public function pub_views() { return $this->get_views(); }
                        public function pub_bulk() { return $this->get_bulk_actions(); }
                        public function pub_sortable() { return array_keys($this->get_sortable_columns()); }
                        public function pub_primary() { return $this->get_default_primary_column_name(); }
                    };
                    $c_ajax = $ctbl->ajax_user_can();
                    $c_avatar = $ctbl->floated_admin_avatar('Alice', 1);
                    $c_avatar_ok = str_ends_with($c_avatar, ' Alice');
                    $c_cols = array_keys($ctbl->get_columns());
                    $c_sortable = $ctbl->pub_sortable();
                    $c_primary = $ctbl->pub_primary();
                    $ctbl->prepare_items();
                    $c_views_keys = array_keys($ctbl->pub_views());
                    $c_bulk_keys = array_keys($ctbl->pub_bulk());
                    ob_start();
                    $ctbl->no_items();
                    $c_no_items = ob_get_clean();
                    $_REQUEST['delete_all'] = '1';
                    $c_cur_act = $ctbl->current_action();
                    unset($_REQUEST['delete_all']);
                    ob_start();
                    $ctbl->display();
                    $c_disp_html = ob_get_clean();
                    $c_disp_ok = str_contains($c_disp_html, 'id="the-comment-list"')
                        && str_contains($c_disp_html, 'id="the-extra-comment-list"')
                        && str_contains($c_disp_html, 'id="filter-by-comment-type"');

                    // --- WP_Users_List_Table ---
                    set_current_screen('users');
                    $_REQUEST = [];
                    $utbl = new class(['screen' => get_current_screen()]) extends WP_Users_List_Table {
                        public function pub_views() { return array_keys($this->get_views()); }
                        public function pub_bulk() { return array_keys($this->get_bulk_actions()); }
                        public function pub_extra($w) { ob_start(); $this->extra_tablenav($w); return ob_get_clean(); }
                        public function pub_sortable() { return array_keys($this->get_sortable_columns()); }
                        public function pub_primary() { return $this->get_default_primary_column_name(); }
                    };
                    $u_ajax = $utbl->ajax_user_can();
                    $u_cols = array_keys($utbl->get_columns());
                    $u_sortable = $utbl->pub_sortable();
                    $u_primary = $utbl->pub_primary();
                    $utbl->prepare_items();
                    $u_views = $utbl->pub_views();
                    $u_bulk = $utbl->pub_bulk();
                    ob_start();
                    $utbl->no_items();
                    $u_no_items = ob_get_clean();
                    $u_extra_top = $utbl->pub_extra('top');
                    $u_extra_ok = str_contains($u_extra_top, 'id="new_role"');
                    $_REQUEST['changeit'] = '1';
                    $u_cur_act = $utbl->current_action();
                    unset($_REQUEST['changeit']);
                    ob_start();
                    $utbl->display_rows();
                    $u_rows_html = ob_get_clean();
                    $u_rows_ok = str_contains($u_rows_html, "id='user-1'")
                        && str_contains($u_rows_html, 'custom-u');

                    $val = [
                        'c_ajax' => $c_ajax,
                        'c_avatar_ok' => $c_avatar_ok,
                        'c_cols' => $c_cols,
                        'c_sortable' => $c_sortable,
                        'c_primary' => $c_primary,
                        'c_views_keys' => $c_views_keys,
                        'c_bulk_keys' => $c_bulk_keys,
                        'c_no_items' => $c_no_items,
                        'c_cur_act' => $c_cur_act,
                        'c_disp_ok' => $c_disp_ok,
                        'u_ajax' => $u_ajax,
                        'u_cols' => $u_cols,
                        'u_sortable' => $u_sortable,
                        'u_primary' => $u_primary,
                        'u_views' => $u_views,
                        'u_bulk' => $u_bulk,
                        'u_no_items' => $u_no_items,
                        'u_extra_ok' => $u_extra_ok,
                        'u_cur_act' => $u_cur_act,
                        'u_rows_ok' => $u_rows_ok,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    $GLOBALS['current_screen'] = $prev_scr;
                    $_REQUEST = $prev_req;
                    if ($prev_req_uri === null) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $prev_req_uri; }
                    remove_filter('comments_list_table_query_args', $cb_cqa, 10);
                    remove_filter('comments_per_page', $cb_cpp, 10);
                    remove_filter('comment_status_links', $cb_csl, 10);
                    remove_action('restrict_manage_comments', $cb_rmc, 10);
                    remove_action('manage_comments_nav', $cb_mcn, 10);
                    remove_filter('admin_comment_types_dropdown', $cb_ctd, 10);
                    remove_filter('comment_row_actions', $cb_cra, 10);
                    remove_filter('comment_edit_pre', $cb_cep, 10);
                    remove_filter('comment_email', $cb_ce, 10);
                    remove_action('manage_comments_custom_column', $cb_mcc, 10);
                    remove_filter('manage_edit-comments_columns', $cb_ccols, 10);
                    remove_filter('users_list_table_query_args', $cb_uqa, 10);
                    remove_action('restrict_manage_users', $cb_rmu, 10);
                    remove_action('manage_users_extra_tablenav', $cb_muet, 10);
                    remove_filter('user_row_actions', $cb_ura, 10);
                    remove_filter('manage_users_custom_column', $cb_mucc, 10);
                    remove_filter('get_role_list', $cb_grl, 10);
                    remove_filter('manage_users_columns', $cb_ucols, 10);
                }
                break;
            case 'plugin_install_and_upgrader_all':
                require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-plugin-install-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/plugin-install.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-upgrader.php';
                require_once ABSPATH . 'wp-admin/includes/file.php';
                $abs_arg = rtrim((string) ($cargs[0] ?? ABSPATH), '/');
                $scratch = rtrim((string) ($cargs[1] ?? ''), '/');
                $plug_zip = $scratch . '/wprs-probe-plug.zip';
                $lang_zip = $scratch . '/wprs-lp-de_DE.zip';
                $core_zip = $scratch . '/wprs-core-empty.zip';

                $events = [];
                $prev_scr = $GLOBALS['current_screen'] ?? null;
                $prev_req = $_REQUEST;
                $prev_tabs = $GLOBALS['tabs'] ?? null;
                $prev_tab = $GLOBALS['tab'] ?? null;
                $prev_upd_trans = get_site_transient('update_plugins');

                $cb_pi_tabs = static function ($t) use (&$events) { $events[] = 'install_plugins_tabs'; return $t; };
                $cb_pi_nonmenu = static function ($t) use (&$events) { $events[] = 'install_plugins_nonmenu_tabs'; return $t; };
                $cb_pi_hdr = static function () use (&$events) { $events[] = 'install_plugins_table_header'; };
                $cb_pi_desc = static function ($d) use (&$events) { $events[] = 'plugin_install_description'; return $d . '<!--desc-filtered-->'; };
                $cb_pi_links = static function ($l) use (&$events) { $events[] = 'plugin_install_action_links'; $l[] = '<!--link-filtered-->'; return $l; };
                $cb_pi_api = static function ($res, $action, $args) {
                    if ($action === 'plugin_information' && isset($args->slug) && $args->slug === 'dep-slug') {
                        return (object) ['name' => 'Dep Plugin', 'slug' => 'dep-slug', 'version' => '1.0'];
                    }
                    if ($action === 'query_plugins') {
                        $p1 = [
                            'name' => 'Beta Plug',
                            'slug' => 'beta-plug',
                            'version' => '1.0',
                            'author' => 'Alice',
                            'short_description' => '<b>Small</b> plugin.',
                            'requires' => '6.0',
                            'requires_php' => '7.4',
                            'tested' => '9.9',
                            'rating' => 80,
                            'num_ratings' => 5,
                            'active_installs' => 0,
                            'last_updated' => '2026-01-01 00:00:00',
                            'icons' => ['default' => 'http://example.test/icon.png'],
                            'group' => 'grp1',
                        ];
                        $p2 = [
                            'name' => 'Alpha Plug',
                            'slug' => 'alpha-plug',
                            'version' => '2.0',
                            'author' => 'Bob',
                            'short_description' => 'Popular plugin.',
                            'requires' => '6.0',
                            'requires_php' => '7.4',
                            'tested' => '9.9',
                            'rating' => 100,
                            'num_ratings' => 42,
                            'active_installs' => 2500000,
                            'last_updated' => '2026-01-01 00:00:00',
                            'icons' => ['svg' => 'http://example.test/icon.svg'],
                            'requires_plugins' => ['dep-slug'],
                            'group' => 'grp1',
                        ];
                        return (object) [
                            'info' => ['results' => 2, 'groups' => ['grp1' => 'Tools']],
                            'plugins' => [(object) $p1, (object) $p2],
                        ];
                    }
                    return $res;
                };

                $cb_up_opts = static function ($o) use (&$events) { $events[] = 'upgrader_package_options'; return $o; };
                $cb_up_pre = static function ($r) use (&$events) { $events[] = 'upgrader_pre_install'; return $r; };
                $cb_up_src = static function ($s) use (&$events) { $events[] = 'upgrader_source_selection'; return $s; };
                $cb_up_clr = static function ($r) use (&$events) { $events[] = 'upgrader_clear_destination'; return $r; };
                $cb_up_post = static function ($r) use (&$events) { $events[] = 'upgrader_post_install'; return $r; };
                $cb_up_res = static function ($r) use (&$events) { $events[] = 'upgrader_install_package_result'; return $r; };
                $cb_up_done = static function ($u, $extra) use (&$events) {
                    $t = is_array($extra) ? ($extra['type'] ?? '') : '';
                    $events[] = 'upgrader_process_complete:' . $t;
                };
                $cb_up_over = static function ($pkg, $data, $type) use (&$events) {
                    $events[] = 'upgrader_overwrote_package:' . $type;
                };
                $cb_fb = static function ($msg) use (&$events) {
                    $events[] = 'update_feedback';
                    return $msg;
                };
                $cb_ssl = static function ($verify, $url) use (&$events) {
                    $events[] = 'https_local_ssl_verify';
                    return true;
                };
                $cb_au_dbg = static function ($send) use (&$events) {
                    $events[] = 'automatic_updates_send_debug_email';
                    return false;
                };
                $cb_au_done = static function ($res) use (&$events) {
                    $events[] = 'automatic_updates_complete';
                };
                $cb_au_pre = static function ($type) use (&$events) {
                    $events[] = 'pre_auto_update:' . $type;
                    throw new RuntimeException('WPRS_STOP_AU');
                };
                $cb_pre_mail = static function () { return true; };

                $readme_path = ABSPATH . 'readme.html';
                $readme_md5 = file_exists($readme_path) ? md5_file($readme_path) : md5('');
                $checksum_mode = 'ok';
                $cb_http = static function ($pre, $parsed, $url) use (&$checksum_mode, $readme_md5) {
                    if (str_contains($url, 'checksums')) {
                        $want = $checksum_mode === 'ok' ? $readme_md5 : '00000000000000000000000000000000';
                        return [
                            'headers' => [],
                            'body' => json_encode(['checksums' => ['readme.html' => $want]]),
                            'response' => ['code' => 200, 'message' => 'OK'],
                            'cookies' => [],
                            'filename' => null,
                        ];
                    }
                    if (str_contains($url, 'wp_scrape_key=')) {
                        parse_str((string) parse_url($url, PHP_URL_QUERY), $q);
                        $k = $q['wp_scrape_key'] ?? '';
                        $body = "###### wp_scraping_result_start:{$k} ######\ntrue\n###### wp_scraping_result_end:{$k} ######";
                        return [
                            'headers' => [],
                            'body' => $body,
                            'response' => ['code' => 200, 'message' => 'OK'],
                            'cookies' => [],
                            'filename' => null,
                        ];
                    }
                    return new WP_Error('wprs_offline', 'offline');
                };

                add_filter('install_plugins_tabs', $cb_pi_tabs, 10, 1);
                add_filter('install_plugins_nonmenu_tabs', $cb_pi_nonmenu, 10, 1);
                add_action('install_plugins_table_header', $cb_pi_hdr, 10, 0);
                add_filter('plugin_install_description', $cb_pi_desc, 10, 2);
                add_filter('plugin_install_action_links', $cb_pi_links, 10, 2);
                add_filter('plugins_api', $cb_pi_api, 10, 3);
                add_filter('pre_http_request', $cb_http, 10, 3);
                add_filter('pre_wp_mail', $cb_pre_mail, 10, 2);

                $cleanup_dirs = [];
                $cleanup_files = [];
                try {
                    // 1. WP_Plugin_Install_List_Table
                    set_current_screen('plugin-install');
                    $_REQUEST = ['tab' => 'popular'];
                    set_site_transient('update_plugins', (object) [
                        'no_update' => ['installed-a/a.php' => (object) ['slug' => 'installed-a', 'plugin' => 'installed-a/a.php']],
                        'response' => ['upgrade-b/b.php' => (object) ['slug' => 'upgrade-b', 'plugin' => 'upgrade-b/b.php']],
                    ], 3600);
                    $pitbl = new class(['screen' => get_current_screen(), 'singular' => 'plugin', 'plural' => 'plugins']) extends WP_Plugin_Install_List_Table {
                        public function pub_slugs() { return $this->get_installed_plugin_slugs(); }
                        public function pub_views() { return array_keys($this->get_views()); }
                        public function pub_classes() { return $this->get_table_classes(); }
                    };
                    $pitbl->orderby = 'active_installs';
                    $pitbl->order = 'DESC';
                    $pi_ajax = $pitbl->ajax_user_can();
                    $pi_installed_slugs = $pitbl->pub_slugs();
                    $pi_classes = $pitbl->pub_classes();
                    $pi_cols_empty = empty($pitbl->get_columns());
                    $pitbl->prepare_items();
                    $pi_views_keys = $pitbl->pub_views();
                    ob_start();
                    $pitbl->views();
                    $pi_views_html = ob_get_clean();
                    $pi_views_ok = str_contains($pi_views_html, 'wp-filter')
                        && str_contains($pi_views_html, 'filter-links')
                        && str_contains($pi_views_html, 'search-plugins');
                    ob_start();
                    $pitbl->display();
                    $pi_disp_html = ob_get_clean();
                    $pi_disp_ok = str_contains($pi_disp_html, 'plugin-card-alpha-plug')
                        && str_contains($pi_disp_html, 'plugin-dependencies')
                        && str_contains($pi_disp_html, 'more-details-link')
                        && str_contains($pi_disp_html, '2+ Million Active Installations')
                        && str_contains($pi_disp_html, 'Less Than 10 Active Installations')
                        && str_contains($pi_disp_html, '<!--desc-filtered-->')
                        && str_contains($pi_disp_html, '<!--link-filtered-->');
                    $first_item = reset($pitbl->items);
                    $pi_order_first = is_array($first_item) ? ($first_item['slug'] ?? '') : ($first_item->slug ?? '');
                    ob_start();
                    $pitbl->no_items();
                    $pi_no_items_html = ob_get_clean();
                    $pi_no_items_ok = str_contains($pi_no_items_html, 'No plugins found.');

                    // 2. WP_Upgrader
                    WP_Filesystem();
                    add_filter('upgrader_package_options', $cb_up_opts, 10, 1);
                    add_filter('upgrader_pre_install', $cb_up_pre, 10, 2);
                    add_filter('upgrader_source_selection', $cb_up_src, 10, 4);
                    add_filter('upgrader_clear_destination', $cb_up_clr, 10, 4);
                    add_filter('upgrader_post_install', $cb_up_post, 10, 3);
                    add_filter('upgrader_install_package_result', $cb_up_res, 10, 2);
                    add_action('upgrader_process_complete', $cb_up_done, 10, 2);
                    add_action('upgrader_overwrote_package', $cb_up_over, 10, 3);
                    add_filter('update_feedback', $cb_fb, 10, 1);

                    $skin = new Automatic_Upgrader_Skin();
                    $upg = new WP_Upgrader($skin);
                    $upg->init();
                    $up_dest = $scratch . '/dest';
                    mkdir($up_dest, 0777, true);
                    file_put_contents($up_dest . '/stale.txt', 'old');
                    $up_fs_ok = ($upg->fs_connect([WP_CONTENT_DIR, $up_dest]) === true);

                    $upg->maintenance_mode(true);
                    $up_maint_on = file_exists(ABSPATH . '.maintenance');
                    $upg->maintenance_mode(false);
                    $up_maint_off = !file_exists(ABSPATH . '.maintenance');

                    $tb_src = $scratch . '/tb_src';
                    mkdir($tb_src . '/wprs-tb-probe', 0777, true);
                    file_put_contents($tb_src . '/wprs-tb-probe/p.php', '<?php');
                    $tb_args = ['slug' => 'wprs-tb-probe', 'src' => $tb_src, 'dir' => 'plugins'];
                    $tb_move = $upg->move_to_temp_backup_dir($tb_args);
                    $up_tb_move_ok = ($tb_move === true) && is_dir(WP_CONTENT_DIR . '/upgrade-temp-backup/plugins/wprs-tb-probe');
                    $tb_rest = $upg->restore_temp_backup([$tb_args]);
                    $up_tb_restore_ok = ($tb_rest === true) && is_dir($tb_src . '/wprs-tb-probe');
                    $upg->move_to_temp_backup_dir($tb_args);
                    $tb_del = $upg->delete_temp_backup([$tb_args]);
                    $up_tb_delete_ok = ($tb_del === true) && !is_dir(WP_CONTENT_DIR . '/upgrade-temp-backup/plugins/wprs-tb-probe');

                    $run_res = $upg->run([
                        'package' => $plug_zip,
                        'destination' => $up_dest,
                        'clear_destination' => true,
                        'clear_working' => true,
                        'hook_extra' => ['type' => 'generic', 'action' => 'install'],
                    ]);
                    $up_run_ok = is_array($run_res) && file_exists($up_dest . '/wprs-probe-plug.php');

                    // 3. Plugin_Upgrader
                    $pu = new Plugin_Upgrader(new Automatic_Upgrader_Skin());
                    $pu->init();
                    $pu->upgrade_strings();
                    $old_plug_dir = WP_PLUGIN_DIR . '/wprs-old-plug';
                    mkdir($old_plug_dir, 0777, true);
                    file_put_contents($old_plug_dir . '/wprs-old-plug.php', '<?php');
                    $cleanup_dirs[] = $old_plug_dir;
                    $del_res = $pu->delete_old_plugin(true, WP_PLUGIN_DIR, WP_PLUGIN_DIR, ['plugin' => 'wprs-old-plug/wprs-old-plug.php']);
                    $pl_del_old_ok = ($del_res === true) && !is_dir($old_plug_dir);

                    $cleanup_dirs[] = WP_PLUGIN_DIR . '/wprs-probe-plug';
                    $inst_res = $pu->install($plug_zip, ['clear_update_cache' => true, 'overwrite_package' => true]);
                    $pl_install_ok = ($inst_res === true) && file_exists(WP_PLUGIN_DIR . '/wprs-probe-plug/wprs-probe-plug.php');

                    delete_site_transient('update_plugins');
                    $bulk_res = $pu->bulk_upgrade(['wprs-up-to-date/p.php'], ['clear_update_cache' => false]);
                    $pl_bulk_ok = is_array($bulk_res) && (($bulk_res['wprs-up-to-date/p.php'] ?? false) === true);

                    // 4. Core_Upgrader
                    $cu = new Core_Upgrader(new Automatic_Upgrader_Skin());
                    $checksum_mode = 'ok';
                    $core_check_ok = $cu->check_files();
                    $checksum_mode = 'bad';
                    $core_check_bad = $cu->check_files();

                    $cu_latest = $cu->upgrade((object) ['response' => 'latest']);
                    $core_up_to_date = is_wp_error($cu_latest) ? $cu_latest->get_error_code() : '';

                    WP_Upgrader::create_lock('core_updater', 60);
                    $core_zip_php = $scratch . '/wprs-core-empty-php.zip';
                    copy($core_zip, $core_zip_php);
                    $cu_offer = (object) [
                        'response' => 'upgrade',
                        'version' => '9.9.9',
                        'current' => '9.9.9',
                        'partial_version' => '',
                        'new_bundled' => '',
                        'packages' => (object) ['full' => $core_zip_php, 'no_content' => '', 'partial' => '', 'new_bundled' => '', 'rollback' => ''],
                    ];
                    $cu_lock_res = $cu->upgrade($cu_offer, ['pre_check_md5' => false]);
                    $core_locked = is_wp_error($cu_lock_res) ? $cu_lock_res->get_error_code() : '';
                    WP_Upgrader::release_lock('core_updater');

                    $cb_softfail = static function ($reply, $pkg) use ($core_zip_php) {
                        if ($pkg === $core_zip_php) {
                            $err = new WP_Error('sig_soft', 'softfail msg');
                            $err->add_data($core_zip_php, 'softfail-filename');
                            return $err;
                        }
                        return $reply;
                    };
                    add_filter('upgrader_pre_download', $cb_softfail, 10, 2);
                    $cu_copy_res = $cu->upgrade($cu_offer, ['pre_check_md5' => false]);
                    remove_filter('upgrader_pre_download', $cb_softfail, 10);
                    $core_copy_err = is_wp_error($cu_copy_res) ? $cu_copy_res->get_error_code() : '';

                    // 5. Language_Pack_Upgrader
                    $lp = new Language_Pack_Upgrader(new Automatic_Upgrader_Skin());
                    $lp->init();
                    $lp->upgrade_strings();
                    $lp_clr_dir = $scratch . '/lp_clr';
                    mkdir($lp_clr_dir, 0777, true);
                    file_put_contents($lp_clr_dir . '/wprs-lp-de_DE.po', 'po');
                    file_put_contents($lp_clr_dir . '/wprs-lp-de_DE.mo', 'mo');
                    $lp->skin->language_update = (object) ['type' => 'plugin', 'slug' => 'wprs-lp', 'language' => 'de_DE'];
                    $lp_clr_res = $lp->clear_destination($lp_clr_dir . '/');
                    $lp_clear_ok = ($lp_clr_res === true) && !file_exists($lp_clr_dir . '/wprs-lp-de_DE.po');

                    $lp_offer = (object) [
                        'type' => 'plugin',
                        'slug' => 'wprs-lp',
                        'language' => 'de_DE',
                        'version' => '1.0',
                        'package' => $lang_zip,
                    ];
                    $cleanup_files[] = WP_LANG_DIR . '/plugins/wprs-lp-de_DE.po';
                    $cleanup_files[] = WP_LANG_DIR . '/plugins/wprs-lp-de_DE.mo';
                    $lp_bulk = $lp->bulk_upgrade([$lp_offer], ['clear_update_cache' => false]);
                    $lp_bulk_ok = is_array($lp_bulk) && file_exists(WP_LANG_DIR . '/plugins/wprs-lp-de_DE.po');

                    // 6. WP_Automatic_Updater remaining hooks
                    add_filter('https_local_ssl_verify', $cb_ssl, 10, 2);
                    add_filter('automatic_updates_send_debug_email', $cb_au_dbg, 10, 1);
                    add_action('automatic_updates_complete', $cb_au_done, 10, 1);
                    add_action('pre_auto_update', $cb_au_pre, 10, 3);
                    add_filter('automatic_updater_disabled', '__return_false', 999);
                    add_filter('file_mod_allowed', '__return_true', 999);
                    $au = new class extends WP_Automatic_Updater {
                        public function set_fake_results($r) { $this->update_results = $r; }
                        public function pub_has_fatal() { return $this->has_fatal_error(); }
                    };
                    $au_ssl_verify = false;
                    $cb_ssl_cap = static function ($v) use (&$au_ssl_verify) { $au_ssl_verify = (bool) $v; return $v; };
                    add_filter('https_local_ssl_verify', $cb_ssl_cap, 20, 1);
                    $upg->maintenance_mode(true);
                    $au->pub_has_fatal();
                    $upg->maintenance_mode(false);
                    remove_filter('https_local_ssl_verify', $cb_ssl_cap, 20);

                    $au->set_fake_results(['translation' => [(object) ['name' => 'T', 'item' => (object) [], 'result' => true, 'messages' => []]]]);
                    $au->run();
                    $au_run_ok = true;

                    $cb_au_allow = static function () { return true; };
                    $cb_au_novcs = static function () { return false; };
                    add_filter('auto_update_translation', $cb_au_allow, 10, 2);
                    add_filter('automatic_updates_is_vcs_checkout', $cb_au_novcs, 10, 2);
                    try {
                        $au->update('translation', (object) ['autoupdate' => true, 'language' => 'de_DE', 'type' => 'core']);
                    } catch (RuntimeException $e) {
                        if ($e->getMessage() !== 'WPRS_STOP_AU') {
                            throw $e;
                        }
                    } finally {
                        remove_filter('auto_update_translation', $cb_au_allow, 10);
                        remove_filter('automatic_updates_is_vcs_checkout', $cb_au_novcs, 10);
                        remove_filter('automatic_updater_disabled', '__return_false', 999);
                        remove_filter('file_mod_allowed', '__return_true', 999);
                    }

                    $val = [
                        'pi_ajax' => $pi_ajax,
                        'pi_installed_slugs' => $pi_installed_slugs,
                        'pi_classes' => $pi_classes,
                        'pi_cols_empty' => $pi_cols_empty,
                        'pi_views_keys' => $pi_views_keys,
                        'pi_views_ok' => $pi_views_ok,
                        'pi_disp_ok' => $pi_disp_ok,
                        'pi_order_first' => $pi_order_first,
                        'pi_no_items_ok' => $pi_no_items_ok,
                        'up_fs_ok' => $up_fs_ok,
                        'up_maint_on' => $up_maint_on,
                        'up_maint_off' => $up_maint_off,
                        'up_tb_move_ok' => $up_tb_move_ok,
                        'up_tb_restore_ok' => $up_tb_restore_ok,
                        'up_tb_delete_ok' => $up_tb_delete_ok,
                        'up_run_ok' => $up_run_ok,
                        'pl_del_old_ok' => $pl_del_old_ok,
                        'pl_install_ok' => $pl_install_ok,
                        'pl_bulk_ok' => $pl_bulk_ok,
                        'core_check_ok' => $core_check_ok,
                        'core_check_bad' => $core_check_bad,
                        'core_up_to_date' => $core_up_to_date,
                        'core_locked' => $core_locked,
                        'core_copy_err' => $core_copy_err,
                        'lp_clear_ok' => $lp_clear_ok,
                        'lp_bulk_ok' => $lp_bulk_ok,
                        'au_ssl_verify' => $au_ssl_verify,
                        'au_run_ok' => $au_run_ok,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    $GLOBALS['current_screen'] = $prev_scr;
                    $_REQUEST = $prev_req;
                    $GLOBALS['tabs'] = $prev_tabs;
                    $GLOBALS['tab'] = $prev_tab;
                    if ($prev_upd_trans === false) {
                        delete_site_transient('update_plugins');
                    } else {
                        set_site_transient('update_plugins', $prev_upd_trans, 3600);
                    }
                    @unlink(ABSPATH . '.maintenance');
                    WP_Upgrader::release_lock('core_updater');
                    WP_Upgrader::release_lock('auto_updater');
                    foreach ($cleanup_files as $f) {
                        if (file_exists($f)) { @unlink($f); }
                    }
                    foreach ($cleanup_dirs as $d) {
                        if (is_dir($d)) {
                            $it = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($d, FilesystemIterator::SKIP_DOTS), RecursiveIteratorIterator::CHILD_FIRST);
                            foreach ($it as $fi) {
                                $fi->isDir() ? @rmdir($fi->getPathname()) : @unlink($fi->getPathname());
                            }
                            @rmdir($d);
                        }
                    }
                    remove_filter('install_plugins_tabs', $cb_pi_tabs, 10);
                    remove_filter('install_plugins_nonmenu_tabs', $cb_pi_nonmenu, 10);
                    remove_action('install_plugins_table_header', $cb_pi_hdr, 10);
                    remove_filter('plugin_install_description', $cb_pi_desc, 10);
                    remove_filter('plugin_install_action_links', $cb_pi_links, 10);
                    remove_filter('plugins_api', $cb_pi_api, 10);
                    remove_filter('pre_http_request', $cb_http, 10);
                    remove_filter('pre_wp_mail', $cb_pre_mail, 10);
                    remove_filter('upgrader_package_options', $cb_up_opts, 10);
                    remove_filter('upgrader_pre_install', $cb_up_pre, 10);
                    remove_filter('upgrader_source_selection', $cb_up_src, 10);
                    remove_filter('upgrader_clear_destination', $cb_up_clr, 10);
                    remove_filter('upgrader_post_install', $cb_up_post, 10);
                    remove_filter('upgrader_install_package_result', $cb_up_res, 10);
                    remove_action('upgrader_process_complete', $cb_up_done, 10);
                    remove_action('upgrader_overwrote_package', $cb_up_over, 10);
                    remove_filter('update_feedback', $cb_fb, 10);
                    remove_filter('https_local_ssl_verify', $cb_ssl, 10);
                    remove_filter('automatic_updates_send_debug_email', $cb_au_dbg, 10);
                    remove_action('automatic_updates_complete', $cb_au_done, 10);
                    remove_action('pre_auto_update', $cb_au_pre, 10);
                }
                break;
            case 'ajax_and_misc_all':
                require_once ABSPATH . 'wp-admin/includes/ajax-actions.php';
                require_once ABSPATH . 'wp-admin/includes/plugin-install.php';
                require_once ABSPATH . 'wp-admin/includes/update-core.php';
                require_once ABSPATH . 'wp-admin/includes/update.php';
                require_once ABSPATH . 'wp-admin/includes/plugin.php';
                require_once ABSPATH . 'wp-admin/includes/file.php';
                require_once ABSPATH . 'wp-admin/includes/list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-plugin-install-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-plugins-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-requests-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-themes-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/nav-menu.php';
                require_once ABSPATH . 'wp-admin/includes/class-walker-nav-menu-edit.php';

                $scratch = rtrim((string) ($cargs[1] ?? ''), '/');
                $events = [];
                $prev_req = $_REQUEST;
                $prev_post = $_POST;
                $prev_get = $_GET;
                $prev_scr = $GLOBALS['current_screen'] ?? null;
                $prev_list_tbl = $GLOBALS['wp_list_table'] ?? null;
                $prev_tab = $GLOBALS['tab'] ?? null;
                $prev_s = $GLOBALS['s'] ?? null;
                $prev_upd_p = get_site_transient('update_plugins');
                $prev_upd_t = get_site_transient('update_themes');
                $prev_req_uri = $_SERVER['REQUEST_URI'] ?? null;
                $prev_http_host = $_SERVER['HTTP_HOST'] ?? null;
                if (empty($_SERVER['HTTP_HOST'])) { $_SERVER['HTTP_HOST'] = 'example.test'; }

                $die_throw = static function () {
                    throw new RuntimeException('WPRS_AJAX_DIE');
                };
                $die_handler = static function () use ($die_throw) { return $die_throw; };
                $call_ajax = static function (callable $fn) {
                    ob_start();
                    try {
                        $fn();
                    } catch (RuntimeException $e) {
                        if ($e->getMessage() !== 'WPRS_AJAX_DIE') {
                            ob_end_clean();
                            throw $e;
                        }
                    }
                    $raw = ob_get_clean();
                    return json_decode($raw, true);
                };

                $cb_http = static function ($pre, $parsed, $url) {
                    if (str_contains($url, 'checksums')) {
                        return [
                            'headers' => [],
                            'body' => json_encode(['checksums' => ['readme.html' => 'abc123']]),
                            'response' => ['code' => 200, 'message' => 'OK'],
                            'cookies' => [],
                            'filename' => null,
                        ];
                    }
                    return new WP_Error('wprs_offline', 'offline');
                };
                $cb_pi_api = static function ($res, $action, $args) {
                    if ($action === 'plugin_information') {
                        return (object) [
                            'name' => 'Info Plug',
                            'slug' => 'info-plug',
                            'version' => '1.2',
                            'author' => 'Alice',
                            'requires' => '6.0',
                            'tested' => '9.9',
                            'sections' => ['description' => '<p>Hello info</p>'],
                            'download_link' => '',
                        ];
                    }
                    if ($action === 'hot_tags') {
                        return new WP_Error('wprs_tags', 'No tags');
                    }
                    if ($action === 'query_plugins') {
                        return (object) [
                            'info' => ['results' => 0],
                            'plugins' => [],
                        ];
                    }
                    return $res;
                };
                $cb_all_plugins = static function ($p) use (&$events) { $events[] = 'all_plugins'; return $p; };
                $cb_hb_npr = static function ($r) use (&$events) { $events[] = 'heartbeat_nopriv_received'; return $r; };
                $cb_hb_nps = static function ($r) use (&$events) { $events[] = 'heartbeat_nopriv_send'; return $r; };
                $cb_hb_npt = static function () use (&$events) { $events[] = 'heartbeat_nopriv_tick'; };
                $cb_hb_r = static function ($r) use (&$events) { $events[] = 'heartbeat_received'; return $r; };
                $cb_hb_s = static function ($r) use (&$events) { $events[] = 'heartbeat_send'; return $r; };
                $cb_hb_t = static function () use (&$events) { $events[] = 'heartbeat_tick'; };
                $cb_rn = static function ($r) use (&$events) { $events[] = 'wp_refresh_nonces'; return $r; };
                $cb_ac = static function () use (&$events) { $events[] = 'autocomplete_users_for_site_admins'; return true; };
                $cb_walk = static function ($w) use (&$events) { $events[] = 'wp_edit_nav_menu_walker'; return $w; };
                $cb_nmb = static function ($o) use (&$events) { $events[] = 'nav_menu_meta_box_object'; return $o; };
                $cb_lw = static function () use (&$events) { $events[] = 'load-widgets.php'; };
                $cb_wp = static function () use (&$events) { $events[] = 'widgets.php'; };
                $cb_sas = static function () use (&$events) { $events[] = 'sidebar_admin_setup'; };
                $cb_dw = static function () use (&$events) { $events[] = 'delete_widget'; };
                $cb_plw = static function ($w) use (&$events) { $events[] = 'wp_check_post_lock_window'; return $w; };
                $cb_pr_col = static function ($col) use (&$events) { $events[] = 'privacy_col:' . $col; };
                $cb_nm_cf = static function () use (&$events) { $events[] = 'wp_nav_menu_item_custom_fields'; };
                $cb_tal = static function ($a) use (&$events) { $events[] = 'theme_action_links'; $a['custom'] = 'X'; return $a; };
                $cb_ltc = static function ($c) use (&$events) { $events[] = 'wp_list_table_class_name'; return $c; };

                add_filter('wp_doing_ajax', '__return_true', 999);
                add_filter('wp_die_ajax_handler', $die_handler, 999);
                add_filter('wp_die_handler', $die_handler, 999);
                add_filter('pre_http_request', $cb_http, 10, 3);
                add_filter('plugins_api', $cb_pi_api, 10, 3);
                add_filter('all_plugins', $cb_all_plugins, 10, 1);
                add_filter('heartbeat_nopriv_received', $cb_hb_npr, 10, 3);
                add_filter('heartbeat_nopriv_send', $cb_hb_nps, 10, 2);
                add_action('heartbeat_nopriv_tick', $cb_hb_npt, 10, 2);
                add_filter('heartbeat_received', $cb_hb_r, 10, 3);
                add_filter('heartbeat_send', $cb_hb_s, 10, 2);
                add_action('heartbeat_tick', $cb_hb_t, 10, 2);
                add_filter('wp_refresh_nonces', $cb_rn, 10, 3);
                add_filter('autocomplete_users_for_site_admins', $cb_ac, 10, 1);
                add_filter('wp_edit_nav_menu_walker', $cb_walk, 10, 2);
                add_filter('nav_menu_meta_box_object', $cb_nmb, 10, 1);
                add_action('load-widgets.php', $cb_lw, 10, 0);
                add_action('widgets.php', $cb_wp, 10, 0);
                add_action('sidebar_admin_setup', $cb_sas, 10, 0);
                add_action('delete_widget', $cb_dw, 10, 3);
                add_filter('wp_check_post_lock_window', $cb_plw, 10, 1);
                add_action('manage_export-personal-data_custom_column', $cb_pr_col, 10, 2);
                add_action('wp_nav_menu_item_custom_fields', $cb_nm_cf, 10, 5);
                add_filter('theme_action_links', $cb_tal, 10, 3);
                add_filter('wp_list_table_class_name', $cb_ltc, 10, 2);

                try {
                    // 1. ajax-actions.php 12 functions
                    $pw1 = $call_ajax('wp_ajax_generate_password');
                    $pw2 = $call_ajax('wp_ajax_nopriv_generate_password');
                    $aj_pw_ok = ($pw1['success'] ?? false) === true && strlen((string) ($pw1['data'] ?? '')) === 24
                        && ($pw2['success'] ?? false) === true && strlen((string) ($pw2['data'] ?? '')) === 24;

                    $upd_nonce = wp_create_nonce('updates');
                    $_REQUEST = ['_ajax_nonce' => $upd_nonce];
                    $_POST = [];
                    $aj_it_empty = $call_ajax('wp_ajax_install_theme');
                    $aj_ut_empty = $call_ajax('wp_ajax_update_theme');
                    $aj_dt_empty = $call_ajax('wp_ajax_delete_theme');
                    $aj_ip_empty = $call_ajax('wp_ajax_install_plugin');
                    $aj_ap_empty = $call_ajax('wp_ajax_activate_plugin');
                    $aj_up_empty = $call_ajax('wp_ajax_update_plugin');
                    $aj_dp_empty = $call_ajax('wp_ajax_delete_plugin');

                    $_POST = ['slug' => 'nonexistent-theme-xyz'];
                    $aj_dt_missing = $call_ajax('wp_ajax_delete_theme');

                    $_POST = ['s' => '', 'pagenow' => 'plugins'];
                    $aj_sp = $call_ajax('wp_ajax_search_plugins');
                    $_POST = ['s' => '', 'pagenow' => 'plugin-install'];
                    $_REQUEST['tab'] = 'search';
                    $aj_sip = $call_ajax('wp_ajax_search_install_plugins');
                    $_POST = [];
                    $aj_edit_err = $call_ajax('wp_ajax_edit_theme_plugin_file');

                    // 2. ajax-actions.php hooks
                    $r_np = apply_filters('heartbeat_nopriv_received', [], [], 'front');
                    $r_np = apply_filters('heartbeat_nopriv_send', $r_np, 'front');
                    do_action('heartbeat_nopriv_tick', $r_np, 'front');
                    $r_hb = apply_filters('heartbeat_received', [], [], 'dashboard');
                    $r_hb = apply_filters('heartbeat_send', $r_hb, 'dashboard');
                    do_action('heartbeat_tick', $r_hb, 'dashboard');
                    apply_filters('wp_refresh_nonces', $r_hb, [], 'dashboard');
                    $hk_ac = (bool) apply_filters('autocomplete_users_for_site_admins', false);
                    $hk_walker = (string) apply_filters('wp_edit_nav_menu_walker', 'Walker_Nav_Menu_Edit', 1);
                    apply_filters('nav_menu_meta_box_object', (object) ['name' => 'post']);
                    do_action('load-widgets.php');
                    do_action('widgets.php');
                    do_action('sidebar_admin_setup');
                    do_action('delete_widget', 'text-2', 'sidebar-1', 'text');
                    $hk_lock = (int) apply_filters('wp_check_post_lock_window', 150);

                    // 3. plugin-install.php 3 functions
                    set_current_screen('plugin-install');
                    $GLOBALS['tab'] = 'featured';
                    $GLOBALS['wp_list_table'] = new WP_Plugin_Install_List_Table(['screen' => get_current_screen()]);
                    ob_start();
                    display_plugins_table();
                    $pi_dpt_ok = str_contains(ob_get_clean(), 'id="plugin-filter"');
                    ob_start();
                    install_dashboard();
                    $pi_dash_html = ob_get_clean();
                    $pi_dash_ok = str_contains($pi_dash_html, 'plugins-popular-tags-wrapper')
                        && str_contains($pi_dash_html, 'Popular tags');
                    $GLOBALS['tab'] = 'plugin-information';
                    $_REQUEST['plugin'] = 'info-plug';
                    $_REQUEST['section'] = 'description';
                    $cb_iframe_stop = static function () {
                        throw new RuntimeException('WPRS_IFRAME_DONE');
                    };
                    add_action('admin_footer', $cb_iframe_stop, 1);
                    ob_start();
                    try {
                        install_plugin_information();
                    } catch (RuntimeException $e) {
                        if ($e->getMessage() !== 'WPRS_IFRAME_DONE') {
                            ob_end_clean();
                            throw $e;
                        }
                    } finally {
                        remove_action('admin_footer', $cb_iframe_stop, 1);
                    }
                    $pi_info_html = ob_get_clean();
                    $pi_info_ok = str_contains($pi_info_html, 'plugin-information-title')
                        && str_contains($pi_info_html, 'Info Plug')
                        && str_contains($pi_info_html, 'Hello info');

                    // 4. update-core.php 3 functions
                    WP_Filesystem();
                    _preload_old_requests_classes_and_interfaces(ABSPATH);
                    ob_start();
                    _redirect_to_about_wordpress('7.1.4');
                    $uc_redir_empty = (ob_get_clean() === '');
                    $bad_from = $scratch . '/insane';
                    mkdir($bad_from, 0777, true);
                    $uc_res = update_core($bad_from, ABSPATH);
                    $uc_insane_code = is_wp_error($uc_res) ? $uc_res->get_error_code() : '';

                    // 5. update.php 3 functions
                    $cs = get_core_checksums('7.1.4', 'en_US');
                    $upd_cs_val = is_array($cs) ? ($cs['readme.html'] ?? '') : '';

                    set_current_screen('plugins');
                    set_site_transient('update_plugins', (object) [
                        'response' => [
                            'demo/demo.php' => (object) [
                                'slug' => 'demo',
                                'plugin' => 'demo/demo.php',
                                'new_version' => '2.5.0',
                                'package' => '',
                            ],
                        ],
                    ], 3600);
                    ob_start();
                    wp_plugin_update_row('demo/demo.php', ['Name' => 'Demo Plugin', 'PluginURI' => '']);
                    $pr_html = ob_get_clean();
                    $upd_prow_ok = str_contains($pr_html, 'id="demo-update"')
                        && str_contains($pr_html, 'View version 2.5.0 details')
                        && str_contains($pr_html, 'Automatic update is unavailable');

                    set_site_transient('update_themes', (object) [
                        'response' => [
                            'demo-theme' => [
                                'theme' => 'demo-theme',
                                'new_version' => '3.1.0',
                                'url' => 'http://example.test/demo-theme',
                                'package' => '',
                            ],
                        ],
                    ], 3600);
                    $fake_theme_arr = new class implements ArrayAccess {
                        public function is_allowed($check = 'both', $blog_id = null) { return false; }
                        public function get_stylesheet() { return 'demo-theme'; }
                        public function offsetExists($o): bool { return $o === 'Name'; }
                        #[\ReturnTypeWillChange]
                        public function offsetGet($o) { return $o === 'Name' ? 'Demo Theme' : ''; }
                        public function offsetSet($o, $v): void {}
                        public function offsetUnset($o): void {}
                    };
                    ob_start();
                    wp_theme_update_row('demo-theme', $fake_theme_arr);
                    $tr_html = ob_get_clean();
                    $upd_trow_ok = str_contains($tr_html, 'id="demo-theme-update"')
                        && str_contains($tr_html, 'View version 3.1.0 details')
                        && str_contains($tr_html, 'Automatic update is unavailable');

                    // 6. Privacy Requests Table (2) + 4 singletons
                    set_current_screen('export-personal-data');
                    $prtbl = new class(['screen' => get_current_screen()]) extends WP_Privacy_Requests_Table {
                        protected $request_type = 'remove_personal_data';
                        public function pub_admin_url() { return $this->get_admin_url(); }
                    };
                    $pr_url_end = str_ends_with($prtbl->pub_admin_url(), '/wp-admin/erase-personal-data.php');
                    $prtbl->column_default((object) ['ID' => 1], 'extra_col');

                    $sb_file = WP_PLUGIN_DIR . '/wprs-sb-probe.php';
                    file_put_contents($sb_file, "<?php\n// sandbox probe\n");
                    plugin_sandbox_scrape('wprs-sb-probe.php');
                    @unlink($sb_file);
                    $sb_ok = defined('WP_SANDBOX_SCRAPING') && WP_SANDBOX_SCRAPING === true;

                    do_action('wp_nav_menu_item_custom_fields', 1, (object) [], 0, null, 0);
                    $tal = apply_filters('theme_action_links', ['activate' => 'A'], null, 'all');
                    $tal_has_custom = isset($tal['custom']);
                    $ltc = apply_filters('wp_list_table_class_name', 'WP_Posts_List_Table', []);

                    $val = [
                        'aj_pw_ok' => $aj_pw_ok,
                        'aj_it_code' => $aj_it_empty['data']['errorCode'] ?? '',
                        'aj_ut_code' => $aj_ut_empty['data']['errorCode'] ?? '',
                        'aj_dt_code' => $aj_dt_empty['data']['errorCode'] ?? '',
                        'aj_ip_code' => $aj_ip_empty['data']['errorCode'] ?? '',
                        'aj_ap_code' => $aj_ap_empty['data']['errorCode'] ?? '',
                        'aj_up_code' => $aj_up_empty['data']['errorCode'] ?? '',
                        'aj_dp_code' => $aj_dp_empty['data']['errorCode'] ?? '',
                        'aj_dt_missing_msg' => $aj_dt_missing['data']['errorMessage'] ?? '',
                        'aj_sp_ok' => ($aj_sp['success'] ?? false) === true,
                        'aj_sip_ok' => ($aj_sip['success'] ?? false) === true,
                        'aj_edit_code' => $aj_edit_err['data']['code'] ?? '',
                        'hk_ac' => $hk_ac,
                        'hk_walker' => $hk_walker,
                        'hk_lock' => $hk_lock,
                        'pi_dpt_ok' => $pi_dpt_ok,
                        'pi_dash_ok' => $pi_dash_ok,
                        'pi_info_ok' => $pi_info_ok,
                        'uc_redir_empty' => $uc_redir_empty,
                        'uc_insane_code' => $uc_insane_code,
                        'upd_cs_val' => $upd_cs_val,
                        'upd_prow_ok' => $upd_prow_ok,
                        'upd_trow_ok' => $upd_trow_ok,
                        'pr_url_end' => $pr_url_end,
                        'sb_ok' => $sb_ok,
                        'tal_has_custom' => $tal_has_custom,
                        'ltc' => $ltc,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    $_REQUEST = $prev_req;
                    $_POST = $prev_post;
                    $_GET = $prev_get;
                    $GLOBALS['current_screen'] = $prev_scr;
                    $GLOBALS['wp_list_table'] = $prev_list_tbl;
                    $GLOBALS['tab'] = $prev_tab;
                    $GLOBALS['s'] = $prev_s;
                    if ($prev_req_uri === null) { unset($_SERVER['REQUEST_URI']); } else { $_SERVER['REQUEST_URI'] = $prev_req_uri; }
                    if ($prev_http_host === null) { unset($_SERVER['HTTP_HOST']); } else { $_SERVER['HTTP_HOST'] = $prev_http_host; }
                    if ($prev_upd_p === false) { delete_site_transient('update_plugins'); } else { set_site_transient('update_plugins', $prev_upd_p, 3600); }
                    if ($prev_upd_t === false) { delete_site_transient('update_themes'); } else { set_site_transient('update_themes', $prev_upd_t, 3600); }
                    remove_filter('wp_doing_ajax', '__return_true', 999);
                    remove_filter('wp_die_ajax_handler', $die_handler, 999);
                    remove_filter('wp_die_handler', $die_handler, 999);
                    remove_filter('pre_http_request', $cb_http, 10);
                    remove_filter('plugins_api', $cb_pi_api, 10);
                    remove_filter('all_plugins', $cb_all_plugins, 10);
                    remove_filter('heartbeat_nopriv_received', $cb_hb_npr, 10);
                    remove_filter('heartbeat_nopriv_send', $cb_hb_nps, 10);
                    remove_action('heartbeat_nopriv_tick', $cb_hb_npt, 10);
                    remove_filter('heartbeat_received', $cb_hb_r, 10);
                    remove_filter('heartbeat_send', $cb_hb_s, 10);
                    remove_action('heartbeat_tick', $cb_hb_t, 10);
                    remove_filter('wp_refresh_nonces', $cb_rn, 10);
                    remove_filter('autocomplete_users_for_site_admins', $cb_ac, 10);
                    remove_filter('wp_edit_nav_menu_walker', $cb_walk, 10);
                    remove_filter('nav_menu_meta_box_object', $cb_nmb, 10);
                    remove_action('load-widgets.php', $cb_lw, 10);
                    remove_action('widgets.php', $cb_wp, 10);
                    remove_action('sidebar_admin_setup', $cb_sas, 10);
                    remove_action('delete_widget', $cb_dw, 10);
                    remove_filter('wp_check_post_lock_window', $cb_plw, 10);
                    remove_action('manage_export-personal-data_custom_column', $cb_pr_col, 10);
                    remove_action('wp_nav_menu_item_custom_fields', $cb_nm_cf, 10);
                    remove_filter('theme_action_links', $cb_tal, 10);
                    remove_filter('wp_list_table_class_name', $cb_ltc, 10);
                }
                break;
            case 'upgrade_schema_extra_all':
                $abspath_arg = (string) ($cargs[0] ?? ABSPATH);
                $scratch = (string) ($cargs[1] ?? sys_get_temp_dir());
                require_once ABSPATH . 'wp-admin/includes/upgrade.php';
                require_once ABSPATH . 'wp-admin/includes/schema.php';
                require_once ABSPATH . 'wp-admin/includes/file.php';
                global $wp_current_db_version;

                $events = [];
                $cb_pop_opt = static function () use (&$events) { $events[] = 'populate_options'; };
                $cb_bpn = static function () use (&$events) { $events[] = 'before_populate_network'; };
                $cb_autm = static function () use (&$events) { $events[] = 'after_upgrade_to_multisite'; };
                $cb_apn = static function () use (&$events) { $events[] = 'after_populate_network'; };
                $cb_pnm = static function ($m) use (&$events) { $events[] = 'populate_network_meta'; $m['wprs_net_tag'] = 'ok'; return $m; };
                $cb_psm = static function ($m) use (&$events) { $events[] = 'populate_site_meta'; $m['wprs_site_tag'] = 'ok'; return $m; };
                $cb_no_global = static fn() => false;

                add_action('populate_options', $cb_pop_opt, 10);
                add_action('before_populate_network', $cb_bpn, 10);
                add_action('after_upgrade_to_multisite', $cb_autm, 10);
                add_action('after_populate_network', $cb_apn, 10);
                add_filter('populate_network_meta', $cb_pnm, 10);
                add_filter('populate_site_meta', $cb_psm, 10);
                add_filter('wp_should_upgrade_global_tables', $cb_no_global, 10);

                $prev_script_file = $_SERVER['SCRIPT_FILENAME'] ?? null;
                $prev_db_ver = $wp_current_db_version ?? null;
                $http_mode = 'pingback_ok';
                $cb_http = static function ($pre, $args, $url) use (&$http_mode) {
                    if ($http_mode === 'pingback_ok') {
                        return [
                            'headers' => ['X-Pingback' => get_bloginfo('pingback_url')],
                            'body' => '',
                            'response' => ['code' => 200, 'message' => 'OK'],
                        ];
                    }
                    if ($http_mode === 'dns_ok') {
                        return [
                            'headers' => [],
                            'body' => 'ok',
                            'response' => ['code' => 200, 'message' => 'OK'],
                        ];
                    }
                    return [
                        'headers' => [],
                        'body' => '',
                        'response' => ['code' => 404, 'message' => 'Not Found'],
                    ];
                };
                add_filter('pre_http_request', $cb_http, 10, 3);

                $rm_rf = static function ($dir) use (&$rm_rf) {
                    if (!is_dir($dir)) { return; }
                    foreach (scandir($dir) as $item) {
                        if ($item === '.' || $item === '..') { continue; }
                        $p = $dir . '/' . $item;
                        if (is_dir($p)) { $rm_rf($p); } else { @unlink($p); }
                    }
                    @rmdir($dir);
                };

                try {
                    // 1. wp_install_maybe_enable_pretty_permalinks
                    update_option('permalink_structure', '/%postname%/');
                    $pp_already = wp_install_maybe_enable_pretty_permalinks();

                    update_option('permalink_structure', '');
                    $http_mode = 'pingback_ok';
                    $pp_enabled = wp_install_maybe_enable_pretty_permalinks();
                    $pp_struct = (string) get_option('permalink_structure');

                    update_option('permalink_structure', '');
                    $http_mode = 'fail';
                    $pp_fail = wp_install_maybe_enable_pretty_permalinks();
                    $pp_fail_struct = (string) get_option('permalink_structure');

                    // 2. make_site_theme*
                    $empty_home = $scratch . '/empty_home_php';
                    @mkdir($empty_home, 0777, true);
                    $_SERVER['SCRIPT_FILENAME'] = $empty_home . '/wp-admin/upgrade.php';
                    $old_home_opt = get_option('home');
                    $old_site_opt = get_option('siteurl');
                    update_option('home', 'http://example.test');
                    update_option('siteurl', 'http://example.test');
                    $mst_old_false = @make_site_theme_from_oldschool('Old T', 'wprs-old-tmp');
                    update_option('home', $old_home_opt);
                    update_option('siteurl', $old_site_opt);

                    $dft_dir = WP_CONTENT_DIR . '/themes/wprs-tmp-dft-php';
                    $rm_rf($dft_dir);
                    mkdir($dft_dir, 0777, true);
                    make_site_theme_from_default('Wprs Demo Theme', 'wprs-tmp-dft-php');
                    $dft_css = @file_get_contents($dft_dir . '/style.css');
                    $mst_dft_ok = is_string($dft_css)
                        && str_contains($dft_css, 'Theme Name: Wprs Demo Theme')
                        && is_dir($dft_dir . '/images');
                    $rm_rf($dft_dir);

                    $auto_dir = WP_CONTENT_DIR . '/themes/wprs-auto-theme-php';
                    $rm_rf($auto_dir);
                    update_option('blogname', 'Wprs Auto Theme Php');
                    $mst_ret = make_site_theme();
                    $auto_css = @file_get_contents($auto_dir . '/style.css');
                    $mst_dir_ok = is_string($auto_css) && str_contains($auto_css, 'Theme Name: Wprs Auto Theme Php');
                    $rm_rf($auto_dir);

                    // 3. Historical upgrade_100 .. upgrade_230 on temporary tables
                    $wpdb->query("CREATE TEMPORARY TABLE {$prefix}categories (
                        cat_ID bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        cat_name varchar(55) NOT NULL DEFAULT '',
                        category_nicename varchar(200) NOT NULL DEFAULT '',
                        category_description longtext NOT NULL,
                        category_parent bigint(20) NOT NULL DEFAULT 0,
                        category_count bigint(20) NOT NULL DEFAULT 0,
                        link_count bigint(20) NOT NULL DEFAULT 0,
                        tag_count bigint(20) NOT NULL DEFAULT 0
                    )");
                    $wpdb->query("CREATE TEMPORARY TABLE {$prefix}post2cat (
                        rel_id bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        post_id bigint(20) NOT NULL DEFAULT 0,
                        category_id bigint(20) NOT NULL DEFAULT 0
                    )");
                    $wpdb->query("CREATE TEMPORARY TABLE {$prefix}link2cat (
                        rel_id bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        link_id bigint(20) NOT NULL DEFAULT 0,
                        category_id bigint(20) NOT NULL DEFAULT 0
                    )");
                    $wpdb->query("CREATE TEMPORARY TABLE {$prefix}linkcategories (
                        cat_id bigint(20) NOT NULL AUTO_INCREMENT PRIMARY KEY,
                        cat_name tinytext NOT NULL
                    )");
                    $wpdb->query("CREATE TEMPORARY TABLE {$prefix}optionvalues (id int)");

                    $wpdb->query("INSERT INTO {$prefix}categories (cat_ID, cat_name, category_nicename, category_description, category_parent, category_count)
                        VALUES (55, 'Old Cat', '', 'Old desc', 0, 1)");
                    $wpdb->query("INSERT INTO {$prefix}posts (ID, post_author, post_date, post_date_gmt, post_content, post_title, post_excerpt, post_status, comment_status, ping_status, post_password, post_name, to_ping, pinged, post_modified, post_modified_gmt, post_content_filtered, post_parent, guid, menu_order, post_type, post_mime_type, comment_count)
                        VALUES (90001, 1, '2020-01-01 10:00:00', '0000-00-00 00:00:00', 'Body', 'My Old Post', '', 'static', 'open', 'open', '', '', '', '', '2020-01-01 10:00:00', '0000-00-00 00:00:00', '', 0, 'http://example.test/?p=90001', 0, 'post', '', 0)");
                    $wpdb->query("ALTER TABLE {$prefix}posts ADD COLUMN post_category int(4) NOT NULL DEFAULT 0");
                    $wpdb->query("ALTER TABLE {$prefix}links ADD COLUMN link_category bigint(20) NOT NULL DEFAULT 0");
                    $wpdb->query("UPDATE {$prefix}posts SET post_category = 55 WHERE ID = 90001");
                    $wpdb->query("INSERT INTO {$prefix}options (option_name, option_value, autoload) VALUES ('links_rating_image0', 'wp-links/links-images/star.gif', 'no')");

                    upgrade_100();
                    $u100_pname = (string) $wpdb->get_var("SELECT post_name FROM {$prefix}posts WHERE ID = 90001");
                    $u100_cname = (string) $wpdb->get_var("SELECT category_nicename FROM {$prefix}categories WHERE cat_ID = 55");
                    $u100_limg = (string) $wpdb->get_var("SELECT option_value FROM {$prefix}options WHERE option_name = 'links_rating_image0'");
                    $u100_p2c = (int) $wpdb->get_var("SELECT COUNT(*) FROM {$prefix}post2cat WHERE post_id = 90001 AND category_id = 55");

                    $prev_sup = $wpdb->suppress_errors(true);
                    upgrade_101();
                    $wpdb->suppress_errors($prev_sup);
                    $u101_idx = (int) count($wpdb->get_results("SHOW INDEX FROM {$prefix}categories WHERE Key_name = 'category_nicename'"));

                    $wpdb->query("ALTER TABLE {$prefix}users ADD COLUMN user_nickname varchar(50) NOT NULL DEFAULT ''");
                    $wpdb->query("UPDATE {$prefix}users SET user_nickname = 'Admin Nick', user_nicename = '' WHERE ID = 1");
                    $wpdb->query("DELETE FROM {$prefix}options WHERE option_name = 'gmt_offset'");
                    $wpdb->query("INSERT INTO {$prefix}options (option_name, option_value, autoload) VALUES ('time_difference', '2', 'no')");
                    $wpdb->query("UPDATE {$prefix}posts SET post_date_gmt = '0000-00-00 00:00:00'");
                    wp_cache_flush();
                    upgrade_110();
                    $u110_unice = (string) $wpdb->get_var("SELECT user_nicename FROM {$prefix}users WHERE ID = 1");
                    $u110_gmt = (string) $wpdb->get_var("SELECT post_date_gmt FROM {$prefix}posts WHERE ID = 90001");

                    $wpdb->query("INSERT INTO {$prefix}comments (comment_ID, comment_post_ID, comment_author, comment_author_email, comment_author_url, comment_author_IP, comment_date, comment_date_gmt, comment_content, comment_karma, comment_approved, comment_agent, comment_type, comment_parent, user_id)
                        VALUES (90002, 90001, 'Bob', 'b@e.test', '', '', '2020-01-01 10:00:00', '2020-01-01 10:00:00', '<pingback />Hi there', 0, '1', '', 'comment', 0, 0)");
                    update_option('blogname', 'Wprs U130 Php');
                    $u130_dir = WP_CONTENT_DIR . '/themes/wprs-u130-php';
                    $rm_rf($u130_dir);
                    upgrade_130();
                    $rm_rf($u130_dir);
                    $u130_ctype = (string) $wpdb->get_var("SELECT comment_type FROM {$prefix}comments WHERE comment_ID = 90002");
                    $u130_ccont = (string) $wpdb->get_var("SELECT comment_content FROM {$prefix}comments WHERE comment_ID = 90002");

                    $wpdb->query("ALTER TABLE {$prefix}users
                        ADD COLUMN user_firstname varchar(50) NOT NULL DEFAULT '',
                        ADD COLUMN user_lastname varchar(50) NOT NULL DEFAULT '',
                        ADD COLUMN user_icq varchar(20) NOT NULL DEFAULT '',
                        ADD COLUMN user_aim varchar(50) NOT NULL DEFAULT '',
                        ADD COLUMN user_msn varchar(50) NOT NULL DEFAULT '',
                        ADD COLUMN user_yim varchar(50) NOT NULL DEFAULT '',
                        ADD COLUMN user_idmode varchar(20) NOT NULL DEFAULT '',
                        ADD COLUMN user_ip varchar(20) NOT NULL DEFAULT '',
                        ADD COLUMN user_domain varchar(50) NOT NULL DEFAULT '',
                        ADD COLUMN user_browser varchar(50) NOT NULL DEFAULT '',
                        ADD COLUMN user_description text,
                        ADD COLUMN user_level int(2) NOT NULL DEFAULT 0");
                    $wpdb->query("UPDATE {$prefix}users SET user_firstname = 'Ada', user_lastname = 'Lovelace', user_idmode = 'namefl', user_icq = '12345', user_yim = 'oldyim' WHERE ID = 1");
                    $wp_current_db_version = 2000;
                    upgrade_160();
                    $u160_disp = (string) $wpdb->get_var("SELECT display_name FROM {$prefix}users WHERE ID = 1");
                    $u160_yim = (string) $wpdb->get_var("SELECT meta_value FROM {$prefix}usermeta WHERE user_id = 1 AND meta_key = 'yim' LIMIT 1");
                    $u160_cc = (int) $wpdb->get_var("SELECT comment_count FROM {$prefix}posts WHERE ID = 90001");

                    $wp_current_db_version = 3500;
                    upgrade_210();
                    $u210_status = (string) $wpdb->get_var("SELECT post_status FROM {$prefix}posts WHERE ID = 90001");
                    $u210_type = (string) $wpdb->get_var("SELECT post_type FROM {$prefix}posts WHERE ID = 90001");

                    $wpdb->query("INSERT INTO {$prefix}linkcategories (cat_id, cat_name) VALUES (1, 'Blogroll')");
                    $wp_current_db_version = 3500;
                    upgrade_230();
                    $u230_tslug = (string) $wpdb->get_var("SELECT slug FROM {$prefix}terms WHERE term_id = 55");
                    $u230_rel = (int) $wpdb->get_var("SELECT COUNT(*) FROM {$prefix}term_relationships WHERE object_id = 90001");

                    // 4. schema.php + upgrade_network
                    foreach (['blogs', 'blogmeta', 'registration_log', 'site', 'sitemeta', 'signups'] as $mst) {
                        $wpdb->$mst = $prefix . $mst;
                    }
                    $prev_sup = $wpdb->suppress_errors(true);
                    populate_options();
                    $wpdb->suppress_errors($prev_sup);
                    install_network();
                    $net_tables_ok = (bool) $wpdb->get_var("SHOW TABLES LIKE '{$prefix}site'")
                        && (bool) $wpdb->get_var("SHOW TABLES LIKE '{$prefix}sitemeta'")
                        && (bool) $wpdb->get_var("SHOW TABLES LIKE '{$prefix}blogs'")
                        && (bool) $wpdb->get_var("SHOW TABLES LIKE '{$prefix}blogmeta'")
                        && (bool) $wpdb->get_var("SHOW TABLES LIKE '{$prefix}signups'");

                    $pn_err = populate_network(1, '', 'bad', '', '/', false);
                    $pn_err_codes = is_wp_error($pn_err) ? $pn_err->get_error_codes() : [];

                    $http_mode = 'dns_ok';
                    $pn_ok = populate_network(1, 'example.test', 'admin@example.test', 'Test Net', '/', true) === true;
                    $pn_tag = (string) $wpdb->get_var("SELECT meta_value FROM {$prefix}sitemeta WHERE site_id = 1 AND meta_key = 'wprs_net_tag' LIMIT 1");

                    delete_site_option('site_meta_supported');
                    populate_site_meta(1, ['custom_k' => 'custom_v']);
                    $psm_val = (string) $wpdb->get_var("SELECT meta_value FROM {$prefix}blogmeta WHERE blog_id = 1 AND meta_key = 'custom_k' LIMIT 1");
                    $psm_filt = apply_filters('populate_site_meta', ['custom_k' => 'custom_v'], 1);
                    $psm_tag = (string) ($psm_filt['wprs_site_tag'] ?? '');

                    update_site_option('illegal_names', ['foo bar']);
                    $wp_current_db_version = 20000;
                    $prev_sup = $wpdb->suppress_errors(true);
                    upgrade_network();
                    $wpdb->suppress_errors($prev_sup);
                    $un_ms_rw = (string) get_site_option('ms_files_rewriting');
                    $un_illegal = get_site_option('illegal_names');
                    $un_sms = (string) get_site_option('site_meta_supported');

                    $val = [
                        'pp_already' => $pp_already,
                        'pp_enabled' => $pp_enabled,
                        'pp_struct' => $pp_struct,
                        'pp_fail' => $pp_fail,
                        'pp_fail_struct' => $pp_fail_struct,
                        'mst_old_false' => $mst_old_false,
                        'mst_dft_ok' => $mst_dft_ok,
                        'mst_ret' => $mst_ret,
                        'mst_dir_ok' => $mst_dir_ok,
                        'u100_pname' => $u100_pname,
                        'u100_cname' => $u100_cname,
                        'u100_limg' => $u100_limg,
                        'u100_p2c' => $u100_p2c,
                        'u101_idx' => $u101_idx,
                        'u110_unice' => $u110_unice,
                        'u110_gmt' => $u110_gmt,
                        'u130_ctype' => $u130_ctype,
                        'u130_ccont' => $u130_ccont,
                        'u160_disp' => $u160_disp,
                        'u160_yim' => $u160_yim,
                        'u160_cc' => $u160_cc,
                        'u210_status' => $u210_status,
                        'u210_type' => $u210_type,
                        'u230_tslug' => $u230_tslug,
                        'u230_rel' => $u230_rel,
                        'net_tables_ok' => $net_tables_ok,
                        'pn_err_codes' => $pn_err_codes,
                        'pn_ok' => $pn_ok,
                        'pn_tag' => $pn_tag,
                        'psm_val' => $psm_val,
                        'psm_tag' => $psm_tag,
                        'un_ms_rw' => $un_ms_rw,
                        'un_illegal' => $un_illegal,
                        'un_sms' => $un_sms,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    if ($prev_script_file === null) { unset($_SERVER['SCRIPT_FILENAME']); } else { $_SERVER['SCRIPT_FILENAME'] = $prev_script_file; }
                    $wp_current_db_version = $prev_db_ver;
                    remove_filter('pre_http_request', $cb_http, 10);
                    remove_action('populate_options', $cb_pop_opt, 10);
                    remove_action('before_populate_network', $cb_bpn, 10);
                    remove_action('after_upgrade_to_multisite', $cb_autm, 10);
                    remove_action('after_populate_network', $cb_apn, 10);
                    remove_filter('populate_network_meta', $cb_pnm, 10);
                    remove_filter('populate_site_meta', $cb_psm, 10);
                    remove_filter('wp_should_upgrade_global_tables', $cb_no_global, 10);
                }
                break;
            case 'deprecated_admin_all':
                require_once ABSPATH . 'wp-admin/includes/admin.php';
                require_once ABSPATH . 'wp-admin/includes/deprecated.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-requests-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-data-export-requests-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-privacy-data-removal-requests-list-table.php';

                $events = [];
                $cb_gea = static function ($v) use (&$events) { $events[] = 'get_editable_authors'; return $v; };
                $cb_god = static function ($v) use (&$events) { $events[] = 'get_others_drafts'; return $v; };
                $cb_pus = static function () use (&$events) { $events[] = 'pre_user_search'; };
                $cb_wct = static function ($v) use (&$events) { $events[] = 'wp_create_thumbnail'; return $v; };

                add_filter('deprecated_function_trigger_error', '__return_false', 999);
                add_filter('deprecated_class_trigger_error', '__return_false', 999);
                add_filter('deprecated_constructor_trigger_error', '__return_false', 999);
                add_filter('get_editable_authors', $cb_gea, 10);
                add_filter('get_others_drafts', $cb_god, 10);
                add_action('pre_user_search', $cb_pus, 10);
                add_filter('wp_create_thumbnail', $cb_wct, 10);

                $prev_screen = $GLOBALS['current_screen'] ?? null;
                $prev_safari = $GLOBALS['is_safari'] ?? false;
                $prev_chrome = $GLOBALS['is_chrome'] ?? false;
                $prev_menu = $GLOBALS['menu'] ?? null;
                $prev_ap = $GLOBALS['admin_page_hooks'] ?? null;
                $prev_reg_pages = $GLOBALS['_registered_pages'] ?? null;
                $prev_obj_menu = $GLOBALS['_wp_last_object_menu'] ?? null;
                $prev_util_menu = $GLOBALS['_wp_last_utility_menu'] ?? null;

                try {
                    // 1. Simple stubs & geometry & paths
                    documentation_link();
                    codepress_get_lang('foo.php');
                    codepress_footer_js();
                    use_codepress();
                    wp_preload_dialogs();
                    wp_print_editor_js();
                    wp_quicktags();
                    favorite_actions();
                    _insert_into_post_button('image');
                    _media_button('T', 'i', 'image', '1');
                    wp_nav_menu_locations_meta_box();
                    the_attachment_links(false);
                    wp_dashboard_incoming_links_output();
                    wp_dashboard_secondary_output();
                    wp_dashboard_incoming_links();
                    wp_dashboard_incoming_links_control();
                    wp_dashboard_plugins();
                    wp_dashboard_primary_control();
                    wp_dashboard_recent_comments_control();
                    wp_dashboard_secondary();
                    wp_dashboard_secondary_control();
                    _relocate_children(1, 2);
                    _wp_privacy_requests_screen_options();
                    delete_users_add_js();

                    $shrink = wp_shrink_dimensions(800, 400, 128, 96);
                    $udims = get_udims(640, 480);
                    $real_file = str_ends_with(get_real_file_to_edit('/themes/x.css'), '/wp-content/themes/x.css');

                    ob_start();
                    wp_dropdown_cats(0, 1);
                    $dd_cats = ob_get_clean();
                    $dd_cats_ok = str_contains($dd_cats, "<option value='1' selected='selected'>");

                    add_option_update_handler('general', 'wprs_dep_opt');
                    remove_option_update_handler('general', 'wprs_dep_opt');

                    // 2. Author / user / post queries + WP_User_Search
                    $auth_ids = get_author_user_ids();
                    $edit_ids = get_editable_user_ids(1, true, 'post');
                    $edit_auth = get_editable_authors(1);
                    $edit_auth_cnt = is_array($edit_auth) ? count($edit_auth) : 0;
                    $nonauth_ids = get_nonauthor_user_ids();

                    $us = new WP_User_Search('admin', 1, '');
                    $us->prepare_vars_for_template_usage();
                    ob_start();
                    $us->page_links();
                    $us_pl = ob_get_clean();
                    $us_results = $us->get_results();
                    $us_paged = $us->results_are_paged();
                    $us_is_search = $us->is_search();

                    $us4 = new WP_User_Search('', 1, '');
                    $us4->WP_User_Search('', 1, '');
                    $us4_is_search = $us4->is_search();

                    $others_unpub = get_others_unpublished_posts(1, 'any');
                    $others_drafts = get_others_drafts(1);
                    $others_pending = get_others_pending(1);
                    $others_unpub_cnt = is_array($others_unpub) ? count($others_unpub) : 0;
                    $others_drafts_cnt = is_array($others_drafts) ? count($others_drafts) : 0;
                    $others_pending_cnt = is_array($others_pending) ? count($others_pending) : 0;

                    // 3. Screen / media / theme / post / menu / privacy / misc
                    set_current_screen('edit-post');
                    $sl_ok = is_string(screen_layout(get_current_screen()));
                    $so_ok = is_string(screen_options(get_current_screen()));
                    ob_start();
                    screen_meta(get_current_screen());
                    $sm_ok = is_string(ob_get_clean());
                    add_contextual_help('edit-post', 'Help text');

                    $url_forms_ok = str_contains(type_url_form_image(), '<table')
                        && str_contains(type_url_form_audio(), '<table')
                        && str_contains(type_url_form_video(), '<table')
                        && str_contains(type_url_form_file(), '<table');

                    $allowed_themes = get_allowed_themes();
                    $allowed_cnt = count($allowed_themes);
                    $broken_cnt = count(get_broken_themes());
                    $cur_theme = current_theme_info()->get_stylesheet();

                    $p_edit = get_post_to_edit(1);
                    $p_edit_id = is_object($p_edit) ? (int) $p_edit->ID : 0;
                    $dp_edit = get_default_page_to_edit();
                    $dp_type = is_object($dp_edit) ? (string) $dp_edit->post_type : '';

                    apply_filters('wp_create_thumbnail', 'thumb.jpg');

                    $s_icon = get_screen_icon();
                    ob_start();
                    screen_icon();
                    $s_icon_echo = ob_get_clean();

                    $obj_hook = add_object_page('Obj', 'Obj', 'manage_options', 'wprs-dep-obj');
                    $util_hook = add_utility_page('Util', 'Util', 'manage_options', 'wprs-dep-util');

                    $GLOBALS['is_safari'] = false;
                    $GLOBALS['is_chrome'] = true;
                    ob_start();
                    post_form_autocomplete_off();
                    $ac_off = ob_get_clean();

                    ob_start();
                    options_permalink_add_js();
                    $perm_js_ok = str_contains(ob_get_clean(), '#permalink_structure');

                    $exp_tbl = new WP_Privacy_Data_Export_Requests_Table(['screen' => 'export_personal_data']);
                    $rem_tbl = new WP_Privacy_Data_Removal_Requests_Table(['screen' => 'remove_personal_data']);
                    $priv_tbls_ok = ($exp_tbl instanceof WP_Privacy_Data_Export_Requests_List_Table)
                        && ($rem_tbl instanceof WP_Privacy_Data_Removal_Requests_List_Table);

                    $img_save = image_attachment_fields_to_save(['ID' => 7], []);
                    $img_save_id = (int) ($img_save['ID'] ?? 0);

                    $val = [
                        'shrink' => $shrink,
                        'udims' => $udims,
                        'real_file' => $real_file,
                        'dd_cats_ok' => $dd_cats_ok,
                        'auth_ids' => $auth_ids,
                        'edit_ids' => $edit_ids,
                        'edit_auth_cnt' => $edit_auth_cnt,
                        'nonauth_ids' => $nonauth_ids,
                        'us_results' => $us_results,
                        'us_paged' => $us_paged,
                        'us_is_search' => $us_is_search,
                        'us_pl' => $us_pl,
                        'us4_is_search' => $us4_is_search,
                        'others_unpub_cnt' => $others_unpub_cnt,
                        'others_drafts_cnt' => $others_drafts_cnt,
                        'others_pending_cnt' => $others_pending_cnt,
                        'sl_ok' => $sl_ok,
                        'so_ok' => $so_ok,
                        'sm_ok' => $sm_ok,
                        'url_forms_ok' => $url_forms_ok,
                        'allowed_cnt' => $allowed_cnt,
                        'broken_cnt' => $broken_cnt,
                        'cur_theme' => $cur_theme,
                        'p_edit_id' => $p_edit_id,
                        'dp_type' => $dp_type,
                        's_icon' => $s_icon,
                        's_icon_echo' => $s_icon_echo,
                        'obj_hook' => $obj_hook,
                        'util_hook' => $util_hook,
                        'ac_off' => $ac_off,
                        'perm_js_ok' => $perm_js_ok,
                        'priv_tbls_ok' => $priv_tbls_ok,
                        'img_save_id' => $img_save_id,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    $GLOBALS['current_screen'] = $prev_screen;
                    $GLOBALS['is_safari'] = $prev_safari;
                    $GLOBALS['is_chrome'] = $prev_chrome;
                    $GLOBALS['menu'] = $prev_menu;
                    $GLOBALS['admin_page_hooks'] = $prev_ap;
                    $GLOBALS['_registered_pages'] = $prev_reg_pages;
                    $GLOBALS['_wp_last_object_menu'] = $prev_obj_menu;
                    $GLOBALS['_wp_last_utility_menu'] = $prev_util_menu;
                    remove_filter('deprecated_function_trigger_error', '__return_false', 999);
                    remove_filter('deprecated_class_trigger_error', '__return_false', 999);
                    remove_filter('deprecated_constructor_trigger_error', '__return_false', 999);
                    remove_filter('get_editable_authors', $cb_gea, 10);
                    remove_filter('get_others_drafts', $cb_god, 10);
                    remove_action('pre_user_search', $cb_pus, 10);
                    remove_filter('wp_create_thumbnail', $cb_wct, 10);
                }
                break;
            case 'ms_admin_all':
                require_once ABSPATH . WPINC . '/ms-load.php';
                require_once ABSPATH . WPINC . '/ms-functions.php';
                require_once ABSPATH . 'wp-admin/includes/network.php';
                require_once ABSPATH . 'wp-admin/includes/ms-deprecated.php';
                require_once ABSPATH . 'wp-admin/includes/ms.php';
                $events = [];
                $prev_site = $wpdb->site ?? null;
                $prev_sitemeta = $wpdb->sitemeta ?? null;
                $prev_pagenow = $GLOBALS['pagenow'] ?? null;
                $prev_docroot = $_SERVER['DOCUMENT_ROOT'] ?? null;
                $prev_uid = get_current_user_id();
                $wpdb->site = $prefix . 'site';
                $wpdb->sitemeta = $prefix . 'sitemeta';
                if (empty($_SERVER['DOCUMENT_ROOT'])) {
                    $_SERVER['DOCUMENT_ROOT'] = rtrim(ABSPATH, '/');
                }
                add_filter('deprecated_function_trigger_error', '__return_false', 999);
                $cb_subdir = static function ($allow) use (&$events) {
                    $events[] = 'allow_subdirectory_install';
                    return true;
                };
                $cb_lang = static function ($codes, $code) use (&$events) {
                    $events[] = 'lang_codes:' . $code;
                    $codes['zz'] = 'Zedland';
                    return $codes;
                };
                $cb_mu_dd = static function ($out) use (&$events) {
                    $events[] = 'mu_dropdown_languages';
                    return $out;
                };
                $cb_can_edit = static function ($res, $nid) use (&$events) {
                    $events[] = 'can_edit_network:' . $nid;
                    return $res;
                };
                $cb_nav = static function ($links) use (&$events) {
                    $events[] = 'network_edit_site_nav_links';
                    return $links;
                };
                try {
                    // network.php
                    $ndc = network_domain_check();
                    $asub = allow_subdomain_install();
                    $adir_raw = allow_subdirectory_install();
                    add_filter('allow_subdirectory_install', $cb_subdir, 10, 1);
                    $adir_filt = allow_subdirectory_install();
                    remove_filter('allow_subdirectory_install', $cb_subdir, 10);
                    $basedom = get_clean_basedomain();

                    add_filter('pre_option_active_plugins', '__return_empty_array', 999);
                    ob_start();
                    network_step1();
                    $s1 = ob_get_clean();
                    remove_filter('pre_option_active_plugins', '__return_empty_array', 999);
                    $s1_ok = str_contains($s1, '<form method="post">')
                        && str_contains($s1, 'Welcome to the Network installation process!')
                        && str_contains($s1, "name='sitename'")
                        && str_contains($s1, "name='email'");

                    $GLOBALS['is_nginx'] = false;
                    $prev_post = $_POST;
                    $_POST = ['subdomain_install' => '0'];
                    ob_start();
                    network_step2();
                    $s2 = ob_get_clean();
                    $_POST = $prev_post;
                    $s2_ok = str_contains($s2, "define( 'MULTISITE', true );")
                        && str_contains($s2, "define( 'DOMAIN_CURRENT_SITE', '{$basedom}' );")
                        && str_contains($s2, 'RewriteEngine On');

                    // ms-deprecated.php
                    wpmu_menu();
                    $mu_opts = mu_options(['a' => 1]);
                    $act_sw = activate_sitewide_plugin();
                    deactivate_sitewide_plugin('foo.php');
                    $is_sw = @is_wpmu_sitewide_plugin('hello.php');
                    $site_themes = get_site_allowed_themes();
                    $blog_themes = wpmu_get_blog_allowedthemes(1);
                    ms_deprecated_blogs_file();
                    install_global_terms();
                    $sync_t = sync_category_tag_slugs(['slug' => 'alpha'], 'category');

                    // ms.php
                    $f_fr = format_code_lang('fr_FR');
                    $f_de = format_code_lang('de');
                    $f_xx = format_code_lang('xx');
                    add_filter('lang_codes', $cb_lang, 10, 2);
                    $f_zz = format_code_lang('zz_ZZ');
                    remove_filter('lang_codes', $cb_lang, 10);

                    add_filter('mu_dropdown_languages', $cb_mu_dd, 10, 3);
                    ob_start();
                    mu_dropdown_languages(['fr_FR.mo', 'en_US.mo', 'de_DE.mo'], 'fr_FR');
                    $mu_dd = ob_get_clean();
                    remove_filter('mu_dropdown_languages', $cb_mu_dd, 10);

                    add_filter('can_edit_network', $cb_can_edit, 10, 2);
                    $ce1 = can_edit_network(1);
                    $ce2 = can_edit_network(2);
                    remove_filter('can_edit_network', $cb_can_edit, 10);

                    $GLOBALS['pagenow'] = 'site-info.php';
                    add_filter('network_edit_site_nav_links', $cb_nav, 10, 1);
                    ob_start();
                    network_edit_site_nav(['blog_id' => 1, 'selected' => 'site-users']);
                    $nav_html = ob_get_clean();
                    remove_filter('network_edit_site_nav_links', $cb_nav, 10);
                    $nav_ok = str_contains($nav_html, 'class="nav-tab-wrapper wp-clearfix"')
                        && str_contains($nav_html, 'id="site-users" class="nav-tab nav-tab-active"');

                    $help_tab = get_site_screen_help_tab_args();
                    $help_tab_ok = ($help_tab['id'] ?? '') === 'overview'
                        && ($help_tab['title'] ?? '') === 'Overview'
                        && str_contains((string) ($help_tab['content'] ?? ''), '<strong>Themes</strong>');
                    $help_sidebar = get_site_screen_help_sidebar_content();

                    ob_start();
                    network_settings_add_js();
                    $ns_js = trim(ob_get_clean());

                    ob_start();
                    _thickbox_path_admin_subfolder();
                    $tb_js = trim(ob_get_clean());
                    $tb_ok = str_contains($tb_js, 'var tb_pathToImage =')
                        && str_contains($tb_js, 'loadingAnimation.gif');

                    $imp_admin = check_import_new_users('x');
                    $ref1 = refresh_user_details(1);
                    $ref_bad = refresh_user_details(999999);

                    $coll = avoid_blog_page_permalink_collision(
                        ['post_type' => 'post', 'post_name' => 'about', 'post_parent' => 0],
                        []
                    );
                    $coll_parent = avoid_blog_page_permalink_collision(
                        ['post_type' => 'page', 'post_name' => 'child', 'post_parent' => 5],
                        []
                    );

                    // Space quota functions with upload_space_check_disabled=1
                    $cb_dis = static fn() => 1;
                    add_filter('pre_site_option_upload_space_check_disabled', $cb_dis);
                    wpmu_checkAvailableSpace();
                    $over_q = upload_is_user_over_quota(false);
                    $chk_file = check_upload_size(['error' => 0, 'tmp_name' => __FILE__]);
                    remove_filter('pre_site_option_upload_space_check_disabled', $cb_dis);

                    wp_ensure_editable_role('editor');
                    $editable_ok = true;

                    $GLOBALS['pagenow'] = 'upgrade.php';
                    ob_start();
                    site_admin_notice();
                    $san_skip = ob_get_clean();

                    wp_set_current_user(0);
                    $imp_anon = check_import_new_users('x');
                    ob_start();
                    _access_denied_splash();
                    $splash_anon = ob_get_clean();
                    wp_set_current_user(1);

                    $cdu_empty = confirm_delete_users([]);
                    $del_bad_id = wpmu_delete_user('not-numeric');
                    $del_missing = wpmu_delete_user(999999);

                    $val = [
                        'ndc' => $ndc,
                        'asub' => $asub,
                        'adir_raw' => $adir_raw,
                        'adir_filt' => $adir_filt,
                        'basedom' => $basedom,
                        's1_ok' => $s1_ok,
                        's2_ok' => $s2_ok,
                        'mu_opts' => $mu_opts,
                        'act_sw' => $act_sw,
                        'is_sw' => $is_sw,
                        'site_themes' => $site_themes,
                        'blog_themes' => $blog_themes,
                        'sync_t' => $sync_t,
                        'f_fr' => $f_fr,
                        'f_de' => $f_de,
                        'f_xx' => $f_xx,
                        'f_zz' => $f_zz,
                        'mu_dd' => $mu_dd,
                        'ce1' => $ce1,
                        'ce2' => $ce2,
                        'nav_ok' => $nav_ok,
                        'help_tab_ok' => $help_tab_ok,
                        'help_sidebar' => $help_sidebar,
                        'ns_js' => $ns_js,
                        'tb_ok' => $tb_ok,
                        'imp_admin' => $imp_admin,
                        'imp_anon' => $imp_anon,
                        'ref1' => $ref1,
                        'ref_bad' => $ref_bad,
                        'coll' => $coll,
                        'coll_parent' => $coll_parent,
                        'over_q' => $over_q,
                        'chk_err' => $chk_file['error'] ?? null,
                        'editable_ok' => $editable_ok,
                        'san_skip' => $san_skip,
                        'splash_anon' => $splash_anon,
                        'cdu_empty' => $cdu_empty,
                        'del_bad_id' => $del_bad_id,
                        'del_missing' => $del_missing,
                        'events' => $events,
                    ];
                } finally {
                    $wpdb->site = $prev_site;
                    $wpdb->sitemeta = $prev_sitemeta;
                    $GLOBALS['pagenow'] = $prev_pagenow;
                    $_SERVER['DOCUMENT_ROOT'] = $prev_docroot;
                    wp_set_current_user($prev_uid);
                    remove_filter('deprecated_function_trigger_error', '__return_false', 999);
                }
                break;
            case 'ms_list_tables_all':
                require_once ABSPATH . WPINC . '/ms-load.php';
                require_once ABSPATH . WPINC . '/ms-functions.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-ms-sites-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-ms-themes-list-table.php';
                require_once ABSPATH . 'wp-admin/includes/class-wp-ms-users-list-table.php';
                $events = [];
                $prev_mode = $GLOBALS['mode'] ?? null;
                $prev_status = $GLOBALS['status'] ?? null;
                $prev_totals = $GLOBALS['totals'] ?? null;
                $prev_page = $GLOBALS['page'] ?? null;
                $prev_s = $GLOBALS['s'] ?? null;
                $prev_uri = $_SERVER['REQUEST_URI'] ?? null;
                $GLOBALS['mode'] = 'list';
                $_SERVER['REQUEST_URI'] = '/wp-admin/network/users.php';

                $cb_sc = static function ($cols) use (&$events) {
                    $events[] = 'wpmu_blogs_columns';
                    return $cols;
                };
                $cb_sba = static function ($bid) use (&$events) {
                    $events[] = 'wpmublogsaction:' . $bid;
                };
                $cb_scc = static function ($col, $bid) use (&$events) {
                    $events[] = 'manage_sites_custom_column:' . $col . ':' . $bid;
                };
                $cb_srm = static function ($w) use (&$events) {
                    $events[] = 'restrict_manage_sites:' . $w;
                };
                $cb_set = static function ($w) use (&$events) {
                    $events[] = 'manage_sites_extra_tablenav:' . $w;
                };
                $cb_tc = static function ($col, $slug) use (&$events) {
                    $events[] = 'manage_themes_custom_column:' . $col . ':' . $slug;
                };
                $cb_tmeta = static function ($meta, $slug) use (&$events) {
                    $events[] = 'theme_row_meta:' . $slug;
                    return $meta;
                };
                $cb_tact = static function ($acts) use (&$events) {
                    $events[] = 'theme_action_links';
                    return $acts;
                };
                $cb_tauto = static function ($html, $slug) use (&$events) {
                    $events[] = 'theme_auto_update_setting_html:' . $slug;
                    return $html;
                };
                $cb_tafter = static function ($slug) use (&$events) {
                    $events[] = 'after_theme_row:' . $slug;
                };
                $cb_uc = static function ($cols) use (&$events) {
                    $events[] = 'wpmu_users_columns';
                    return $cols;
                };
                $cb_ucc1 = static function ($out, $col, $uid) use (&$events) {
                    $events[] = 'manage_users_custom_column:' . $col . ':' . $uid;
                    return 'u:' . $col;
                };
                $cb_ucc2 = static function ($out, $col, $uid) use (&$events) {
                    $events[] = 'manage_users-network_custom_column:' . $col . ':' . $uid;
                    return $out . ':net';
                };
                $cb_ura = static function ($acts) use (&$events) {
                    $events[] = 'ms_user_row_actions';
                    return $acts;
                };

                add_filter('wpmu_blogs_columns', $cb_sc, 10, 1);
                add_action('wpmublogsaction', $cb_sba, 10, 1);
                add_action('manage_sites_custom_column', $cb_scc, 10, 2);
                add_action('restrict_manage_sites', $cb_srm, 10, 1);
                add_action('manage_sites_extra_tablenav', $cb_set, 10, 1);
                add_action('manage_themes_custom_column', $cb_tc, 10, 3);
                add_filter('theme_row_meta', $cb_tmeta, 10, 4);
                add_filter('theme_action_links', $cb_tact, 10, 3);
                add_filter('theme_auto_update_setting_html', $cb_tauto, 10, 3);
                add_action('after_theme_row', $cb_tafter, 10, 3);
                add_filter('wpmu_users_columns', $cb_uc, 10, 1);
                add_filter('manage_users_custom_column', $cb_ucc1, 10, 3);
                add_filter('manage_users-network_custom_column', $cb_ucc2, 10, 3);
                add_filter('ms_user_row_actions', $cb_ura, 10, 2);

                $call_prot = static function ($obj, $method, $margs = []) {
                    $rm = new ReflectionMethod($obj, $method);
                    $rm->setAccessible(true);
                    return $rm->invokeArgs($obj, $margs);
                };

                try {
                    // 1. WP_MS_Sites_List_Table
                    $sites_tbl = new WP_MS_Sites_List_Table(['screen' => WP_Screen::get('sites-network')]);
                    $s_ajax = $sites_tbl->ajax_user_can();
                    ob_start();
                    $sites_tbl->no_items();
                    $s_no = ob_get_clean();
                    $s_cols = $sites_tbl->get_columns();
                    $s_sort = $call_prot($sites_tbl, 'get_sortable_columns');
                    $s_bulk = $call_prot($sites_tbl, 'get_bulk_actions');
                    $s_prim = $call_prot($sites_tbl, 'get_default_primary_column_name');
                    ob_start();
                    $call_prot($sites_tbl, 'extra_tablenav', ['top']);
                    $s_nav = ob_get_clean();
                    $sample_blog = [
                        'blog_id' => 2,
                        'domain' => 'example.test',
                        'path' => '/sub/',
                        'last_updated' => '0000-00-00 00:00:00',
                        'registered' => '0000-00-00 00:00:00',
                        'archived' => '0',
                        'spam' => '0',
                        'deleted' => '0',
                        'mature' => '0',
                    ];
                    ob_start();
                    $sites_tbl->column_id($sample_blog);
                    $s_col_id = ob_get_clean();
                    ob_start();
                    $sites_tbl->column_lastupdated($sample_blog);
                    $s_col_lu = ob_get_clean();
                    ob_start();
                    $sites_tbl->column_registered($sample_blog);
                    $s_col_reg = ob_get_clean();
                    $sites_tbl->column_plugins($sample_blog);
                    $sites_tbl->column_default($sample_blog, 'custom_col');

                    // 2. WP_MS_Themes_List_Table
                    $themes_tbl = new WP_MS_Themes_List_Table(['screen' => WP_Screen::get('themes-network')]);
                    $t_ajax = $themes_tbl->ajax_user_can();
                    $t_cls = $call_prot($themes_tbl, 'get_table_classes');
                    $t_prim = $call_prot($themes_tbl, 'get_primary_column_name');
                    $t_cols = $themes_tbl->get_columns();
                    $t_sort = $call_prot($themes_tbl, 'get_sortable_columns');
                    $t_bulk = $call_prot($themes_tbl, 'get_bulk_actions');
                    ob_start();
                    $themes_tbl->no_items();
                    $t_no = ob_get_clean();
                    $tw = wp_get_theme('twentytwentyfive');
                    ob_start();
                    $themes_tbl->column_cb($tw);
                    $t_cb = trim(ob_get_clean());
                    $t_cb_ok = str_contains($t_cb, 'value="twentytwentyfive"')
                        && str_contains($t_cb, 'checkbox_' . md5($tw->get('Name')));
                    $themes_tbl->column_default($tw, 'custom_t');
                    ob_start();
                    $themes_tbl->column_name($tw);
                    $t_name_out = ob_get_clean();
                    $t_name_ok = str_contains($t_name_out, 'row-actions');
                    ob_start();
                    $themes_tbl->column_description($tw);
                    $t_desc_out = ob_get_clean();
                    $t_desc_ok = str_contains($t_desc_out, 'theme-description')
                        && str_contains($t_desc_out, 'Version ');
                    ob_start();
                    $themes_tbl->column_autoupdates($tw);
                    $t_auto_out = ob_get_clean();
                    $t_auto_ok = str_contains($t_auto_out, 'notice-error');
                    ob_start();
                    $themes_tbl->single_row($tw);
                    $t_row_out = ob_get_clean();
                    $t_row_ok = str_contains($t_row_out, 'data-slug="twentytwentyfive"');

                    // 3. WP_MS_Users_List_Table
                    $users_tbl = new WP_MS_Users_List_Table(['screen' => WP_Screen::get('users-network')]);
                    $u_ajax = $users_tbl->ajax_user_can();
                    ob_start();
                    $users_tbl->no_items();
                    $u_no = ob_get_clean();
                    $u_cols = $users_tbl->get_columns();
                    $u_sort = $call_prot($users_tbl, 'get_sortable_columns');
                    $u_bulk = $call_prot($users_tbl, 'get_bulk_actions');
                    $u_prim = $call_prot($users_tbl, 'get_default_primary_column_name');
                    $u1 = get_userdata(1);
                    ob_start();
                    $users_tbl->column_id($u1);
                    $u_col_id = ob_get_clean();
                    ob_start();
                    $users_tbl->column_email($u1);
                    $u_col_email = ob_get_clean();
                    ob_start();
                    $users_tbl->column_default($u1, 'role_col');
                    $u_col_def = ob_get_clean();
                    $u_aria = $call_prot($users_tbl, 'get_primary_column_aria_label', [$u1]);
                    $u_ra = $call_prot($users_tbl, 'handle_row_actions', [$u1, 'username', 'username']);
                    $u_ra_ok = str_contains($u_ra, 'row-actions');

                    $val = [
                        's_ajax' => $s_ajax,
                        's_no' => $s_no,
                        's_cols' => $s_cols,
                        's_sort' => $s_sort,
                        's_bulk' => $s_bulk,
                        's_prim' => $s_prim,
                        's_nav_ok' => str_contains($s_nav, 'alignleft actions'),
                        's_col_id' => $s_col_id,
                        's_col_lu' => $s_col_lu,
                        's_col_reg' => $s_col_reg,
                        't_ajax' => $t_ajax,
                        't_cls' => $t_cls,
                        't_prim' => $t_prim,
                        't_cols' => $t_cols,
                        't_sort' => $t_sort,
                        't_bulk' => $t_bulk,
                        't_no' => $t_no,
                        't_cb_ok' => $t_cb_ok,
                        't_name_ok' => $t_name_ok,
                        't_desc_ok' => $t_desc_ok,
                        't_auto_ok' => $t_auto_ok,
                        't_row_ok' => $t_row_ok,
                        'u_ajax' => $u_ajax,
                        'u_no' => $u_no,
                        'u_cols' => $u_cols,
                        'u_sort' => $u_sort,
                        'u_bulk' => $u_bulk,
                        'u_prim' => $u_prim,
                        'u_col_id' => $u_col_id,
                        'u_col_email' => $u_col_email,
                        'u_col_def' => $u_col_def,
                        'u_aria' => $u_aria,
                        'u_ra_ok' => $u_ra_ok,
                        'events' => array_values(array_unique($events)),
                    ];
                } finally {
                    $GLOBALS['mode'] = $prev_mode;
                    $GLOBALS['status'] = $prev_status;
                    $GLOBALS['totals'] = $prev_totals;
                    $GLOBALS['page'] = $prev_page;
                    $GLOBALS['s'] = $prev_s;
                    $_SERVER['REQUEST_URI'] = $prev_uri;
                    remove_filter('wpmu_blogs_columns', $cb_sc, 10);
                    remove_action('wpmublogsaction', $cb_sba, 10);
                    remove_action('manage_sites_custom_column', $cb_scc, 10);
                    remove_action('restrict_manage_sites', $cb_srm, 10);
                    remove_action('manage_sites_extra_tablenav', $cb_set, 10);
                    remove_action('manage_themes_custom_column', $cb_tc, 10);
                    remove_filter('theme_row_meta', $cb_tmeta, 10);
                    remove_filter('theme_action_links', $cb_tact, 10);
                    remove_filter('theme_auto_update_setting_html', $cb_tauto, 10);
                    remove_action('after_theme_row', $cb_tafter, 10);
                    remove_filter('wpmu_users_columns', $cb_uc, 10);
                    remove_filter('manage_users_custom_column', $cb_ucc1, 10);
                    remove_filter('manage_users-network_custom_column', $cb_ucc2, 10);
                    remove_filter('ms_user_row_actions', $cb_ura, 10);
                }
                break;
            case 'error_protection_all':
                $abspath_in = rtrim((string) ($cargs[0] ?? ABSPATH), '/');
                $hooks = [];
                $err_fatal = [
                    'type' => E_ERROR,
                    'message' => 'Call to undefined function boom()',
                    'file' => $abspath_in . '/wp-content/plugins/my-plugin/my-plugin.php',
                    'line' => 42,
                ];
                $err_parse = [
                    'type' => E_PARSE,
                    'message' => 'syntax error',
                    'file' => $abspath_in . '/wp-content/themes/twentytwentyfive/functions.php',
                    'line' => 17,
                ];
                $err_user = [
                    'type' => E_USER_ERROR,
                    'message' => 'bad call',
                    'file' => $abspath_in . '/wp-includes/functions.php',
                    'line' => 9,
                ];
                $err_unknown = [
                    'type' => 99999,
                    'message' => 'mystery',
                    'file' => '/tmp/x.php',
                    'line' => 1,
                ];
                $err_warn = [
                    'type' => E_WARNING,
                    'message' => 'minor warning',
                    'file' => '/tmp/x.php',
                    'line' => 2,
                ];

                $desc_error = wp_get_extension_error_description($err_fatal);
                $desc_parse = wp_get_extension_error_description($err_parse);
                $desc_user = wp_get_extension_error_description($err_user);
                $desc_unknown = wp_get_extension_error_description($err_unknown);

                $enabled_default = wp_is_fatal_error_handler_enabled();
                $cb_dis = static function ($en) use (&$hooks) {
                    $hooks['wp_fatal_error_handler_enabled'] = true;
                    return false;
                };
                add_filter('wp_fatal_error_handler_enabled', $cb_dis, 10, 1);
                $enabled_filtered = wp_is_fatal_error_handler_enabled();
                remove_filter('wp_fatal_error_handler_enabled', $cb_dis, 10);

                // Paused extensions storage
                $rm = wp_recovery_mode();
                $ref_active = new ReflectionProperty($rm, 'is_active');
                $ref_active->setAccessible(true);
                $ref_sid = new ReflectionProperty($rm, 'session_id');
                $ref_sid->setAccessible(true);
                $prev_active = $ref_active->getValue($rm);
                $prev_sid = $ref_sid->getValue($rm);

                $pp = wp_paused_plugins();
                $pt = wp_paused_themes();
                $ref_opt_name = new ReflectionMethod($pp, 'get_option_name');
                $ref_opt_name->setAccessible(true);
                $ref_loaded = new ReflectionMethod($pp, 'is_api_loaded');
                $ref_loaded->setAccessible(true);

                $ref_active->setValue($rm, true);
                $ref_sid->setValue($rm, 'test_sess');
                try {
                    $pp_loaded = $ref_loaded->invoke($pp);
                    $pp_opt = $ref_opt_name->invoke($pp);
                    $pp_set1 = $pp->set('my-plugin', $err_fatal);
                    $pp_get1 = $pp->get('my-plugin');
                    $pp_all1 = $pp->get_all();
                    $pp_del1 = $pp->delete('my-plugin');
                    $pp_get_after_del = $pp->get('my-plugin');
                    $pp->set('other-plug', $err_fatal);
                    $pp_del_all = $pp->delete_all();
                    $pp_all_after = $pp->get_all();
                    $pt_set1 = $pt->set('twentytwentyfive', $err_parse);
                    $pt_get1 = $pt->get('twentytwentyfive');
                    $pt_del_all = $pt->delete_all();
                } finally {
                    $ref_active->setValue($rm, $prev_active);
                    $ref_sid->setValue($rm, $prev_sid);
                }

                // Key service
                $ks = new WP_Recovery_Mode_Key_Service();
                $cb_gen_key = static function ($tok, $key) use (&$hooks) {
                    $hooks['generate_recovery_mode_key'] = strlen($tok) === 22 && strlen($key) === 22;
                };
                add_action('generate_recovery_mode_key', $cb_gen_key, 10, 2);
                $tok = $ks->generate_recovery_mode_token();
                $key = $ks->generate_and_store_recovery_mode_key($tok);
                remove_action('generate_recovery_mode_key', $cb_gen_key, 10);

                $val_ok = $ks->validate_recovery_mode_key($tok, $key, DAY_IN_SECONDS);
                $val_reused = $ks->validate_recovery_mode_key($tok, $key, DAY_IN_SECONDS);
                $tok_bad = $ks->generate_recovery_mode_token();
                $ks->generate_and_store_recovery_mode_key($tok_bad);
                $val_wrong = $ks->validate_recovery_mode_key($tok_bad, 'wrongkey', DAY_IN_SECONDS);
                $val_missing = $ks->validate_recovery_mode_key('missing_token', $key, DAY_IN_SECONDS);

                $tok_exp = $ks->generate_recovery_mode_token();
                $key_exp = $ks->generate_and_store_recovery_mode_key($tok_exp);
                $ref_get_keys = new ReflectionMethod($ks, 'get_keys');
                $ref_get_keys->setAccessible(true);
                $ref_upd_keys = new ReflectionMethod($ks, 'update_keys');
                $ref_upd_keys->setAccessible(true);
                $krec = $ref_get_keys->invoke($ks);
                $krec[$tok_exp]['created_at'] = time() - 90000;
                $ref_upd_keys->invoke($ks, $krec);
                $val_expired = $ks->validate_recovery_mode_key($tok_exp, $key_exp, DAY_IN_SECONDS);

                $tok_exp2 = $ks->generate_recovery_mode_token();
                $ks->generate_and_store_recovery_mode_key($tok_exp2);
                $krec2 = $ref_get_keys->invoke($ks);
                $krec2[$tok_exp2]['created_at'] = time() - 90000;
                $ref_upd_keys->invoke($ks, $krec2);
                $ks->clean_expired_keys(DAY_IN_SECONDS);
                $keys_after_clean = $ref_get_keys->invoke($ks);

                // Cookie service
                $cs = new WP_Recovery_Mode_Cookie_Service();
                $ref_parse = new ReflectionMethod($cs, 'parse_cookie');
                $ref_parse->setAccessible(true);
                $ref_gen_c = new ReflectionMethod($cs, 'generate_cookie');
                $ref_gen_c->setAccessible(true);
                $ref_hash = new ReflectionMethod($cs, 'recovery_mode_hash');
                $ref_hash->setAccessible(true);

                $c_is_set = $cs->is_cookie_set();
                $c_parse_bad = $ref_parse->invoke($cs, 'not-valid');
                $c_val_empty = $cs->validate_cookie('');
                $c_val_badfmt = $cs->validate_cookie(base64_encode('bad'));
                $c_val_badts = $cs->validate_cookie(base64_encode('recovery_mode|notint|rand|sig'));
                $c_val_exp = $cs->validate_cookie(base64_encode('recovery_mode|1000|rand|sig'));
                $c_val_badsig = $cs->validate_cookie(base64_encode('recovery_mode|' . time() . '|rand|badsig'));

                $cb_clen = static function ($len) use (&$hooks) {
                    $hooks['recovery_mode_cookie_length'] = $len;
                    return $len;
                };
                add_filter('recovery_mode_cookie_length', $cb_clen, 10, 1);
                $gen_cookie = $ref_gen_c->invoke($cs);
                $c_val_ok = $cs->validate_cookie($gen_cookie);
                remove_filter('recovery_mode_cookie_length', $cb_clen, 10);
                $parsed_gen = $ref_parse->invoke($cs, $gen_cookie);
                $sid_gen = $cs->get_session_id_from_cookie($gen_cookie);
                $sid_matches = is_array($parsed_gen) && ($sid_gen === sha1($parsed_gen[2]));
                $hash_sample = $ref_hash->invoke($cs, 'recovery_mode|1700000000|abcdef');

                // Link service
                $ls = new WP_Recovery_Mode_Link_Service($cs, $ks);
                $ref_begin = new ReflectionMethod($ls, 'get_recovery_mode_begin_url');
                $ref_begin->setAccessible(true);
                $cb_begin_url = static function ($u, $t, $k) use (&$hooks) {
                    $hooks['recovery_mode_begin_url'] = ($t === 'tok123' && $k === 'key456');
                    return $u;
                };
                add_filter('recovery_mode_begin_url', $cb_begin_url, 10, 3);
                $begin_url = $ref_begin->invoke($ls, 'tok123', 'key456');
                remove_filter('recovery_mode_begin_url', $cb_begin_url, 10);
                $gen_url = $ls->generate_url();
                $gen_url_ok = str_contains($gen_url, 'action=enter_recovery_mode')
                    && str_contains($gen_url, 'rm_token=')
                    && str_contains($gen_url, 'rm_key=');

                // Email service
                $es = new WP_Recovery_Mode_Email_Service($ls);
                $ref_email_addr = new ReflectionMethod($es, 'get_recovery_mode_email_address');
                $ref_email_addr->setAccessible(true);
                $ref_cause = new ReflectionMethod($es, 'get_cause');
                $ref_cause->setAccessible(true);
                $ref_debug = new ReflectionMethod($es, 'get_debug');
                $ref_debug->setAccessible(true);

                $email_addr = $ref_email_addr->invoke($es);
                $cause_plugin = $ref_cause->invoke($es, ['type' => 'plugin', 'slug' => 'my-plugin']);
                $cause_theme = $ref_cause->invoke($es, ['type' => 'theme', 'slug' => 'twentytwentyfive']);
                $debug_info = $ref_debug->invoke($es, ['type' => 'theme', 'slug' => 'twentytwentyfive']);

                // Test rate-limited path + email send hooks (short-circuit wp_mail!)
                $captured_mail = null;
                $cb_supp = static function ($s) use (&$hooks) {
                    $hooks['recovery_email_support_info'] = true;
                    return $s;
                };
                $cb_dbg = static function ($d) use (&$hooks) {
                    $hooks['recovery_email_debug_info'] = true;
                    return $d;
                };
                $cb_rme = static function ($email, $url) use (&$hooks, &$captured_mail) {
                    $hooks['recovery_mode_email'] = str_contains($url, 'enter_recovery_mode');
                    $captured_mail = [
                        'to' => $email['to'],
                        'subject' => $email['subject'],
                        'has_howdy' => str_starts_with($email['message'], 'Howdy!'),
                        'has_cause' => str_contains($email['message'], 'Twenty Twenty-Five'),
                        'has_details' => str_contains($email['message'], 'Error Details'),
                    ];
                    return $email;
                };
                $cb_pre_mail = static fn($n, $atts) => true;
                add_filter('recovery_email_support_info', $cb_supp, 10, 1);
                add_filter('recovery_email_debug_info', $cb_dbg, 10, 1);
                add_filter('recovery_mode_email', $cb_rme, 10, 2);
                add_filter('pre_wp_mail', $cb_pre_mail, 10, 2);
                $es->clear_rate_limit();
                $sent1 = $es->maybe_send_recovery_mode_email(DAY_IN_SECONDS, $err_parse, ['type' => 'theme', 'slug' => 'twentytwentyfive']);
                $sent2 = $es->maybe_send_recovery_mode_email(DAY_IN_SECONDS, $err_parse, ['type' => 'theme', 'slug' => 'twentytwentyfive']);
                $es->clear_rate_limit();
                remove_filter('recovery_email_support_info', $cb_supp, 10);
                remove_filter('recovery_email_debug_info', $cb_dbg, 10);
                remove_filter('recovery_mode_email', $cb_rme, 10);
                remove_filter('pre_wp_mail', $cb_pre_mail, 10);

                // WP_Recovery_Mode methods
                $rm2 = new WP_Recovery_Mode();
                $ref_rl = new ReflectionMethod($rm2, 'get_email_rate_limit');
                $ref_rl->setAccessible(true);
                $ref_ttl = new ReflectionMethod($rm2, 'get_link_ttl');
                $ref_ttl->setAccessible(true);
                $ref_ext = new ReflectionMethod($rm2, 'get_extension_for_error');
                $ref_ext->setAccessible(true);
                $ref_net = new ReflectionMethod($rm2, 'is_network_plugin');
                $ref_net->setAccessible(true);

                $cb_rl = static function ($v) use (&$hooks) {
                    $hooks['recovery_mode_email_rate_limit'] = $v;
                    return 3600;
                };
                $cb_ttl = static function ($v) use (&$hooks) {
                    $hooks['recovery_mode_email_link_ttl'] = $v;
                    return 1800; // smaller than rate_limit -> clamped to 3600
                };
                add_filter('recovery_mode_email_rate_limit', $cb_rl, 10, 1);
                add_filter('recovery_mode_email_link_ttl', $cb_ttl, 10, 1);
                $rm_rl = $ref_rl->invoke($rm2);
                $rm_ttl = $ref_ttl->invoke($rm2);
                remove_filter('recovery_mode_email_rate_limit', $cb_rl, 10);
                remove_filter('recovery_mode_email_link_ttl', $cb_ttl, 10);

                $ext_plugin = $ref_ext->invoke($rm2, $err_fatal);
                $ext_theme = $ref_ext->invoke($rm2, $err_parse);
                $ext_core = $ref_ext->invoke($rm2, $err_user);
                $is_net_p = $ref_net->invoke($rm2, ['type' => 'plugin', 'slug' => 'my-plugin']);
                $handle_core = $rm2->handle_error($err_user);
                $handle_nonprot = $rm2->handle_error($err_fatal);
                $exit_inactive = $rm2->exit_recovery_mode();

                // WP_Fatal_Error_Handler
                $feh = new WP_Fatal_Error_Handler();
                $ref_sh = new ReflectionMethod($feh, 'should_handle_error');
                $ref_sh->setAccessible(true);
                $ref_disp = new ReflectionMethod($feh, 'display_default_error_template');
                $ref_disp->setAccessible(true);

                $sh_fatal = $ref_sh->invoke($feh, $err_fatal);
                $cb_sh = static function ($sh, $e) use (&$hooks) {
                    $hooks['wp_should_handle_php_error'] = $e['type'];
                    return $sh;
                };
                add_filter('wp_should_handle_php_error', $cb_sh, 10, 2);
                $sh_warn = $ref_sh->invoke($feh, $err_warn);
                remove_filter('wp_should_handle_php_error', $cb_sh, 10);

                $die_captured = null;
                $cb_die_h = static function () use (&$die_captured) {
                    return static function ($msg, $title, $args) use (&$die_captured) {
                        $die_captured = [
                            'message' => is_wp_error($msg) ? $msg->get_error_message() : (string) $msg,
                            'response' => $args['response'] ?? null,
                            'exit' => $args['exit'] ?? null,
                        ];
                    };
                };
                $cb_pem = static function ($m, $e) use (&$hooks) {
                    $hooks['wp_php_error_message'] = true;
                    return $m;
                };
                $cb_pea = static function ($a, $e) use (&$hooks) {
                    $hooks['wp_php_error_args'] = true;
                    return $a;
                };
                add_filter('wp_die_handler', $cb_die_h, 10, 0);
                add_filter('wp_php_error_message', $cb_pem, 10, 2);
                add_filter('wp_php_error_args', $cb_pea, 10, 2);
                $ref_disp->invoke($feh, $err_fatal, new WP_Error('non_protected_endpoint', 'x'));
                remove_filter('wp_die_handler', $cb_die_h, 10);
                remove_filter('wp_php_error_message', $cb_pem, 10);
                remove_filter('wp_php_error_args', $cb_pea, 10);

                $val = [
                    'desc_error' => $desc_error,
                    'desc_parse' => $desc_parse,
                    'desc_user' => $desc_user,
                    'desc_unknown' => $desc_unknown,
                    'enabled_default' => $enabled_default,
                    'enabled_filtered' => $enabled_filtered,
                    'pp_loaded' => $pp_loaded,
                    'pp_opt' => $pp_opt,
                    'pp_set1' => $pp_set1,
                    'pp_get1' => $pp_get1,
                    'pp_all1' => $pp_all1,
                    'pp_del1' => $pp_del1,
                    'pp_get_after_del' => $pp_get_after_del,
                    'pp_del_all' => $pp_del_all,
                    'pp_all_after' => $pp_all_after,
                    'pt_set1' => $pt_set1,
                    'pt_get1' => $pt_get1,
                    'pt_del_all' => $pt_del_all,
                    'tok_len' => strlen($tok),
                    'key_len' => strlen($key),
                    'val_wrong' => is_wp_error($val_wrong) ? $val_wrong->get_error_code() : $val_wrong,
                    'val_missing' => is_wp_error($val_missing) ? $val_missing->get_error_code() : $val_missing,
                    'val_ok' => $val_ok,
                    'val_reused' => is_wp_error($val_reused) ? $val_reused->get_error_code() : $val_reused,
                    'val_expired' => is_wp_error($val_expired) ? $val_expired->get_error_code() : $val_expired,
                    'keys_after_clean' => $keys_after_clean,
                    'c_is_set' => $c_is_set,
                    'c_parse_bad' => is_wp_error($c_parse_bad) ? $c_parse_bad->get_error_code() : $c_parse_bad,
                    'c_val_empty' => is_wp_error($c_val_empty) ? $c_val_empty->get_error_code() : $c_val_empty,
                    'c_val_badfmt' => is_wp_error($c_val_badfmt) ? $c_val_badfmt->get_error_code() : $c_val_badfmt,
                    'c_val_badts' => is_wp_error($c_val_badts) ? $c_val_badts->get_error_code() : $c_val_badts,
                    'c_val_exp' => is_wp_error($c_val_exp) ? $c_val_exp->get_error_code() : $c_val_exp,
                    'c_val_badsig' => is_wp_error($c_val_badsig) ? $c_val_badsig->get_error_code() : $c_val_badsig,
                    'c_val_ok' => $c_val_ok,
                    'parsed_gen_prefix' => is_array($parsed_gen) ? $parsed_gen[0] : null,
                    'parsed_gen_count' => is_array($parsed_gen) ? count($parsed_gen) : null,
                    'sid_matches' => $sid_matches,
                    'hash_sample' => $hash_sample,
                    'begin_url' => $begin_url,
                    'gen_url_ok' => $gen_url_ok,
                    'email_addr' => $email_addr,
                    'cause_plugin' => $cause_plugin,
                    'cause_theme' => $cause_theme,
                    'debug_wp' => $debug_info['wp'] ?? null,
                    'debug_theme' => $debug_info['theme'] ?? null,
                    'debug_php_prefix' => str_starts_with((string) ($debug_info['php'] ?? ''), 'PHP version '),
                    'sent1' => $sent1,
                    'sent2_code' => is_wp_error($sent2) ? $sent2->get_error_code() : $sent2,
                    'captured_mail' => $captured_mail,
                    'rm_rl' => $rm_rl,
                    'rm_ttl' => $rm_ttl,
                    'ext_plugin' => $ext_plugin,
                    'ext_theme' => $ext_theme,
                    'ext_core' => $ext_core,
                    'is_net_p' => $is_net_p,
                    'handle_core' => is_wp_error($handle_core) ? $handle_core->get_error_code() : $handle_core,
                    'handle_nonprot' => is_wp_error($handle_nonprot) ? $handle_nonprot->get_error_code() : $handle_nonprot,
                    'exit_inactive' => $exit_inactive,
                    'sh_fatal' => $sh_fatal,
                    'sh_warn' => $sh_warn,
                    'die_captured' => $die_captured,
                    'hooks' => $hooks,
                ];
                break;
            case 'admin_bar_all':
                require_once ABSPATH . WPINC . '/class-wp-admin-bar.php';
                $hooks = [];
                $bar = new WP_Admin_Bar();
                $bar->add_node([
                    'id' => 'top-one',
                    'title' => 'Top One',
                    'href' => 'https://example.test/one',
                    'meta' => [
                        'class' => 'my-top',
                        'title' => 'Tip One',
                        'rel' => 'noopener',
                        'lang' => 'en',
                        'dir' => 'ltr',
                        'target' => '_blank',
                        'onclick' => 'return false;',
                        'tabindex' => 0,
                        'menu_title' => 'One Menu',
                    ],
                ]);
                // Merge into existing node
                $bar->add_node([
                    'id' => 'top-one',
                    'meta' => ['class' => 'my-top-v2'],
                ]);
                $bar->add_menu([
                    'id' => 'child-one',
                    'parent' => 'top-one',
                    'title' => 'Child One',
                    'href' => 'https://example.test/child',
                ]);
                $bar->add_node([
                    'id' => 'grandchild-one',
                    'parent' => 'child-one',
                    'title' => 'Grandchild',
                    'meta' => ['html' => '<span class="extra">ok</span>'],
                ]);
                $bar->add_group([
                    'id' => 'grp-a',
                    'parent' => 'top-one',
                    'meta' => ['class' => 'grp-cls'],
                ]);
                $bar->add_group([
                    'id' => 'grp-b',
                    'parent' => 'grp-a',
                ]);
                $bar->add_node([
                    'id' => 'in-grp-b',
                    'parent' => 'grp-b',
                    'title' => 'In Grp B',
                    'href' => 'https://example.test/b',
                ]);
                $bar->add_node([
                    'id' => 'temp-node',
                    'title' => 'Temp',
                ]);
                $bar->remove_menu('temp-node');

                $node_top = $bar->get_node('top-one');
                $node_missing = $bar->get_node('temp-node');
                $node_ids_before = array_keys($bar->get_nodes() ?: []);

                ob_start();
                $bar->render();
                $rendered_custom = trim(ob_get_clean());
                $after_bind_get = $bar->get_node('top-one');
                $after_bind_nodes = $bar->get_nodes();

                // Admin bar menus & hooks
                $cb_init = static function () use (&$hooks) {
                    $hooks['admin_bar_init'] = true;
                };
                $cb_addm = static function () use (&$hooks) {
                    $hooks['add_admin_bar_menus'] = true;
                };
                $cb_cls = static function ($c) use (&$hooks) {
                    $hooks['wp_admin_bar_class'] = $c;
                    return $c;
                };
                $cb_show = static function ($s) use (&$hooks) {
                    $hooks['show_admin_bar'] = true;
                    return $s;
                };
                $cb_icons = static function ($s) use (&$hooks) {
                    $hooks['wp_admin_bar_show_site_icons'] = $s;
                    return $s;
                };
                add_action('admin_bar_init', $cb_init, 10, 0);
                add_action('add_admin_bar_menus', $cb_addm, 10, 0);
                add_filter('wp_admin_bar_class', $cb_cls, 10, 1);
                add_filter('show_admin_bar', $cb_show, 10, 1);
                add_filter('wp_admin_bar_show_site_icons', $cb_icons, 10, 1);

                $pref_front = _get_admin_bar_pref('front', 1);
                show_admin_bar(false);
                $showing_false = is_admin_bar_showing();
                show_admin_bar(true);
                $showing_true = is_admin_bar_showing();

                $bar2 = new WP_Admin_Bar();
                $bar2->initialize();
                $bar2->add_menus();
                $init_domain = $bar2->user->domain ?? '';

                wp_admin_bar_add_secondary_groups($bar2);
                wp_admin_bar_wp_menu($bar2);
                wp_admin_bar_site_menu($bar2);
                wp_admin_bar_edit_site_menu($bar2);
                wp_admin_bar_new_content_menu($bar2);
                wp_admin_bar_comments_menu($bar2);
                wp_admin_bar_search_menu($bar2);
                wp_admin_bar_my_sites_menu($bar2);
                wp_admin_bar_sidebar_toggle($bar2);
                wp_admin_bar_recovery_mode_menu($bar2);
                wp_admin_bar_customize_menu($bar2);
                wp_admin_bar_edit_menu($bar2);
                wp_admin_bar_command_palette_menu($bar2);

                $cb_short = static fn() => 'https://example.test/?p=1';
                add_filter('pre_get_shortlink', $cb_short, 10, 0);
                wp_admin_bar_shortlink_menu($bar2);
                remove_filter('pre_get_shortlink', $cb_short, 10);

                $bar2_nodes = $bar2->get_nodes() ?: [];
                $bar2_ids = array_keys($bar2_nodes);
                $bar2_summary = [];
                foreach (['wp-logo', 'about', 'contribute', 'wporg', 'site-name', 'dashboard', 'themes', 'plugins', 'site-editor', 'new-content', 'new-post', 'new-media', 'new-page', 'new-user', 'comments', 'search', 'get-shortlink', 'top-secondary', 'wp-logo-external'] as $nid) {
                    $n = $bar2->get_node($nid);
                    $bar2_summary[$nid] = $n ? [
                        'parent' => $n->parent,
                        'title' => $n->title,
                        'href' => $n->href,
                        'group' => $n->group,
                        'meta' => $n->meta,
                    ] : null;
                }

                // Trigger _wp_admin_bar_init class filter check without clobbering global
                $prev_global_ab = $GLOBALS['wp_admin_bar'] ?? null;
                $init_ok = _wp_admin_bar_init();
                $GLOBALS['wp_admin_bar'] = $prev_global_ab;

                remove_action('admin_bar_init', $cb_init, 10);
                remove_action('add_admin_bar_menus', $cb_addm, 10);
                remove_filter('wp_admin_bar_class', $cb_cls, 10);
                remove_filter('show_admin_bar', $cb_show, 10);
                remove_filter('wp_admin_bar_show_site_icons', $cb_icons, 10);
                // Clean up actions registered by initialize()/add_menus()
                remove_all_actions('admin_bar_menu');

                $val = [
                    'node_top_class' => $node_top ? ($node_top->meta['class'] ?? null) : null,
                    'node_top_rel' => $node_top ? ($node_top->meta['rel'] ?? null) : null,
                    'node_missing' => $node_missing,
                    'node_ids_before' => $node_ids_before,
                    'rendered_custom' => $rendered_custom,
                    'after_bind_get' => $after_bind_get,
                    'after_bind_nodes' => $after_bind_nodes,
                    'pref_front' => $pref_front,
                    'showing_false' => $showing_false,
                    'showing_true' => $showing_true,
                    'init_ok' => $init_ok,
                    'init_domain' => $init_domain,
                    'bar2_ids' => $bar2_ids,
                    'bar2_summary' => $bar2_summary,
                    'hooks' => $hooks,
                ];
                break;
            case 'set_option':
                $oname = (string) ($cargs[0] ?? '');
                $oval = $cargs[1] ?? null;
                update_option($oname, $oval);
                $val = true;
                break;
            case 'set_site_transient':
                $tname = (string) ($cargs[0] ?? '');
                $tval = $cargs[1] ?? null;
                if ($tval === null) {
                    delete_site_transient($tname);
                } else {
                    if (is_array($tval) && isset($tval['updates']) && is_array($tval['updates'])) {
                        $tval['updates'] = array_map(static fn($u) => is_array($u) ? (object) $u : $u, $tval['updates']);
                    }
                    set_site_transient($tname, is_array($tval) ? (object) $tval : $tval, 3600);
                }
                $val = true;
                break;
            case 'sql':
                $sql = str_replace('{prefix}', $prefix, $cargs[0] ?? '');
                $wpdb->query($sql);
                wp_cache_flush();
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
