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
    $rows = $wpdb->get_results('SELECT option_name,option_value,autoload FROM wprs_live_transient_probe', ARRAY_A);
    $out['only_anchor_left'] = $rows === [['option_name' => 'anchor', 'option_value' => 'stable', 'autoload' => 'on']];
} finally {
    [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $installing, $external] = $saved;
    wp_installing($installing);
    wp_using_ext_object_cache($external);
    $wpdb->query('DROP TEMPORARY TABLE wprs_live_transient_probe');
}
echo wp_json_encode($out, JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
