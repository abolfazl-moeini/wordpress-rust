<?php
// WP_Query arguments oracle: `new WP_Query( $args )` for each {id, args}
// case, reporting the request SQL (placeholder escapes removed), the post
// IDs and the counts. Compared with `wprs query-check` given the same file.
global $wpdb;
$cases = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$out = [];
foreach ($cases as $case) {
    wp_cache_flush();
    wp_set_current_user(0);
    $query = new WP_Query($case['args']);
    $out[] = [
        'id' => $case['id'],
        'request' => $wpdb->remove_placeholder_escape($query->request),
        'posts' => array_map(static fn($post) => is_object($post) ? $post->ID : (int) $post, $query->posts),
        'found_posts' => (int) $query->found_posts,
        'max_num_pages' => (int) $query->max_num_pages,
    ];
}
echo wp_json_encode($out);
