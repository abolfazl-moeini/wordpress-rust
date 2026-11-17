<?php
// Harness only. Scale fixture family (SPEC.md §11.1): 10,000 posts, 50,000
// comments, 2,000 terms, 1,000 users and long meta tables, built through the
// WordPress APIs on this instance's disposable reference site. Content comes
// from a fixed seed and fixed dates, so every build is the same.
if (get_option('wprs_scale_fixture') === '1') { echo "scale fixture already present\n"; return; }
if (get_option('wprs_scale_fixture') !== false) { throw new RuntimeException('Scale fixture version changed; recreate this instance'); }
[$posts_total, $comments_total, $categories_total, $tags_total, $users_total] = [10000, 50000, 500, 1500, 1000];
update_option('wprs_db_version', '1', false);
update_option('posts_per_page', 10);
update_option('comments_per_page', 20);
update_option('page_comments', 1);
update_option('timezone_string', 'UTC');
mt_srand(20261116);
kses_remove_filters();
wp_defer_term_counting(true);
wp_defer_comment_counting(true);
wp_suspend_cache_addition(true);
remove_action('wp_after_insert_post', 'wp_save_post_revision_on_insert', 9);
// The fixture never logs in as these users; a cheap hash keeps the build short.
add_filter('wp_hash_password_options', static fn() => ['cost' => 4]);
$ok = static function ($value) {
    if (is_wp_error($value)) { throw new RuntimeException($value->get_error_message()); }
    return $value;
};
$words = ['alpha', 'bravo', 'charlie', 'delta', 'echo', 'foxtrot', 'golf', 'hotel', 'india', 'juliet', 'kilo', 'lima', 'mike',
          'november', 'oscar', 'papa', 'quebec', 'romeo', 'sierra', 'tango', 'uniform', 'victor', 'whiskey', 'xray', 'yankee', 'zulu'];
$text = static function (int $count) use ($words): string {
    $out = [];
    for ($i = 0; $i < $count; $i++) { $out[] = $words[mt_rand(0, 25)]; }
    return ucfirst(implode(' ', $out)) . '.';
};
$users = [];
$roles = ['subscriber', 'subscriber', 'subscriber', 'contributor', 'author', 'author', 'editor'];
for ($i = 1; $i <= $users_total; $i++) {
    $users[] = $ok(wp_insert_user(['user_login' => sprintf('scale_user_%04d', $i), 'user_pass' => 'scale', 'user_email' => "scale$i@example.test",
        'role' => $roles[$i % 7], 'display_name' => "Scale User $i", 'user_registered' => gmdate('Y-m-d H:i:s', 1262304000 + $i * 86400)]));
    if ($i % 250 === 0) { echo "$i users\n"; }
}
$authors = array_values(array_filter($users, static fn($id) => user_can($id, 'edit_posts')));
$categories = [];
for ($i = 1; $i <= $categories_total; $i++) {
    // Every fifth category nests under an earlier one.
    $parent = ($i % 5 === 0 && $categories) ? $categories[mt_rand(0, count($categories) - 1)] : 0;
    $categories[] = (int) $ok(wp_insert_term(sprintf('Scale category %04d', $i), 'category', ['slug' => sprintf('scale-category-%04d', $i), 'parent' => $parent]))['term_id'];
}
$tags = [];
for ($i = 1; $i <= $tags_total; $i++) {
    $tags[] = (int) $ok(wp_insert_term(sprintf('Scale tag %04d', $i), 'post_tag', ['slug' => sprintf('scale-tag-%04d', $i)]))['term_id'];
}
echo count($categories) + count($tags) . " terms\n";
$start = 1104537600; // 2005-01-01 00:00:00 UTC; one post about every 15.7 hours.
$posts = [];
for ($i = 1; $i <= $posts_total; $i++) {
    $date = gmdate('Y-m-d H:i:s', $start + $i * 56521);
    $paragraphs = [];
    for ($p = 0, $n = mt_rand(1, 6); $p < $n; $p++) { $paragraphs[] = '<!-- wp:paragraph --><p>' . $text(mt_rand(20, 60)) . '</p><!-- /wp:paragraph -->'; }
    $status = $i % 97 === 0 ? 'draft' : ($i % 211 === 0 ? 'private' : 'publish');
    $id = $ok(wp_insert_post(['post_type' => $i % 50 === 0 ? 'page' : 'post', 'post_status' => $status, 'post_title' => sprintf('Scale post %05d %s', $i, $text(3)),
        'post_name' => sprintf('scale-post-%05d', $i), 'post_content' => implode("\n", $paragraphs), 'post_excerpt' => $i % 7 === 0 ? $text(12) : '',
        'post_author' => $authors[mt_rand(0, count($authors) - 1)], 'post_date' => $date, 'post_date_gmt' => $date,
        'comment_status' => $i % 13 === 0 ? 'closed' : 'open', 'ping_status' => 'closed'], true));
    if ($i % 50 !== 0) {
        $picked = [];
        for ($c = 0, $n = mt_rand(1, 3); $c < $n; $c++) { $picked[] = $categories[mt_rand(0, $categories_total - 1)]; }
        wp_set_post_terms($id, array_unique($picked), 'category');
        $picked = [];
        for ($c = 0, $n = mt_rand(0, 5); $c < $n; $c++) { $picked[] = $tags[mt_rand(0, $tags_total - 1)]; }
        if ($picked) { wp_set_post_terms($id, array_unique($picked), 'post_tag'); }
        if ($status === 'publish') { $posts[] = [$id, $start + $i * 56521]; }
    }
    // Long meta table: five rows a post, scalar and structured values.
    add_post_meta($id, 'scale_views', (string) mt_rand(0, 100000));
    add_post_meta($id, 'scale_rating', (string) (mt_rand(0, 50) / 10));
    add_post_meta($id, 'scale_flag', $i % 2 ? 'yes' : 'no');
    add_post_meta($id, 'scale_label', $text(2));
    add_post_meta($id, 'scale_data', ['index' => $i, 'tags' => [$text(1), $text(1)], 'nested' => ['on' => (bool) ($i % 3)]]);
    if ($i % 1000 === 0) { echo "$i posts\n"; }
}
// Comments concentrate on some posts, so comment paging and counts vary.
$published = count($posts);
for ($i = 1; $i <= $comments_total; $i++) {
    [$post_id, $time] = $posts[$i % 20 === 0 ? $i % 50 : mt_rand(0, $published - 1)];
    $date = gmdate('Y-m-d H:i:s', $time + $i);
    $id = $ok(wp_insert_comment(['comment_post_ID' => $post_id, 'comment_author' => "Scale reader $i", 'comment_author_email' => "reader$i@example.test",
        'comment_author_IP' => '127.0.0.1', 'comment_content' => $text(mt_rand(5, 40)), 'comment_approved' => $i % 53 === 0 ? 0 : 1,
        'comment_date' => $date, 'comment_date_gmt' => $date, 'user_id' => $i % 31 === 0 ? $users[$i % $users_total] : 0]));
    if ($i % 10 === 0) { add_comment_meta($id, 'scale_score', (string) mt_rand(-5, 5)); }
    if ($i % 10000 === 0) { echo "$i comments\n"; }
}
wp_suspend_cache_addition(false);
wp_defer_term_counting(false);
wp_defer_comment_counting(false);
wp_cache_flush();
update_option('wprs_scale_fixture', '1', false);
echo "scale fixture complete\n";
