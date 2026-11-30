<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/class-wp-view-config-data.php';
require_once ABSPATH . 'wp-includes/view-config.php';

$input_path = $args[0];
$output_path = $args[1];
$payload = json_decode(file_get_contents($input_path), true);
$function = $payload['function'];
$entries = $payload['cases'];

function wprs_run_dynamic_hooks_remaining(array $input): array {
    $domain = (string) $input['domain'];
    $hostname = (string) $input['hostname'];
    $stylesheet = (string) $input['stylesheet'];
    $action = (string) $input['action'];
    $kind = (string) $input['kind'];
    $name = (string) $input['name'];

    $events = [];

    // 1. wp-includes/l10n.php: gettext_{$domain}, gettext_with_context_{$domain},
    //    ngettext_{$domain}, ngettext_with_context_{$domain}
    $cb_gt = static function ($translation, $text, $dom) use (&$events) {
        $events[] = "gettext_{$dom}:{$text}";
        return "[$dom]$translation";
    };
    $cb_gtx = static function ($translation, $text, $ctx, $dom) use (&$events) {
        $events[] = "gettext_with_context_{$dom}:{$ctx}:{$text}";
        return "[$dom:$ctx]$translation";
    };
    $cb_ngt = static function ($translation, $single, $plural, $num, $dom) use (&$events) {
        $events[] = "ngettext_{$dom}:{$num}";
        return "[$dom:$num]$translation";
    };
    $cb_ngtx = static function ($translation, $single, $plural, $num, $ctx, $dom) use (&$events) {
        $events[] = "ngettext_with_context_{$dom}:{$ctx}:{$num}";
        return "[$dom:$ctx:$num]$translation";
    };
    add_filter("gettext_{$domain}", $cb_gt, 10, 3);
    add_filter("gettext_with_context_{$domain}", $cb_gtx, 10, 4);
    add_filter("ngettext_{$domain}", $cb_ngt, 10, 5);
    add_filter("ngettext_with_context_{$domain}", $cb_ngtx, 10, 6);
    $l10n_out = [
        'translate' => translate('Hello', $domain),
        'translate_ctx' => translate_with_gettext_context('Post', 'verb', $domain),
        'n_one' => _n('One item', 'Many items', 1, $domain),
        'n_many' => _n('One item', 'Many items', 3, $domain),
        'nx_one' => _nx('One post', 'Many posts', 1, 'noun', $domain),
        'nx_many' => _nx('One post', 'Many posts', 5, 'noun', $domain),
    ];
    remove_filter("gettext_{$domain}", $cb_gt, 10);
    remove_filter("gettext_with_context_{$domain}", $cb_gtx, 10);
    remove_filter("ngettext_{$domain}", $cb_ngt, 10);
    remove_filter("ngettext_with_context_{$domain}", $cb_ngtx, 10);

    // 2. wp-includes/ms-blogs.php: blog_option_{$option}
    $cb_blog_opt = static function ($value, $blog_id) use (&$events) {
        $events[] = "blog_option_wprs_probe:{$blog_id}";
        return $value . '-filtered';
    };
    add_filter('blog_option_wprs_probe', $cb_blog_opt, 10, 2);
    $blog_opt_val = apply_filters('blog_option_wprs_probe', 'initial', 1);
    remove_filter('blog_option_wprs_probe', $cb_blog_opt, 10);

    // 3. wp-includes/update.php: update_plugins_{$hostname}, update_themes_{$hostname}
    $cb_upd_plug = static function ($update, $plugin_data, $plugin_file, $locales) use (&$events, $hostname) {
        $events[] = "update_plugins_{$hostname}:{$plugin_file}";
        return [
            'slug' => 'demo-plugin',
            'version' => '2.5.0',
            'package' => 'https://updates.example.test/demo-plugin-2.5.0.zip',
        ];
    };
    $cb_upd_theme = static function ($update, $theme_data, $theme_stylesheet, $locales) use (&$events, $hostname) {
        $events[] = "update_themes_{$hostname}:{$theme_stylesheet}";
        return [
            'theme' => $theme_stylesheet,
            'version' => '3.1.0',
            'package' => 'https://updates.example.test/theme-3.1.0.zip',
        ];
    };
    add_filter("update_plugins_{$hostname}", $cb_upd_plug, 10, 4);
    add_filter("update_themes_{$hostname}", $cb_upd_theme, 10, 4);
    $p_data = ['Name' => 'Demo Plugin', 'UpdateURI' => "https://{$hostname}/demo-plugin"];
    $p_upd = apply_filters("update_plugins_{$hostname}", false, $p_data, 'demo/demo.php', ['en_US']);
    $p_upd['id'] = $p_data['UpdateURI'];
    $p_upd['plugin'] = 'demo/demo.php';
    if (!isset($p_upd['new_version'])) {
        $p_upd['new_version'] = $p_upd['version'];
    }
    $t_data = ['Name' => 'Demo Theme', 'UpdateURI' => "https://{$hostname}/demo-theme"];
    $t_upd = apply_filters("update_themes_{$hostname}", false, $t_data, $stylesheet, ['en_US']);
    $t_upd['id'] = $t_data['UpdateURI'];
    if (!isset($t_upd['new_version'])) {
        $t_upd['new_version'] = $t_upd['version'];
    }
    remove_filter("update_plugins_{$hostname}", $cb_upd_plug, 10);
    remove_filter("update_themes_{$hostname}", $cb_upd_theme, 10);

    // 4. wp-includes/deprecated.php: {$boundary}_post_rel_link
    $cb_start = static function ($link) use (&$events) {
        $events[] = 'start_post_rel_link';
        return str_replace("rel='start'", "rel='start' data-filtered='1'", $link);
    };
    $cb_end = static function ($link) use (&$events) {
        $events[] = 'end_post_rel_link';
        return str_replace("rel='end'", "rel='end' data-filtered='1'", $link);
    };
    add_filter('start_post_rel_link', $cb_start);
    add_filter('end_post_rel_link', $cb_end);
    $start_link = apply_filters('start_post_rel_link', "<link rel='start' title='First Title' href='http://example.test/first/' />\n");
    $end_link = apply_filters('end_post_rel_link', "<link rel='end' title='Last Title' href='http://example.test/last/' />\n");
    remove_filter('start_post_rel_link', $cb_start);
    remove_filter('end_post_rel_link', $cb_end);

    // 5. wp-includes/view-config.php & class-wp-view-config-data.php
    $vc_hook = wp_get_entity_view_config_hook_name($kind, $name);
    $vc_fired = false;
    $cb_vc = static function ($data) use (&$vc_fired, &$events, $vc_hook) {
        $vc_fired = true;
        $events[] = $vc_hook;
        return $data;
    };
    add_filter($vc_hook, $cb_vc);
    $vc_data = new WP_View_Config_Data([]);
    $vc_data->apply_filters($kind, $name);
    remove_filter($vc_hook, $cb_vc);

    // 6. wp-admin/includes/class-wp-ms-themes-list-table.php:
    //    theme_action_links_{$stylesheet} & after_theme_row_{$stylesheet}
    $cb_tal = static function ($actions, $theme, $context) use (&$events, $stylesheet) {
        $events[] = "theme_action_links_{$stylesheet}";
        $actions['custom'] = '<a href="#">Custom</a>';
        return $actions;
    };
    $cb_atr = static function ($ss, $theme, $status) use (&$events, $stylesheet) {
        $events[] = "after_theme_row_{$stylesheet}:{$status}";
    };
    add_filter("theme_action_links_{$stylesheet}", $cb_tal, 10, 3);
    add_action("after_theme_row_{$stylesheet}", $cb_atr, 10, 3);
    $filtered_links = apply_filters("theme_action_links_{$stylesheet}", ['enable' => '<a href="#">Enable</a>'], $stylesheet, 'all');
    do_action("after_theme_row_{$stylesheet}", $stylesheet, 'Twenty Twenty-Five', 'all');
    remove_filter("theme_action_links_{$stylesheet}", $cb_tal, 10);
    remove_action("after_theme_row_{$stylesheet}", $cb_atr, 10);

    // 7. wp-admin/update.php: update-custom_{$action}
    $cb_upd_custom = static function () use (&$events, $action) {
        $events[] = "update-custom_{$action}";
    };
    add_action("update-custom_{$action}", $cb_upd_custom);
    do_action("update-custom_{$action}");
    remove_action("update-custom_{$action}", $cb_upd_custom);

    // 8. wp-includes/plugin.php & class-wp-hook.php:
    //    apply_filters, apply_filters_ref_array, do_action, do_action_ref_array, all hook
    $hook_log = [];
    $cb_all = static function ($tag) use (&$hook_log) {
        if (str_starts_with((string) $tag, 'wprs_core_hook_')) {
            $hook_log[] = "all:{$tag}";
        }
    };
    $cb_af = static function ($val, $suffix) {
        return $val . ':' . $suffix;
    };
    $cb_da = static function ($a, $b) use (&$hook_log) {
        $hook_log[] = "action:{$a}:{$b}";
    };
    add_action('all', $cb_all);
    add_filter('wprs_core_hook_filter', $cb_af, 10, 2);
    add_action('wprs_core_hook_action', $cb_da, 10, 2);
    $af_res = apply_filters('wprs_core_hook_filter', 'base', 'one');
    $afr_res = apply_filters_ref_array('wprs_core_hook_filter', ['refbase', 'two']);
    do_action('wprs_core_hook_action', 'x', 'y');
    do_action_ref_array('wprs_core_hook_action', ['p', 'q']);
    remove_action('all', $cb_all);
    remove_filter('wprs_core_hook_filter', $cb_af, 10);
    remove_action('wprs_core_hook_action', $cb_da, 10);

    // 9. wp-admin/includes/noop.php stub parity (apply_filters/do_action_ref_array return null)
    $noop_src = file_get_contents(ABSPATH . 'wp-admin/includes/noop.php');
    $noop_has_stubs = str_contains($noop_src, 'function apply_filters()')
        && str_contains($noop_src, 'function do_action_ref_array()');

    return [
        'l10n' => $l10n_out,
        'blog_option' => $blog_opt_val,
        'plugin_update' => $p_upd,
        'theme_update' => $t_upd,
        'start_link' => $start_link,
        'end_link' => $end_link,
        'view_config_hook' => $vc_hook,
        'view_config_fired' => $vc_fired,
        'theme_links_has_custom' => isset($filtered_links['custom']),
        'hook_apply_filters' => $af_res,
        'hook_apply_filters_ref' => $afr_res,
        'hook_log' => $hook_log,
        'noop_has_stubs' => $noop_has_stubs,
        'events' => $events,
    ];
}

function wprs_run_network_dynamic_hooks(array $input): array {
    $events = [];
    $edit_action = (string) $input['edit_action'];
    $sites_msg_action = (string) $input['sites_msg_action'];

    // wp-admin/network/edit.php: network_admin_edit_{$action}
    $cb_edit = static function () use (&$events, $edit_action) {
        $events[] = "network_admin_edit_{$edit_action}";
    };
    add_action("network_admin_edit_{$edit_action}", $cb_edit);
    do_action("network_admin_edit_{$edit_action}");
    remove_action("network_admin_edit_{$edit_action}", $cb_edit);

    // wp-admin/network/sites.php: network_sites_updated_message_{$action}
    $cb_msg = static function ($msg) use (&$events, $sites_msg_action) {
        $events[] = "network_sites_updated_message_{$sites_msg_action}";
        return $msg . ' (network)';
    };
    add_filter("network_sites_updated_message_{$sites_msg_action}", $cb_msg);
    $updated_msg = apply_filters("network_sites_updated_message_{$sites_msg_action}", __('Settings saved.'));
    remove_filter("network_sites_updated_message_{$sites_msg_action}", $cb_msg);

    // wp-admin/network/{site-themes,site-users,sites,themes,users}.php:
    // handle_network_bulk_actions-{$screen}
    $redirects = [];
    foreach ($input['screens'] as $row) {
        $screen = (string) $row['screen'];
        $act = (string) $row['action'];
        $items = $row['items'];
        $site_id = (int) $row['site_id'];
        $hook = "handle_network_bulk_actions-{$screen}";
        $cb = static function ($redirect_to, $doaction, $ids, $id) use (&$events, $hook) {
            $events[] = "{$hook}:{$doaction}:" . count($ids) . ":{$id}";
            return $redirect_to . '&handled=' . $doaction;
        };
        add_filter($hook, $cb, 10, 4);
        $redirects[$screen] = apply_filters($hook, "network/{$screen}.php?ok=1", $act, $items, $site_id);
        remove_filter($hook, $cb, 10);
    }

    return [
        'updated_msg' => $updated_msg,
        'redirects' => $redirects,
        'events' => $events,
    ];
}

$runners = [
    'translate_with_gettext_context' => ['wp-includes/l10n.php', 'wprs_run_dynamic_hooks_remaining'],
    'get_blog_option' => ['wp-includes/ms-blogs.php', 'wprs_run_network_dynamic_hooks'],
];
[$source, $runner] = $runners[$function];

$cases = [];
foreach ($entries as $entry) {
    $cases[] = [
        'id' => $entry['id'],
        'input' => $entry['input'],
        'expected' => $runner($entry['input']),
    ];
}

wprs_write_golden($output_path, [
    'reference_version' => get_bloginfo('version'),
    'reference' => $source . '::' . $function,
    'function' => $function,
    'cases' => $cases,
]);
echo 'wrote ' . count($cases) . " cases for $function\n";
