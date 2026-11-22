<?php
// Block-level presets oracle: theme-custom-css-check.php plus what the
// closures wp_enqueue_block_support_styles() adds to wp_head while the block
// renders print (a `support_styles` field, present only when non-empty).
// Compared with `wprs query-check --block`.
$paths = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$flags = ['is_single', 'is_preview', 'is_page', 'is_archive', 'is_date', 'is_year', 'is_month', 'is_day',
    'is_time', 'is_author', 'is_category', 'is_tag', 'is_tax', 'is_search', 'is_feed', 'is_comment_feed',
    'is_trackback', 'is_home', 'is_privacy_policy', 'is_404', 'is_embed', 'is_paged', 'is_admin',
    'is_attachment', 'is_singular', 'is_robots', 'is_favicon', 'is_posts_page', 'is_post_type_archive'];
// Query vars added during init (rewrite tags such as the sitemap vars) live on
// the booted global WP object; each simulated request starts from those.
$booted = $GLOBALS['wp'];
$out = [];
$user_id = isset($args[2]) ? (int) $args[2] : 0;
$site_parts = parse_url((string) get_option('siteurl'));
$site_host = ($site_parts['host'] ?? '') . (isset($site_parts['port']) ? ':' . $site_parts['port'] : '');
foreach ($paths as $path) {
    $parts = parse_url($path);
    $_GET = [];
    parse_str($parts['query'] ?? '', $_GET);
    $_POST = [];
    $_SERVER['REQUEST_METHOD'] = 'GET';
    $_SERVER['HTTP_HOST'] = $site_host;
    $_SERVER['REQUEST_URI'] = $path;
    $_SERVER['PHP_SELF'] = '/index.php';
    wp_cache_flush();
    wp_set_current_user($user_id);
    // Comment-template globals start unset in every request.
    foreach (['comment_alt', 'comment_thread_alt', 'comment_depth', 'comment'] as $global) {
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
    if (!empty($GLOBALS['post'])) { setup_postdata($GLOBALS['post']); }
    $GLOBALS['wp_styles']->queue = [];
    $GLOBALS['wp_styles']->done = [];
    WP_Style_Engine_CSS_Rules_Store::remove_all_stores();
    foreach (['seen_menu_names' => [], 'has_submenus' => false] as $property => $value) {
        $reflection = new ReflectionProperty(WP_Navigation_Block_Renderer::class, $property);
        $reflection->setValue(null, $value);
    }
    wp_deregister_style('block-style-variation-styles');
    wp_deregister_style('wp-block-custom-css');
    remove_all_actions('wp_head');
    $html = do_blocks($args[1]);
    ob_start();
    do_action('wp_head');
    $support_styles = ob_get_clean();
    $out[] = ['path' => $path, 'html' => $html, 'styles' => array_values($GLOBALS['wp_styles']->queue),
        'layout_css' => wp_style_engine_get_stylesheet_from_context('block-supports', ['prettify' => false]),
        'variation_css' => implode("\n", (array) ($GLOBALS['wp_styles']->get_data('block-style-variation-styles', 'after') ?: []))];
    $custom_css = implode("\n", (array) ($GLOBALS['wp_styles']->get_data('wp-block-custom-css', 'after') ?: []));
    if ('' !== $custom_css) {
        $out[count($out) - 1]['custom_css'] = $custom_css;
    }
    if ('' !== $support_styles) {
        $out[count($out) - 1]['support_styles'] = $support_styles;
    }
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
