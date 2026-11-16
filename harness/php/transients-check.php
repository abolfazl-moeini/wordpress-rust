<?php
global $wpdb;
$saved = [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], wp_installing(), wp_using_ext_object_cache()];
if (false === $wpdb->query('CREATE TEMPORARY TABLE wprs_live_transient_probe LIKE ' . $wpdb->options)) {
    throw new RuntimeException('Could not create live transient probe');
}
try {
    $wpdb->options = 'wprs_live_transient_probe';
    $GLOBALS['wp_object_cache'] = new WP_Object_Cache();
    $GLOBALS['wp_filter'] = [];
    add_filter('wp_default_autoload_value', 'wp_filter_default_autoload_value_via_option_size', 5, 4);
    wp_installing(false);
    wp_using_ext_object_cache(false);
    $out = [];
    $name = 'subject';
    $data = ['nested' => [1, 'x']];
    $out['anchor_added'] = add_option('anchor', 'stable', '', true);
    $out['missing'] = get_transient($name);
    $out['negative_set'] = set_transient($name, 'expired', -1);
    $out['expired'] = get_transient($name);
    $out['persistent_set'] = set_transient($name, $data, 0);
    $out['persistent'] = get_transient($name);
    wp_cache_flush();
    $out['after_flush'] = get_transient($name);
    $before = time();
    $out['expiring_set'] = set_transient($name, $data, 3600);
    $after = time();
    $timeout = $wpdb->get_row("SELECT option_value FROM wprs_live_transient_probe WHERE option_name='_transient_timeout_subject'")->option_value;
    $out['ttl_in_range'] = (int) $timeout >= $before + 3600 && (int) $timeout <= $after + 3600;
    $out['update_no_expiry'] = set_transient($name, 'changed', 0);
    $preserved = $wpdb->get_row("SELECT option_value FROM wprs_live_transient_probe WHERE option_name='_transient_timeout_subject'")->option_value;
    $out['timeout_preserved'] = $preserved === $timeout;
    $out['changed'] = get_transient($name);
    wp_cache_flush();
    $out['fresh_changed'] = get_transient($name);
    $out['delete'] = delete_transient($name);
    $out['after_delete'] = get_transient($name);
    $site_name = "site_subject'\\é";
    $out['site_missing'] = get_site_option($site_name);
    $out['site_added'] = add_site_option($site_name, ['nested' => [1, false]]);
    $out['site_duplicate'] = add_site_option($site_name, 2);
    wp_cache_flush();
    $out['site_fresh'] = get_site_option($site_name);
    $out['site_updated'] = update_site_option($site_name, 'changed');
    $out['site_not_autoloaded'] = $wpdb->get_var($wpdb->prepare("SELECT autoload FROM wprs_live_transient_probe WHERE option_name=%s", $site_name)) === 'off';
    $out['site_shared_option'] = get_option($site_name);
    $out['site_deleted'] = delete_site_option($site_name);
    $out['site_after_delete'] = get_site_option($site_name);
    $out['site_transient_set_expired'] = set_site_transient('site_subject', 1, -1);
    $out['site_transient_expired'] = get_site_transient('site_subject');
    $out['site_transient_set'] = set_site_transient('site_subject', ['nested' => [1, false]], 3600);
    wp_cache_flush();
    $out['site_transient_fresh'] = get_site_transient('site_subject');
    $site_timeout = $wpdb->get_var("SELECT option_value FROM wprs_live_transient_probe WHERE option_name='_site_transient_timeout_site_subject'");
    $out['site_transient_update'] = set_site_transient('site_subject', 'changed', 0);
    $out['site_transient_timeout_preserved'] = $site_timeout === $wpdb->get_var("SELECT option_value FROM wprs_live_transient_probe WHERE option_name='_site_transient_timeout_site_subject'");
    $out['site_transient_deleted'] = delete_site_transient('site_subject');
    $rows = $wpdb->get_results('SELECT option_name,option_value,autoload FROM wprs_live_transient_probe', ARRAY_A);
    $out['only_anchor_left'] = $rows === [['option_name' => 'anchor', 'option_value' => 'stable', 'autoload' => 'on']];
} finally {
    [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $installing, $external] = $saved;
    wp_installing($installing);
    wp_using_ext_object_cache($external);
    $wpdb->query('DROP TEMPORARY TABLE wprs_live_transient_probe');
}
echo wp_json_encode($out, JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
