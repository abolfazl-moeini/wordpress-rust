<?php
// Loaded by fixtures.php only. Capability fixture rows: posts in every
// ownership/status branch of map_meta_cap, attachments, revisions, core and
// unregistered post types, terms in every core taxonomy (including shared and
// invalid-taxonomy term IDs), comments and users with custom capabilities.
// Rows are found again by a `_wprs_cap_fixture` marker, so reruns are stable.
// Everything is dated 2001 (or 2099 when scheduled) or non-public, so it stays
// off the first listing pages of the HTTP fixture.
global $wpdb;
$cap_users = [];
foreach (['administrator', 'editor', 'author', 'contributor', 'subscriber'] as $role) {
    $cap_users[$role] = get_user_by('login', 'wprs_' . $role)->ID;
}
$cap_user = static function (string $login, callable $setup): int {
    $user = get_user_by('login', $login);
    if ($user) { return $user->ID; }
    $id = wp_insert_user(['user_login' => $login, 'user_pass' => wp_generate_password(32), 'user_email' => $login . '@example.test', 'role' => 'subscriber']);
    if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
    $setup(new WP_User($id));
    return $id;
};
$cap_users['custom'] = $cap_user('wprs_cap_custom', static function (WP_User $u): void {
    $u->add_cap('edit_others_posts');
    $u->add_cap('publish_posts', false);
    $u->add_cap('install_plugins');
});
$cap_users['multi'] = $cap_user('wprs_cap_multi', static function (WP_User $u): void {
    $u->set_role('author');
    $u->add_role('editor');
});
$cap_users['norole'] = $cap_user('wprs_cap_norole', static function (WP_User $u): void {
    $u->set_role('');
});
$cap_users['ghost'] = $cap_user('wprs_cap_ghost', static function (WP_User $u) use ($wpdb): void {
    update_user_meta($u->ID, $wpdb->get_blog_prefix() . 'capabilities', ['wprs_ghost_role' => true, 'read' => true, 'switch_themes' => true, 'activate_plugins' => false]);
});

$cap_post = static function (string $marker, array $data, ?callable $after = null) use ($wpdb): int {
    $found = $wpdb->get_var($wpdb->prepare("SELECT post_id FROM {$wpdb->postmeta} WHERE meta_key = '_wprs_cap_fixture' AND meta_value = %s ORDER BY post_id LIMIT 1", $marker));
    if ($found) { return (int) $found; }
    $data += ['post_type' => 'post', 'post_title' => 'Capability ' . $marker, 'post_content' => '', 'post_status' => 'publish',
              'post_date' => '2001-01-01 00:00:00', 'post_date_gmt' => '2000-12-31 16:00:00', 'post_name' => 'wprs-cap-' . $marker];
    $id = wp_insert_post(wp_slash($data), true);
    if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
    add_post_meta($id, '_wprs_cap_fixture', $marker);
    if ($after) { $after($id); }
    return $id;
};
$cap_attachment = static function (string $marker, int $parent, array $data = []) use ($wpdb): int {
    $found = $wpdb->get_var($wpdb->prepare("SELECT post_id FROM {$wpdb->postmeta} WHERE meta_key = '_wprs_cap_fixture' AND meta_value = %s ORDER BY post_id LIMIT 1", $marker));
    if ($found) { return (int) $found; }
    $data += ['post_title' => 'Capability ' . $marker, 'post_content' => '', 'post_mime_type' => 'image/png', 'guid' => 'http://example.test/' . $marker . '.png',
              'post_date' => '2001-01-01 00:00:00', 'post_date_gmt' => '2000-12-31 16:00:00', 'post_name' => 'wprs-cap-' . $marker];
    $id = wp_insert_attachment($data, false, $parent, true);
    if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
    add_post_meta($id, '_wprs_cap_fixture', $marker);
    return $id;
};
$a = $cap_users['author'];
$c = $cap_users['contributor'];
$e = $cap_users['editor'];
$cap_ids = [];
$cap_ids['author-publish'] = $cap_post('author-publish', ['post_author' => $a]);
$cap_ids['author-draft'] = $cap_post('author-draft', ['post_author' => $a, 'post_status' => 'draft']);
$cap_ids['author-pending'] = $cap_post('author-pending', ['post_author' => $a, 'post_status' => 'pending']);
$cap_ids['author-private'] = $cap_post('author-private', ['post_author' => $a, 'post_status' => 'private']);
$cap_ids['author-future'] = $cap_post('author-future', ['post_author' => $a, 'post_status' => 'future', 'post_date' => '2099-01-01 00:00:00', 'post_date_gmt' => '2098-12-31 16:00:00']);
$cap_ids['author-trash-publish'] = $cap_post('author-trash-publish', ['post_author' => $a], static function (int $id): void { wp_trash_post($id); });
$cap_ids['contributor-draft'] = $cap_post('contributor-draft', ['post_author' => $c, 'post_status' => 'draft']);
$cap_ids['contributor-trash-draft'] = $cap_post('contributor-trash-draft', ['post_author' => $c, 'post_status' => 'draft'], static function (int $id): void { wp_trash_post($id); });
$cap_ids['contributor-trash-nometa'] = $cap_post('contributor-trash-nometa', ['post_author' => $c, 'post_status' => 'trash']);
$cap_ids['zero-author-draft'] = $cap_post('zero-author-draft', ['post_author' => 0, 'post_status' => 'draft']);
$cap_ids['editor-page-draft'] = $cap_post('editor-page-draft', ['post_type' => 'page', 'post_author' => $e, 'post_status' => 'draft']);
$cap_ids['author-page-publish'] = $cap_post('author-page-publish', ['post_type' => 'page', 'post_author' => $a]);
$cap_ids['author-page-private'] = $cap_post('author-page-private', ['post_type' => 'page', 'post_author' => $a, 'post_status' => 'private']);
$cap_ids['att-unattached'] = $cap_attachment('att-unattached', 0, ['post_author' => $a]);
$cap_ids['att-private-parent'] = $cap_attachment('att-private-parent', $cap_ids['author-private'], ['post_author' => $a]);
$cap_ids['att-trash-parent'] = $cap_attachment('att-trash-parent', $cap_ids['author-trash-publish'], ['post_author' => $a]);
$cap_ids['att-trash-nometa-parent'] = $cap_attachment('att-trash-nometa-parent', $cap_ids['contributor-trash-nometa'], ['post_author' => $c]);
$cap_ids['att-draft-parent'] = $cap_attachment('att-draft-parent', $cap_ids['contributor-draft'], ['post_author' => $c]);
$cap_ids['att-missing-parent'] = $cap_attachment('att-missing-parent', 999999, ['post_author' => $c]);
$cap_ids['att-private'] = $cap_attachment('att-private', 0, ['post_author' => $a, 'post_status' => 'private']);
$cap_ids['att-self'] = $cap_attachment('att-self', 0, ['post_author' => $a]);
$wpdb->update($wpdb->posts, ['post_parent' => $cap_ids['att-self']], ['ID' => $cap_ids['att-self']]);
clean_post_cache($cap_ids['att-self']);
$cap_ids['rev-author'] = $cap_post('rev-author', ['post_type' => 'revision', 'post_status' => 'inherit', 'post_author' => $a, 'post_parent' => $cap_ids['author-publish']]);
$cap_ids['rev-draft'] = $cap_post('rev-draft', ['post_type' => 'revision', 'post_status' => 'inherit', 'post_author' => $c, 'post_parent' => $cap_ids['contributor-draft']]);
$cap_ids['rev-orphan'] = $cap_post('rev-orphan', ['post_type' => 'revision', 'post_status' => 'inherit', 'post_author' => $a, 'post_parent' => 999999]);
$cap_ids['block-author'] = $cap_post('block-author', ['post_type' => 'wp_block', 'post_author' => $a]);
$cap_ids['block-contributor-draft'] = $cap_post('block-contributor-draft', ['post_type' => 'wp_block', 'post_author' => $c, 'post_status' => 'draft']);
$cap_ids['template'] = $cap_post('template', ['post_type' => 'wp_template', 'post_author' => 1]);
$cap_ids['template-part'] = $cap_post('template-part', ['post_type' => 'wp_template_part', 'post_author' => $a, 'post_status' => 'draft']);
$cap_ids['global-styles'] = $cap_post('global-styles', ['post_type' => 'wp_global_styles', 'post_author' => 1, 'post_status' => 'private']);
$cap_ids['font-family'] = $cap_post('font-family', ['post_type' => 'wp_font_family', 'post_author' => 1]);
$cap_ids['menu-item'] = $cap_post('menu-item', ['post_type' => 'nav_menu_item', 'post_author' => $a]);
$cap_ids['changeset'] = $cap_post('changeset', ['post_type' => 'customize_changeset', 'post_author' => $a, 'post_status' => 'draft']);
$cap_ids['css'] = $cap_post('css', ['post_type' => 'custom_css', 'post_author' => $a]);
$cap_ids['oembed'] = $cap_post('oembed', ['post_type' => 'oembed_cache', 'post_author' => $a]);
$cap_ids['request'] = $cap_post('request', ['post_type' => 'user_request', 'post_author' => $a, 'post_status' => 'request-pending']);
$cap_ids['unregistered-type'] = $cap_post('unregistered-type', ['post_type' => 'wprs_unregistered', 'post_author' => $a]);
$cap_ids['unregistered-status'] = $cap_post('unregistered-status', ['post_author' => $a, 'post_status' => 'wprs-odd']);

$cap_term = static function (string $slug, string $taxonomy): int {
    $term = get_term_by('slug', $slug, $taxonomy);
    if ($term) { return $term->term_id; }
    $term = wp_insert_term('Capability ' . $slug, $taxonomy, ['slug' => $slug]);
    if (is_wp_error($term)) { throw new RuntimeException($term->get_error_message()); }
    return (int) $term['term_id'];
};
$cap_terms = [];
foreach (['post_format' => 'post-format-aside', 'nav_menu' => 'wprs-cap-menu', 'link_category' => 'wprs-cap-links',
          'wp_pattern_category' => 'wprs-cap-patterns', 'wp_template_part_area' => 'wprs-cap-area', 'wp_theme' => 'wprs-cap-theme'] as $taxonomy => $slug) {
    $cap_terms[$taxonomy] = $cap_term($slug, $taxonomy);
}
// Term IDs shared between two valid taxonomies (ambiguous), with an
// unregistered taxonomy only (one valid row), and only unregistered (invalid).
$share = static function (int $term_id, string $taxonomy) use ($wpdb): void {
    if (!$wpdb->get_var($wpdb->prepare("SELECT COUNT(*) FROM {$wpdb->term_taxonomy} WHERE term_id = %d AND taxonomy = %s", $term_id, $taxonomy))) {
        $wpdb->insert($wpdb->term_taxonomy, ['term_id' => $term_id, 'taxonomy' => $taxonomy, 'description' => '', 'parent' => 0, 'count' => 0]);
    }
};
$cap_terms['ambiguous'] = $cap_term('wprs-cap-ambiguous', 'wp_pattern_category');
$share($cap_terms['ambiguous'], 'wp_template_part_area');
$cap_terms['shared-invalid'] = $cap_term('wprs-cap-shared-invalid', 'wp_pattern_category');
$share($cap_terms['shared-invalid'], 'wprs_unregistered_tax');
$invalid = $wpdb->get_var("SELECT term_id FROM {$wpdb->terms} WHERE slug = 'wprs-cap-invalid'");
if (!$invalid) {
    $wpdb->insert($wpdb->terms, ['name' => 'Capability invalid', 'slug' => 'wprs-cap-invalid', 'term_group' => 0]);
    $invalid = $wpdb->insert_id;
}
$share((int) $invalid, 'wprs_unregistered_tax');
$cap_terms['invalid'] = (int) $invalid;
clean_term_cache(array_values($cap_terms));

$cap_comment = static function (string $marker, int $post_id, int $user_id) use ($wpdb): int {
    $found = $wpdb->get_var($wpdb->prepare("SELECT comment_id FROM {$wpdb->commentmeta} WHERE meta_key = '_wprs_cap_fixture' AND meta_value = %s ORDER BY comment_id LIMIT 1", $marker));
    if ($found) { return (int) $found; }
    $id = wp_insert_comment(['comment_post_ID' => $post_id, 'comment_author' => 'Capability ' . $marker, 'comment_author_email' => 'cap@example.test',
                             'comment_content' => 'Capability ' . $marker, 'comment_approved' => '0', 'user_id' => $user_id,
                             'comment_date' => '2001-01-01 00:00:00', 'comment_date_gmt' => '2000-12-31 16:00:00']);
    add_comment_meta($id, '_wprs_cap_fixture', $marker);
    return $id;
};
$cap_comments = [
    'author-draft' => $cap_comment('author-draft', $cap_ids['author-draft'], $a),
    'orphan' => $cap_comment('orphan', 999999, 0),
    'zero-post' => $cap_comment('zero-post', 0, 0),
];
update_option('wprs_cap_fixture_ids', ['users' => $cap_users, 'posts' => $cap_ids, 'terms' => $cap_terms, 'comments' => $cap_comments], false);
