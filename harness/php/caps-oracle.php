<?php
// Loaded only by WP-CLI against the disposable native reference site.
// Emits JSON lines of {request, expected} for `wprs cap-check`: map_meta_cap's
// array and user_can/current_user_can for every fixture user against a matrix
// of capabilities and object arguments, plus author_can, is_super_admin and the
// registered post type/taxonomy capability objects. $args[0] names the option
// variant the runner applied to both databases ('base' or 'options').
global $wpdb;
$variant = $args[0] ?? 'base';
$out = [];
$encode = static function ($value) use (&$encode) {
    if (is_object($value)) {
        $props = [];
        foreach (get_object_vars($value) as $k => $v) { $props[$k] = $encode($v); }
        return ['__object' => (object) $props];
    }
    if (is_array($value)) { return array_map($encode, $value); }
    return $value;
};
$emit = static function (array $request, $expected) use (&$out, $encode): void {
    if (isset($request['args'])) { $request['args'] = $encode($request['args']); }
    $out[] = ['request' => $request, 'expected' => $expected];
};
$fixture = get_option('wprs_cap_fixture_ids');
$users = array_values(array_unique(array_merge([0, 1, 999999], array_map('intval', $fixture['users']))));
$posts = array_map('intval', $wpdb->get_col("SELECT ID FROM {$wpdb->posts} ORDER BY ID"));
$post_args = array_merge($posts, [0, 999999, -1, '', 'abc', (string) $fixture['posts']['author-publish'], ' ' . $fixture['posts']['author-draft'], true, null]);
$comments = array_map('intval', $wpdb->get_col("SELECT comment_ID FROM {$wpdb->comments} ORDER BY comment_ID"));
$comment_args = array_merge($comments, [0, 999999, '']);
$terms = array_values(array_unique(array_map('intval', $wpdb->get_col("SELECT term_id FROM {$wpdb->terms} ORDER BY term_id"))));
$term_args = array_merge($terms, [0, 999999]);
$user_args = array_merge($users, [-1, '1', 'abc']);
$meta_keys = ['wprs_plain', '_wprs_protected', 'footnotes', 'wp_pattern_sync_status', '_wp_note_status', 'wp_persisted_preferences',
              "\t_tab", ' _space', '', '0', 'x_y', "\u{e9}_accent", "\u{a9}_copyright", 7, null];
$post_caps = ['edit_post', 'delete_post', 'read_post', 'publish_post', 'edit_page', 'delete_page', 'read_page',
              'edit_block', 'read_block', 'delete_block', 'edit_template', 'read_template', 'delete_template'];
$plain_caps = ['read', 'exist', 'do_not_allow', 'level_0', 'level_7', 'level_10', '5', '10', ' 2', 'administrator', 'subscriber', 'wprs_ghost_role',
    'edit_posts', 'edit_others_posts', 'edit_published_posts', 'edit_private_posts', 'publish_posts', 'delete_posts', 'delete_others_posts',
    'delete_published_posts', 'delete_private_posts', 'read_private_posts', 'edit_pages', 'edit_others_pages', 'publish_pages', 'read_private_pages',
    'upload_files', 'manage_options', 'manage_categories', 'moderate_comments', 'switch_themes', 'edit_theme_options', 'list_users', 'export', 'import',
    'install_plugins', 'activate_plugins', 'install_themes', 'update_core', 'view_site_health_checks', 'install_languages', 'resume_plugins', 'resume_themes',
    'remove_users', 'promote_users', 'create_users', 'delete_users', 'edit_users', 'edit_dashboard',
    // Meta caps without arguments (including the _doing_it_wrong paths).
    'remove_user', 'promote_user', 'add_users', 'edit_user', 'delete_user', 'edit_post', 'delete_post', 'read_post', 'publish_post', 'edit_page',
    'delete_page', 'read_page', 'edit_post_meta', 'add_comment_meta', 'delete_term_meta', 'edit_user_meta', 'edit_comment', 'edit_term',
    'delete_term', 'assign_term', 'unfiltered_upload', 'edit_css', 'unfiltered_html', 'edit_files', 'edit_plugins', 'edit_themes',
    'update_plugins', 'delete_plugins', 'upload_plugins', 'update_themes', 'delete_themes', 'upload_themes', 'update_languages',
    'deactivate_plugins', 'activate_plugin', 'deactivate_plugin', 'resume_plugin', 'resume_theme', 'manage_links', 'customize', 'delete_site',
    'manage_post_tags', 'edit_categories', 'edit_post_tags', 'delete_categories', 'delete_post_tags', 'assign_categories', 'assign_post_tags',
    'create_sites', 'delete_sites', 'manage_network', 'manage_sites', 'manage_network_users', 'manage_network_plugins', 'manage_network_themes',
    'manage_network_options', 'upgrade_network', 'setup_network', 'update_php', 'update_https', 'export_others_personal_data',
    'erase_others_personal_data', 'manage_privacy_options', 'edit_blocks', 'edit_others_blocks', 'publish_blocks', 'read_private_blocks',
    'delete_blocks', 'delete_private_blocks', 'delete_published_blocks', 'delete_others_blocks', 'edit_private_blocks', 'edit_published_blocks',
    'edit_block', 'read_template', 'customize_changeset', 'edit_customize_changeset', 'edit_edit_theme_options', 'wprs_unknown_cap', ''];
if ($variant === 'options') {
    // The runner set page_for_posts, page_on_front, wp_page_for_privacy_policy,
    // link_manager_enabled and default_term_* options; probe those branches.
    $post_caps = ['edit_post', 'delete_post', 'read_post', 'edit_page', 'delete_page'];
    $plain_caps = ['manage_links', 'manage_options', 'manage_privacy_options'];
    $post_args = $posts;
}
$check = static function (int $uid, string|int $cap, array $args) use ($emit): void {
    $emit(['op' => 'check', 'user' => $uid, 'current' => get_current_user_id(), 'cap' => (string) $cap, 'args' => $args],
          ['caps' => map_meta_cap($cap, $uid, ...$args), 'can' => user_can($uid, $cap, ...$args), 'current_can' => current_user_can($cap, ...$args)]);
};
$css = $fixture['posts']['css'];
foreach ($users as $uid) {
    wp_set_current_user($uid);
    $emit(['op' => 'super', 'user' => $uid, 'current' => get_current_user_id()], is_super_admin($uid));
    foreach ($plain_caps as $cap) { $check($uid, $cap, []); }
    foreach ($post_caps as $cap) {
        foreach ($post_args as $arg) {
            // A post type without map_meta_cap has no edit_page/read_page/delete_page
            // property: PHP warns and returns [null]. Rust reports Unsupported.
            if ($arg === $css && str_ends_with($cap, '_page')) { continue; }
            $check($uid, $cap, [$arg]);
        }
    }
    if ($variant === 'options') {
        foreach ($terms as $term) { $check($uid, 'delete_term', [$term]); }
        continue;
    }
    foreach (['edit_comment'] as $cap) { foreach ($comment_args as $arg) { $check($uid, $cap, [$arg]); } }
    foreach (['edit_term', 'delete_term', 'assign_term'] as $cap) { foreach ($term_args as $arg) { $check($uid, $cap, [$arg]); } }
    foreach (['edit_user', 'edit_users', 'remove_user', 'promote_user', 'delete_user', 'create_app_password', 'list_app_passwords',
              'read_app_password', 'edit_app_password', 'delete_app_passwords', 'delete_app_password'] as $cap) {
        foreach ($user_args as $arg) { $check($uid, $cap, [$arg]); }
    }
    $meta_posts = [$fixture['posts']['author-publish'], $fixture['posts']['contributor-draft'], $fixture['posts']['block-author'],
                   $fixture['posts']['author-page-publish'], $fixture['posts']['att-unattached'], $fixture['posts']['rev-author'], $css, 999999, 0];
    $meta_objects = ['post' => $meta_posts, 'comment' => [$comments[0], $fixture['comments']['author-draft'], $fixture['comments']['orphan'], 999999],
                     'term' => [1, $fixture['terms']['nav_menu'], $fixture['terms']['ambiguous'], $fixture['terms']['invalid'], 999999],
                     'user' => [1, $fixture['users']['author'], $fixture['users']['subscriber'], 999999]];
    foreach ($meta_objects as $type => $objects) {
        foreach (['edit', 'add', 'delete'] as $action) {
            foreach ($objects as $object) {
                $check($uid, "{$action}_{$type}_meta", [$object]);
                foreach ($meta_keys as $key) {
                    $meta_key = $key === 'wp_persisted_preferences' ? $wpdb->get_blog_prefix() . 'persisted_preferences' : $key;
                    $check($uid, "{$action}_{$type}_meta", [$object, $meta_key]);
                }
            }
        }
    }
    foreach ($posts as $post) {
        foreach (['edit_post', 'read', 'publish_posts', 'delete_users'] as $cap) {
            $emit(['op' => 'author', 'user' => $uid, 'current' => get_current_user_id(), 'cap' => $cap, 'args' => [$post]], author_can($post, $cap, $post));
        }
    }
}
if ($variant === 'base') {
    // edit_block_binding registers meta caps for the request; keep it last.
    foreach ($users as $uid) {
        wp_set_current_user($uid);
        $contexts = [(object) ['name' => 'core/edit-site'], (object) ['name' => 'core/edit-post'], (object) []];
        foreach ($posts as $post) {
            // An unregistered post type is a fatal error in PHP (property on null).
            if ($post === $fixture['posts']['unregistered-type']) { continue; }
            $contexts[] = (object) ['post' => (object) ['ID' => $post]];
        }
        $contexts[] = (object) ['post' => (object) ['ID' => 999999]];
        foreach ($contexts as $context) { $check($uid, 'edit_block_binding', [$context]); }
        foreach (['edit_customize_changeset', 'edit_edit_theme_options', 'read_edit_theme_options'] as $cap) {
            foreach ([$fixture['posts']['changeset'], $fixture['posts']['menu-item'], $fixture['posts']['author-publish']] as $post) {
                $check($uid, $cap, [$post]);
            }
        }
    }
    $types = [];
    foreach (get_post_types([], 'objects') as $name => $type) {
        $types[$name] = ['map_meta_cap' => $type->map_meta_cap, 'cap' => $type->cap];
    }
    $taxonomies = [];
    foreach (get_taxonomies([], 'objects') as $name => $taxonomy) { $taxonomies[$name] = $taxonomy->cap; }
    $emit(['op' => 'registry'], ['post_types' => $types, 'taxonomies' => $taxonomies]);
}
foreach ($out as $line) {
    echo wp_json_encode($line, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE), "\n";
}
