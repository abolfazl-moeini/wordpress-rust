<?php
// Main-query oracle: WP::parse_request, WP::query_posts and WP::handle_404 for
// anonymous front-end GET requests. Output fields are compared with
// `wprs query-check`. No headers are sent and no template is loaded.
$paths = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$flags = ['is_single', 'is_preview', 'is_page', 'is_archive', 'is_date', 'is_year', 'is_month', 'is_day',
    'is_time', 'is_author', 'is_category', 'is_tag', 'is_tax', 'is_search', 'is_feed', 'is_comment_feed',
    'is_trackback', 'is_home', 'is_privacy_policy', 'is_404', 'is_embed', 'is_paged', 'is_admin',
    'is_attachment', 'is_singular', 'is_robots', 'is_favicon', 'is_posts_page', 'is_post_type_archive'];
// Query vars added during init (rewrite tags such as the sitemap vars) live on
// the booted global WP object; each simulated request starts from those.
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
    $id = $GLOBALS['_wp_current_template_id'] ?? null;
    $found = $id ? get_block_template($id) : null;
    $out[] = ['path' => $path, 'template' => $found ? [
        'id' => $found->id, 'theme' => $found->theme, 'slug' => $found->slug,
        'type' => $found->type, 'source' => $found->source,
        'content' => $GLOBALS['_wp_current_template_content'], 'has_theme_file' => $found->has_theme_file,
    ] : null];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
