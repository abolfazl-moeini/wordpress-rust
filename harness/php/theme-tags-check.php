<?php
// Template-tag oracle: sets up the main query for each anonymous GET request
// (as theme-blocks-check.php does), then calls each general-template.php
// function with the given arguments. Output echoed by the function is captured
// next to its return value. Compared with `wprs query-check --tags`.
$items = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
/** A value with every array as ['__pairs' => [[key, value], ...]] (keeps key order and types). */
function wprs_pairs($v) {
    if (!is_array($v)) { return $v; }
    $out = [];
    foreach ($v as $k => $x) { $out[] = [$k, wprs_pairs($x)]; }
    return ['__pairs' => $out];
}
/** the_widget( $class, $instance ) output. */
function wprs_the_widget($class, $instance) {
    ob_start();
    the_widget($class, $instance);
    return ob_get_clean();
}
/** The registered widget object's form( $instance ) output and return value for number $number. */
function wprs_widget_form($id_base, $number, $instance) {
    $w = $GLOBALS['wp_widget_factory']->get_widget_object($id_base);
    $w->_set($number);
    ob_start();
    $r = $w->form($instance);
    return [ob_get_clean(), $r];
}
/** The registered widget object's update( $new, $old ). */
function wprs_widget_update($id_base, $new, $old) {
    return wprs_pairs($GLOBALS['wp_widget_factory']->get_widget_object($id_base)->update($new, $old));
}
/** Seeded post's to_ping / pinged columns put where a ping scenario wants them. */
function wprs_ping_reset($sc) {
    global $wpdb;
    $wpdb->update($wpdb->posts, ['to_ping' => $sc['to_ping'] ?? '', 'pinged' => $sc['pinged'] ?? ''], ['ID' => $sc['post']]);
    clean_post_cache($sc['post']);
}
function wprs_ping_state($id) {
    global $wpdb;
    return $wpdb->get_row($wpdb->prepare("SELECT to_ping, pinged FROM {$wpdb->posts} WHERE ID = %d", $id), ARRAY_A);
}
function wprs_ping_setup($port) {
    add_filter('http_request_host_is_external', '__return_true');
    add_filter('http_allowed_safe_ports', static fn($ports) => array_merge($ports, [$port]));
    return null;
}
function wprs_discover_pingback($url) { return discover_pingback_server_uri($url); }
function wprs_trackback($sc) {
    wprs_ping_reset($sc);
    return ['ret' => trackback($sc['url'], $sc['title'], $sc['excerpt'], $sc['post']), 'state' => wprs_ping_state($sc['post'])];
}
/** One weblog_ping() / generic_ping() scenario (see comment_pings.rs). */
function wprs_weblog_ping($sc) {
    // The scenario's blogname and ping_sites are restored afterwards: the reference database keeps
    // them otherwise and every later case on the instance (the Customizer templates print the
    // blog name) then differs from the wprs binary.
    $saved = [];
    foreach (['blogname' => 'blogname', 'ping_sites' => 'sites'] as $option => $key) {
        if (isset($sc[$key])) { $saved[$option] = get_option($option); update_option($option, $sc[$key]); }
    }
    try {
        if (!empty($sc['generic'])) { return ['ret' => generic_ping($sc['post'] ?? 0)]; }
        weblog_ping($sc['server'] ?? '', $sc['path'] ?? '');
        return ['ret' => null];
    } finally {
        foreach ($saved as $option => $value) { update_option($option, $value); }
    }
}
function wprs_wp_comment_magic($id, $names) {
    $c = WP_Comment::get_instance($id);
    if (!$c) { return ['instance' => false]; }
    $props = [];
    foreach ($names as $name) { $props[$name] = ['isset' => isset($c->$name), 'get' => $c->$name]; }
    return ['instance' => ['comment_ID' => $c->comment_ID, 'comment_post_ID' => $c->comment_post_ID], 'props' => $props];
}
function wprs_do_all_trackbacks($sc) {
    global $wpdb;
    $wpdb->query("DELETE FROM {$wpdb->postmeta} WHERE post_id BETWEEN 9201 AND 9203 AND meta_key = '_trackbackme'");
    for ($post = 9201; $post <= 9203; $post++) {
        wprs_ping_reset(['post' => $post, 'to_ping' => $sc['to_ping'][(string) $post] ?? '', 'pinged' => $sc['pinged'][(string) $post] ?? '']);
        if (in_array($post, $sc['flagged'] ?? [], true)) { add_post_meta($post, '_trackbackme', '1'); }
    }
    do_all_trackbacks();
    $states = [];
    for ($post = 9201; $post <= 9203; $post++) {
        $states[] = ['state' => wprs_ping_state($post), 'flag' => (string) $wpdb->get_var("SELECT COUNT(*) FROM {$wpdb->postmeta} WHERE post_id = $post AND meta_key = '_trackbackme'")];
    }
    return $states;
}
function wprs_do_trackbacks($sc) {
    wprs_ping_reset($sc);
    $r = do_trackbacks(!empty($sc['missing']) ? 99999999 : $sc['post']);
    return ['ret' => is_bool($r) ? $r : null, 'state' => wprs_ping_state($sc['post'])];
}
/** One _wp_batch_update_comment_type() / _wp_check_for_scheduled_update_comment_type() scenario (see comment_maintenance.rs). */
function wprs_comment_type_batch($sc) {
    global $wpdb;
    $lock = 'update_comment_type.lock';
    $hook = 'wp_update_comment_type_batch';
    $ids = [9101, 9102, 9103];
    $list = implode(',', $ids);
    $now = time();
    $saved_cron = get_option('cron');
    update_option('cron', ['version' => 2], true);
    $wpdb->query("UPDATE {$wpdb->comments} SET comment_type = 'comment' WHERE comment_ID IN ($list)");
    $empty = (int) ($sc['empty'] ?? 0);
    if ($empty > 0) {
        $some = implode(',', array_slice($ids, 0, min(3, $empty)));
        $wpdb->query("UPDATE {$wpdb->comments} SET comment_type = '' WHERE comment_ID IN ($some)");
    }
    clean_comment_cache($ids);
    delete_option($lock);
    delete_option('finished_updating_comment_type');
    if (isset($sc['lock'])) { update_option($lock, $sc['lock_value'] ?? $now - $sc['lock']); }
    if (!empty($sc['finished'])) { update_option('finished_updating_comment_type', true); }
    if (isset($sc['scheduled'])) { wp_schedule_single_event($now + $sc['scheduled'], $hook); }
    $size = $sc['size'] ?? null;
    if (null !== $size) { add_filter('wp_update_comment_type_batch_size', static fn() => $size, 10, 1); }
    if (($sc['fn'] ?? '') === 'check') { _wp_check_for_scheduled_update_comment_type(); } else { _wp_batch_update_comment_type(); }
    $out = [
        'lock' => false !== get_option($lock),
        'finished' => (bool) get_option('finished_updating_comment_type'),
        'types' => array_map(static fn($r) => $r->comment_type, $wpdb->get_results("SELECT comment_type FROM {$wpdb->comments} WHERE comment_ID IN ($list) ORDER BY comment_ID")),
    ];
    $next = wp_next_scheduled($hook);
    $out['next'] = $next ? intdiv(($next - time() + 3), 10) * 10 : null;
    $events = 0;
    foreach (_get_cron_array() as $cron) { if (isset($cron[$hook])) { $events++; } }
    $out['events'] = $events;
    if (null !== $size) { remove_all_filters('wp_update_comment_type_batch_size'); }
    delete_option($lock);
    delete_option('finished_updating_comment_type');
    update_option('cron', $saved_cron, true);
    return $out;
}
/** wp_list_comments( $args ) over a post's approved comments. */
function wprs_list_comments($list_args, $post_id) {
    return wp_list_comments($list_args, get_approved_comments($post_id));
}
$booted = $GLOBALS['wp'];
$site_parts = parse_url((string) get_option('siteurl'));
$site_host = ($site_parts['host'] ?? '') . (isset($site_parts['port']) ? ':' . $site_parts['port'] : '');
// WP-CLI installs priority-0 closures on site_url and home_url that force the
// scheme of its --url; pinned WordPress has none, so remove them.
remove_all_filters('site_url');
remove_all_filters('home_url');
add_filter('deprecated_argument_trigger_error', '__return_false');
add_filter('doing_it_wrong_trigger_error', '__return_false');
$out = [];
foreach ($items as $item) {
    $path = $item['path'];
    $parts = parse_url($path);
    $_GET = [];
    parse_str($parts['query'] ?? '', $_GET);
    $_POST = [];
    $_SERVER['REQUEST_METHOD'] = 'GET';
    $_SERVER['HTTP_HOST'] = $site_host;
    $_SERVER['REQUEST_URI'] = $path;
    $_SERVER['PHP_SELF'] = '/index.php';
    wp_cache_flush();
    wp_set_current_user(0);
    foreach (['comment_alt', 'comment_thread_alt', 'comment_depth', 'comment', 'post', 'authordata', 'page', 'pages', 'multipage', 'more', 'numpages', 'id', 'currentday', 'previousday', 'previousweekday', 'monthnum', 'year', 'm'] as $global) {
        unset($GLOBALS[$global]);
    }
    $GLOBALS['wp_the_query'] = new WP_Query();
    $GLOBALS['wp_query'] = $GLOBALS['wp_the_query'];
    $wp = new WP();
    $wp->public_query_vars = $booted->public_query_vars;
    $wp->private_query_vars = $booted->private_query_vars;
    $GLOBALS['wp'] = $wp;
    $wp->parse_request();
    $wp->query_posts();
    $wp->handle_404();
    $wp->register_globals();
    if (!empty($item['the_post']) && have_posts()) { the_post(); }
    if (!empty($item['comment'])) { $GLOBALS['comment'] = get_comment($item['comment']); }
    $rows = [];
    foreach ($item['ops'] as $op) {
        $fn = $op['fn'];
        if ('force_theme_support' === $fn) { $GLOBALS['_wp_theme_features'][$op['args'][0]] = true; $rows[] = ['ret' => null, 'out' => '']; continue; }
        $args_ = $op['args'] ?? [];
        mt_srand(7);
        ob_start();
        try {
            $ret = $fn(...$args_);
            if ($ret instanceof DateTimeInterface) { $ret = $ret->format('Y-m-d H:i:s P'); }
            $row = ['ret' => $ret];
        } catch (Throwable $e) {
            $row = ['error' => get_class($e)];
        }
        $row['out'] = ob_get_clean();
        $rows[] = $row;
    }
    $out[] = ['path' => $path, 'rows' => $rows];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE | JSON_PRESERVE_ZERO_FRACTION);
