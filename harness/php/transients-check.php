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
    add_filter('pre_kses', 'wp_pre_kses_less_than');
    add_filter('pre_kses', 'wp_pre_kses_block_attributes', 10, 3);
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
    $out['admin_email_added'] = add_option('admin_email', ' user +name@ -example-.com ', '', false);
    $out['admin_email_sanitized'] = get_option('admin_email');
    wp_cache_flush();
    $out['admin_email_fresh'] = get_option('admin_email');
    $out['admin_email_deleted'] = delete_option('admin_email');
    $out['utf8_charset_added'] = add_option('blog_charset', 'UTF-8', '', false);
    $out['utf8_invalid_empty'] = wp_check_invalid_utf8("a\xe2\x8cb", false);
    $out['utf8_repaired'] = wp_check_invalid_utf8("a\xe2\x8cb", true);
    $out['html_escaped'] = esc_html("<strong>O'Reilly &amp; &#x2E; &bogus;</strong>");
    $out['attribute_escaped'] = esc_attr("\"<& ' &apos; ");
    $text = "<p>Rust & café 😀</p>\n<script>hidden</script>\t%41 %4%31b";
    $out['text_field_sanitized'] = sanitize_text_field($text);
    $out['textarea_sanitized'] = sanitize_textarea_field($text);
    $out['all_tags_stripped'] = wp_strip_all_tags($text, true);
    $out['lone_less_than'] = wp_pre_kses_less_than('a < b & c <strong>d</strong> <');
    foreach (['blogname', 'blogdescription', 'date_format', 'time_format', 'mailserver_url', 'mailserver_login', 'mailserver_pass', 'upload_path'] as $setting) {
        $out[$setting . '_added'] = add_option($setting, '<b>Rust & café 😀</b> "quoted"', '', false);
        $out[$setting . '_cached'] = get_option($setting);
        wp_cache_flush();
        $out[$setting . '_fresh'] = get_option($setting);
        $out[$setting . '_updated'] = update_option($setting, in_array($setting, ['blogname', 'blogdescription'], true) ? true : 'updated <b>text</b> & raw <');
        wp_cache_flush();
        $out[$setting . '_updated_fresh'] = get_option($setting);
        $out[$setting . '_deleted'] = delete_option($setting);
    }
    foreach ([
        ['home', 'HTTPS://example.com/a b?x=1&y=2', 'https://[::1]/a[b]'],
        ['siteurl', 'https://example.com/wp/', 'http://example.com/updated'],
        ['permalink_structure', '/%year%/%postname%/', 'index.php/%post_id%'],
        ['category_base', 'topic name', 'https://example.com/categories/'],
        ['tag_base', 'http://example.com/tags', '/café/😀'],
        ['moderation_keys', " one \n0\none\n two\r", "updated\nupdated\n0\n00"],
        ['disallowed_keys', "Blocked\nblocked\nBlocked", " new \nnew\nother"],
        ['ping_sites', "0\n https://a.example \n javascript:bad\nhttp://b.example", "https://updated.example\n0"],
    ] as [$setting, $initial, $updated]) {
        $out[$setting . '_added'] = add_option($setting, $initial, '', false);
        $out[$setting . '_cached'] = get_option($setting);
        wp_cache_flush();
        $out[$setting . '_fresh'] = get_option($setting);
        $out[$setting . '_updated'] = update_option($setting, $updated);
        wp_cache_flush();
        $out[$setting . '_updated_fresh'] = get_option($setting);
        $out[$setting . '_deleted'] = delete_option($setting);
    }
    $out['utf8_charset_changed'] = update_option('blog_charset', 'latin1');
    $out['utf8_explicit_current_charset'] = is_utf8_charset();
    $out['utf8_cached_repair'] = wp_check_invalid_utf8("a\xe2\x8cb", true);
    $out['utf8_charset_deleted'] = delete_option('blog_charset');
    $rows = $wpdb->get_results('SELECT option_name,option_value,autoload FROM wprs_live_transient_probe', ARRAY_A);
    $out['only_anchor_left'] = $rows === [['option_name' => 'anchor', 'option_value' => 'stable', 'autoload' => 'on']];
} finally {
    [$wpdb->options, $GLOBALS['wp_object_cache'], $GLOBALS['wp_filter'], $installing, $external] = $saved;
    wp_installing($installing);
    wp_using_ext_object_cache($external);
    $wpdb->query('DROP TEMPORARY TABLE wprs_live_transient_probe');
}
$out['cleanup'] = wprs_cleanup_probe($wpdb);
echo wp_json_encode($out, JSON_PRESERVE_ZERO_FRACTION | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);

// A self-join cannot reopen a MySQL TEMPORARY table. Use a uniquely named,
// owned scratch table for this source SQL probe and always remove it.
function wprs_cleanup_probe($db): array {
    $id = $db->get_var("SELECT REPLACE(UUID(),'-','')");
    if (!preg_match('/^[a-f0-9]{32}$/D', $id)) { throw new RuntimeException('Invalid cleanup probe identifier'); }
    $table = '`wprs_cleanup_probe_' . $id . '`';
    $original = $db->options;
    $external = wp_using_ext_object_cache();
    if (false === $db->query("CREATE TABLE $table LIKE $original")) { throw new RuntimeException('Could not create cleanup probe'); }
    try {
        $db->options = $table;
        wp_using_ext_object_cache(false);
        for ($attempt = 0; $attempt < 3; ++$attempt) {
            if (false === $db->query("TRUNCATE TABLE $table")) { throw new RuntimeException('Could not reset owned cleanup probe'); }
            $now = time();
            $rows = [['anchor', 'stable', 'on']];
            foreach (['_transient_', '_site_transient_'] as $prefix) {
                foreach ([['expired', (string) ($now - 1000)], ['equal', (string) $now],
                    ['future', (string) ($now + 1000)], ['zero', '0'], ['junk', 'not-a-number'],
                    ['numeric_prefix', '10junk'], ['', (string) ($now - 1000)],
                    ["q'%_é", (string) ($now - 1000)], ['update_core', (string) ($now - 1000)]] as [$name, $timeout]) {
                    $rows[] = [$prefix . $name, 'value', 'on'];
                    $rows[] = [$prefix . 'timeout_' . $name, $timeout, 'off'];
                }
                $rows[] = [$prefix . 'orphan_value', 'keep', 'off'];
                $rows[] = [$prefix . 'timeout_orphan', '0', 'off'];
            }
            $rows[] = ['xtransient_decoy', 'keep', 'off'];
            $rows[] = ['_transient_timeout_decoy', '0', 'off'];
            foreach ($rows as [$name, $value, $autoload]) {
                if (false === $db->query($db->prepare("INSERT INTO $table (option_name,option_value,autoload) VALUES (%s,%s,%s)", $name, $value, $autoload))) {
                    throw new RuntimeException('Could not seed cleanup probe');
                }
            }
            delete_expired_transients(true);
            $actual = $db->get_results("SELECT option_name,option_value,autoload FROM $table ORDER BY BINARY option_name", ARRAY_N);
            if (time() === $now) { return ['now' => $now, 'rows' => $actual]; }
            // Same stable-clock observation rule as the transient golden suite.
            // Only a clock crossing permits replay; parity failures never do.
        }
        throw new RuntimeException('Could not observe cleanup within one clock tick');
    } finally {
        $db->options = $original;
        wp_using_ext_object_cache($external);
        if (false === $db->query("DROP TABLE $table")) { throw new RuntimeException('Could not remove owned cleanup probe'); }
    }
}
