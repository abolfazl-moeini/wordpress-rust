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
    $query = $GLOBALS['wp_query'];
    $row = ['path' => $path, 'request_vars' => $wp->query_vars,
        'request' => $query->request === null ? null : $GLOBALS['wpdb']->remove_placeholder_escape($query->request),
        'posts' => array_map(fn($post) => (int) $post->ID, $query->posts),
        'post_count' => $query->post_count, 'found_posts' => (int) $query->found_posts,
        'max_num_pages' => (int) $query->max_num_pages,
        'comments' => array_map(fn($comment) => (int) $comment->comment_ID, $query->comments ?? [])];
    foreach ($flags as $flag) { $row[$flag] = (bool) $query->$flag; }
    $out[] = $row;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
