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
