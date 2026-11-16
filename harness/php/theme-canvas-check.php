<?php
// Block template body oracle: get_the_block_template_html() for each request
// after the main query and block template resolution, with the enqueued
// styles and block-supports CSS it produced. Run one path per process: the
// wp_unique_id counter is process-wide.
$paths = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$booted = $GLOBALS['wp'];
$out = [];
foreach ($paths as $path) {
    $parts = parse_url($path);
    $_GET = [];
    parse_str($parts['query'] ?? '', $_GET);
    $_POST = [];
    $_SERVER['REQUEST_METHOD'] = 'GET';
    $_SERVER['REQUEST_URI'] = $path;
    $_SERVER['PHP_SELF'] = '/index.php';
    wp_cache_flush();
    wp_set_current_user(0);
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
    unset($GLOBALS['_wp_current_template_id'], $GLOBALS['_wp_current_template_content']);
    $tags = [
        'is_embed' => 'get_embed_template', 'is_404' => 'get_404_template',
        'is_search' => 'get_search_template', 'is_front_page' => 'get_front_page_template',
        'is_home' => 'get_home_template', 'is_privacy_policy' => 'get_privacy_policy_template',
        'is_post_type_archive' => 'get_post_type_archive_template', 'is_tax' => 'get_taxonomy_template',
        'is_attachment' => 'get_attachment_template', 'is_single' => 'get_single_template',
        'is_page' => 'get_page_template', 'is_singular' => 'get_singular_template',
        'is_category' => 'get_category_template', 'is_tag' => 'get_tag_template',
        'is_author' => 'get_author_template', 'is_date' => 'get_date_template',
        'is_archive' => 'get_archive_template',
    ];
    $template = false;
    foreach ($tags as $tag => $getter) {
        if (call_user_func($tag)) { $template = call_user_func($getter); }
        if ($template) { break; }
    }
    if (!$template) { $template = get_index_template(); }
    $html = get_the_block_template_html();
    $out[] = ['path' => $path, 'html' => $html, 'styles' => array_values($GLOBALS['wp_styles']->queue),
        'layout_css' => wp_style_engine_get_stylesheet_from_context('block-supports', ['prettify' => false]),
        'variation_css' => implode("\n", (array) ($GLOBALS['wp_styles']->get_data('block-style-variation-styles', 'after') ?: []))];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
