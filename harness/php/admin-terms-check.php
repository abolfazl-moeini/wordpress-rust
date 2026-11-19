<?php
// Disposable-fixture-only wp-admin/edit-tags.php and term.php programs. Run
// after admin-screens-check.php setup, whose sessions use fixed tokens; the
// nonces here are bound to those sessions. Payloads hold nonces; never echo
// them.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Term screen contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
$term = static function ($name, $taxonomy, $extra = []) {
    $result = wp_insert_term($name, $taxonomy, $extra);
    if (is_wp_error($result)) { throw new RuntimeException('Could not add term ' . $name . ': ' . $result->get_error_message()); }
    return (int)$result['term_id'];
};
if ($mode === 'setup') {
    $data['ids'] = get_option('wprs_fixture_ids');
    $data['home'] = home_url();
    $write();
    return;
}
if ($mode === 'screens') {
    // Categories: a three-level branch, and a parent whose 22 children push
    // the hierarchical listing onto a second page that starts inside its
    // subtree. Names are distinct so ORDER BY t.name has no ties.
    $alpha = $term('Alpha parent', 'category', ['description' => 'Top level with <strong>markup</strong> and "quotes".', 'slug' => 'alpha']);
    $beta = $term('Beta child', 'category', ['parent' => $alpha]);
    $term('Gamma grandchild', 'category', ['parent' => $beta, 'description' => "Two lines\nof text"]);
    $zeta = $term('Zeta parent', 'category');
    for ($i = 1; $i <= 22; $i++) {
        $term(sprintf('Zeta child %02d', $i), 'category', ['parent' => $zeta]);
    }
    // Tags: one with an ampersand, one with a description, enough for two pages.
    $salt = $term('Salt & Pepper', 'post_tag', ['description' => 'Seasoning <em>tags</em>']);
    // Quotes and backslashes, slashed as wp_insert_term() expects.
    $quoted = $term(wp_slash('Quote\'s "double" C:\\dir'), 'post_tag', wp_slash(['description' => 'Path C:\\x\\y and "it\'s"']));
    for ($i = 1; $i <= 21; $i++) {
        $term(sprintf('Tag %02d', $i), 'post_tag');
    }
    wp_set_post_terms($data['ids']['published'], [$salt], 'post_tag', true);
    wp_set_post_terms($data['ids']['second'], [$salt], 'post_tag', true);
    wp_set_post_terms($data['ids']['second'], [$alpha, $beta], 'category', true);
    // The editor hides two tag columns.
    update_user_option(get_user_by('login', 'wprs_editor')->ID, 'manageedit-post_tagcolumnshidden', ['description', 'posts'], true);
    $data['terms'] = ['alpha' => $alpha, 'beta' => $beta, 'zeta' => $zeta, 'salt' => $salt, 'quoted' => $quoted, 'default' => 1];
    $write();
    return;
}
if ($mode !== 'before') { throw new RuntimeException('Unknown term screen mode'); }
// One write program: the terms it acts on, and each role's nonces for them.
$ids = $data['ids'];
$terms = [];
$terms['alpha'] = $term('Alpha parent', 'category', ['description' => 'Has a child']);
$terms['beta'] = $term('Beta child', 'category', ['parent' => $terms['alpha'], 'description' => 'Below alpha']);
$terms['gamma'] = $term('Gamma other', 'category');
$terms['salt'] = $term('Salt & Pepper', 'post_tag', ['description' => 'Seasoning']);
$terms['pepper'] = $term('Pepper only', 'post_tag');
$terms['quoted'] = $term(wp_slash('Back\\slash "tag"'), 'post_tag', wp_slash(['description' => 'Keeps C:\\temp']));
add_term_meta($terms['gamma'], 'wprs_note', 'deleted with the term');
add_term_meta($terms['gamma'], 'wprs_note', 'second row');
$terms['default'] = (int)get_option('default_category');
$terms['tag'] = (int)get_term_by('slug', 'wprs-tag', 'post_tag')->term_id;
wp_set_post_terms($ids['published'], [$terms['salt'], $terms['pepper']], 'post_tag', true);
wp_set_post_terms($ids['second'], [$terms['alpha']], 'category');
wp_set_post_terms($ids['third'], [$terms['alpha'], $terms['beta']], 'category');
$data['terms'] = $terms;
$data['nonces'] = [];
foreach (['administrator', 'editor', 'author'] as $role) {
    $user = $role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $role);
    $token = 'wprs-admin-screen-' . $role . '-token-' . str_repeat('0', 16);
    $_COOKIE[LOGGED_IN_COOKIE] = wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token);
    wp_set_current_user($user->ID);
    $nonces = ['add' => wp_create_nonce('add-tag'), 'bulk' => wp_create_nonce('bulk-tags'), 'inline' => wp_create_nonce('taxinlineeditnonce')];
    foreach ($terms as $name => $id) {
        $nonces['delete:' . $name] = wp_create_nonce('delete-tag_' . $id);
        $nonces['update:' . $name] = wp_create_nonce('update-tag_' . $id);
    }
    $data['nonces'][$role] = $nonces;
}
wp_set_current_user(0);
unset($_COOKIE[LOGGED_IN_COOKIE]);
$write();
