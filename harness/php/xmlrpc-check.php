<?php
// Private, disposable-fixture-only XML-RPC contract. Payloads hold per-run
// fixture passwords; never echo them or pass them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') {
    throw new RuntimeException('XML-RPC contract requires the disposable reference');
}
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) {
    file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
    chmod($file, 0600);
};
if ($mode === 'setup') {
    $data['users'] = [];
    $hash = wp_hash_password($data['password']);
    foreach (['administrator', 'editor', 'author', 'contributor', 'subscriber'] as $role) {
        $user = get_user_by('login', 'wprs_' . $role);
        if (!$user) {
            throw new RuntimeException('Missing role fixture: ' . $role);
        }
        $wpdb->update($wpdb->users, ['user_pass' => $hash], ['ID' => $user->ID]);
        clean_user_cache($user);
        $data['users'][$role] = [
            'id'    => (int) $user->ID,
            'login' => $user->user_login,
            'email' => $user->user_email,
        ];
    }
    // Populate profile fields on editor so user-info / prepare_user tests exercise non-empty values.
    $editor_id = $data['users']['editor']['id'];
    wp_update_user([
        'ID'          => $editor_id,
        'first_name'  => 'Fixture',
        'last_name'   => 'Editor',
        'description' => 'XML-RPC fixture editor bio.',
        'user_url'    => 'https://example.org/editor',
    ]);
    // Prepare fixture terms and termmeta for term/tag/category XML-RPC tests.
    $cat = wp_insert_term('XML-RPC Fixture Cat', 'category', [
        'slug'        => 'xmlrpc-fixture-cat',
        'description' => 'Initial fixture category description.',
    ]);
    if (is_wp_error($cat)) {
        throw new RuntimeException('Failed to create fixture category: ' . $cat->get_error_message());
    }
    $cat_id = (int) $cat['term_id'];
    $meta_id = (int) add_term_meta($cat_id, 'xmlrpc_meta_key', 'initial_value');
    $delete_meta_id = (int) add_term_meta($cat_id, 'xmlrpc_delete_key', 'to_delete');
    $child_cat = wp_insert_term('XML-RPC Child Cat', 'category', [
        'slug'   => 'xmlrpc-child-cat',
        'parent' => $cat_id,
    ]);
    if (is_wp_error($child_cat)) {
        throw new RuntimeException('Failed to create child category: ' . $child_cat->get_error_message());
    }
    $tag = wp_insert_term('XML-RPC Fixture Tag', 'post_tag', [
        'slug'        => 'xmlrpc-fixture-tag',
        'description' => 'Initial fixture tag.',
    ]);
    if (is_wp_error($tag)) {
        throw new RuntimeException('Failed to create fixture tag: ' . $tag->get_error_message());
    }
    $tag_id = (int) $tag['term_id'];
    $post_ids = get_posts(['numberposts' => 1, 'post_status' => 'publish', 'fields' => 'ids']);
    if ($post_ids) {
        wp_set_post_tags((int) $post_ids[0], [$tag_id], true);
    }
    $data['terms'] = [
        'cat_id'         => $cat_id,
        'child_cat_id'   => (int) $child_cat['term_id'],
        'tag_id'         => $tag_id,
        'meta_id'        => $meta_id,
        'delete_meta_id' => $delete_meta_id,
    ];
    $write();
    echo "xmlrpc fixtures prepared\n";
    return;
}
if ($mode === 'before') {
    foreach (($data['case']['options'] ?? []) as $name => $value) {
        update_option($name, $value);
    }
    return;
}
throw new RuntimeException('Unknown xmlrpc contract mode: ' . $mode);
