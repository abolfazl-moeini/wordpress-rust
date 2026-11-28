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

    // Duplicate category name under different parents to test ambiguous hierarchical terms_names.
    $dup_parent_a = wp_insert_term('XML-RPC Dup Parent A', 'category', ['slug' => 'xmlrpc-dup-parent-a']);
    $dup_parent_b = wp_insert_term('XML-RPC Dup Parent B', 'category', ['slug' => 'xmlrpc-dup-parent-b']);
    if (!is_wp_error($dup_parent_a) && !is_wp_error($dup_parent_b)) {
        wp_insert_term('XML-RPC Ambiguous', 'category', ['parent' => (int) $dup_parent_a['term_id']]);
        wp_insert_term('XML-RPC Ambiguous', 'category', ['parent' => (int) $dup_parent_b['term_id']]);
    }

    // Prepare fixture posts, revisions, pages, and comments for Slice 3 XML-RPC tests.
    $admin_id = $data['users']['administrator']['id'];
    wp_set_current_user($admin_id);
    $fx_post_id = wp_insert_post([
        'post_title'     => 'XML-RPC Fixture Post v1',
        'post_content'   => 'Initial fixture post content.',
        'post_excerpt'   => 'Fixture post excerpt.',
        'post_status'    => 'publish',
        'post_type'      => 'post',
        'post_author'    => $admin_id,
        'comment_status' => 'open',
        'ping_status'    => 'open',
        'post_category'  => [$cat_id],
    ], true);
    if (is_wp_error($fx_post_id)) {
        throw new RuntimeException('Failed to create fixture post: ' . $fx_post_id->get_error_message());
    }
    $fx_post_id = (int) $fx_post_id;
    wp_set_post_tags($fx_post_id, [$tag_id], false);
    // Update once so revisions exist (v1 + v2).
    wp_update_post([
        'ID'           => $fx_post_id,
        'post_title'   => 'XML-RPC Fixture Post v2',
        'post_content' => 'Updated fixture post content v2.',
    ]);
    $revs = wp_get_post_revisions($fx_post_id, ['order' => 'ASC', 'orderby' => 'ID']);
    $oldest_rev = $revs ? (int) reset($revs)->ID : 0;

    $post_meta_id = (int) add_post_meta($fx_post_id, 'xmlrpc_post_key', 'post_initial_val');
    $post_delete_meta_id = (int) add_post_meta($fx_post_id, 'xmlrpc_post_del_key', 'post_del_val');
    add_post_meta($fx_post_id, '_xmlrpc_protected_key', 'hidden_secret');
    add_post_meta($fx_post_id, 'enclosure', "https://example.org/audio.mp3\n12345\naudio/mpeg\n");

    // Unattached attachment row to exercise attach_uploads() during wp.newPost and media queries.
    $unattached_att_id = (int) wp_insert_post([
        'post_title'     => 'XML-RPC Unattached Upload',
        'post_status'    => 'inherit',
        'post_type'      => 'attachment',
        'post_mime_type' => 'text/plain',
        'post_parent'    => 0,
        'guid'           => 'https://example.org/uploads/xmlrpc-attach.txt',
        'post_author'    => $admin_id,
    ]);
    // Attached image attachment row with metadata and alt text for wp.getMediaItem / wp.getMediaLibrary.
    $attached_att_id = (int) wp_insert_post([
        'post_title'     => 'XML-RPC Attached Photo',
        'post_excerpt'   => 'Attached photo caption.',
        'post_content'   => 'Attached photo description.',
        'post_status'    => 'inherit',
        'post_type'      => 'attachment',
        'post_mime_type' => 'image/jpeg',
        'post_parent'    => $fx_post_id,
        'guid'           => home_url('/wp-content/uploads/2025/01/xmlrpc-fixture-photo.jpg'),
        'post_author'    => $admin_id,
    ]);
    update_post_meta($attached_att_id, '_wp_attached_file', '2025/01/xmlrpc-fixture-photo.jpg');
    update_post_meta($attached_att_id, '_wp_attachment_image_alt', 'XML-RPC fixture alt text');
    update_post_meta($attached_att_id, '_wp_attachment_metadata', [
        'width'  => 640,
        'height' => 480,
        'file'   => '2025/01/xmlrpc-fixture-photo.jpg',
        'sizes'  => [],
    ]);

    $closed_post_id = (int) wp_insert_post([
        'post_title'     => 'XML-RPC Closed Comments Post',
        'post_content'   => 'Comments are closed here.',
        'post_status'    => 'publish',
        'post_author'    => $admin_id,
        'comment_status' => 'closed',
        'ping_status'    => 'closed',
    ]);
    $password_post_id = (int) wp_insert_post([
        'post_title'     => 'XML-RPC Password Post',
        'post_content'   => 'Protected content.',
        'post_status'    => 'publish',
        'post_password'  => 'secretpass',
        'post_author'    => $admin_id,
        'comment_status' => 'open',
    ]);
    $private_post_id = (int) wp_insert_post([
        'post_title'     => 'XML-RPC Private Post',
        'post_content'   => 'Private content.',
        'post_status'    => 'private',
        'post_author'    => $admin_id,
        'comment_status' => 'open',
    ]);

    $parent_page_id = (int) wp_insert_post([
        'post_title'   => 'XML-RPC Parent Page',
        'post_content' => 'Parent page body.',
        'post_status'  => 'publish',
        'post_type'    => 'page',
        'post_author'  => $admin_id,
    ]);
    $child_page_id = (int) wp_insert_post([
        'post_title'   => 'XML-RPC Child Page',
        'post_content' => "Child page intro.<!--more-->Child page extended.",
        'post_excerpt' => 'Child page excerpt.',
        'post_status'  => 'publish',
        'post_type'    => 'page',
        'post_parent'  => $parent_page_id,
        'menu_order'   => 3,
        'post_author'  => $editor_id,
    ]);
    add_post_meta($child_page_id, 'xmlrpc_page_cf', 'page_cf_val');

    $approved_comment_id = (int) wp_insert_comment([
        'comment_post_ID'      => $fx_post_id,
        'comment_author'       => 'Fixture Commenter',
        'comment_author_email' => 'commenter@example.org',
        'comment_author_url'   => 'https://example.org/commenter',
        'comment_content'      => 'An approved fixture comment.',
        'comment_approved'     => '1',
        'comment_author_IP'    => '127.0.0.1',
    ]);
    $hold_comment_id = (int) wp_insert_comment([
        'comment_post_ID'      => $fx_post_id,
        'comment_author'       => 'Pending Commenter',
        'comment_author_email' => 'pending@example.org',
        'comment_content'      => 'A pending fixture comment.',
        'comment_approved'     => '0',
        'comment_author_IP'    => '127.0.0.1',
    ]);
    $spam_comment_id = (int) wp_insert_comment([
        'comment_post_ID'      => $fx_post_id,
        'comment_author'       => 'Spam Commenter',
        'comment_author_email' => 'spam@example.org',
        'comment_content'      => 'A spam fixture comment.',
        'comment_approved'     => 'spam',
        'comment_author_IP'    => '127.0.0.1',
    ]);
    $trackback_comment_id = (int) wp_insert_comment([
        'comment_post_ID'    => $fx_post_id,
        'comment_author'     => 'Trackback Blog',
        'comment_author_url' => 'https://example.org/tb-source',
        'comment_content'    => "<strong>Trackback Source Title</strong>\n\nTrackback excerpt.",
        'comment_approved'   => '1',
        'comment_type'       => 'trackback',
        'comment_author_IP'  => '198.51.100.42',
    ]);
    $pingback_comment_id = (int) wp_insert_comment([
        'comment_post_ID'    => $fx_post_id,
        'comment_author'     => 'Existing Pingback Site',
        'comment_author_url' => home_url('/?p=' . $parent_page_id),
        'comment_content'    => '[&#8230;] Existing pingback excerpt. [&#8230;]',
        'comment_approved'   => '1',
        'comment_type'       => 'pingback',
        'comment_author_IP'  => '127.0.0.1',
    ]);
    $target_url = get_permalink($fx_post_id);
    $pb_source_post_id = (int) wp_insert_post([
        'post_title'   => 'XML-RPC Pingback Source Post',
        'post_content' => 'Linking directly to <a href="' . esc_url($target_url) . '">the XML-RPC fixture post</a> for pingback verification.',
        'post_status'  => 'publish',
        'post_type'    => 'post',
        'post_author'  => $admin_id,
    ]);
    $pb_nolink_post_id = (int) wp_insert_post([
        'post_title'   => 'XML-RPC Pingback No-Link Post',
        'post_content' => 'This post contains no anchor pointing at the target post.',
        'post_status'  => 'publish',
        'post_type'    => 'post',
        'post_author'  => $admin_id,
    ]);
    $draft_post_id = (int) wp_insert_post([
        'post_title'    => 'XML-RPC Draft Fixture Post',
        'post_content'  => 'Draft fixture post for mt.publishPost.',
        'post_status'   => 'draft',
        'post_type'     => 'post',
        'post_author'   => $admin_id,
        'post_category' => [$cat_id],
    ]);

    $upload_info = wp_get_upload_dir();
    $data['uploads'] = $upload_info['basedir'];
    $data['home'] = home_url();
    $data['media'] = [
        'unattached_id' => $unattached_att_id,
        'attached_id'   => $attached_att_id,
    ];
    $data['pingback'] = [
        'target_url'   => $target_url,
        'source_url'   => get_permalink($pb_source_post_id),
        'nolink_url'   => get_permalink($pb_nolink_post_id),
        'closed_url'   => get_permalink($closed_post_id),
        'existing_url' => home_url('/?p=' . $parent_page_id),
    ];
    $data['posts'] = [
        'post_id'             => $fx_post_id,
        'draft_post_id'       => $draft_post_id,
        'oldest_rev_id'       => $oldest_rev,
        'post_meta_id'        => $post_meta_id,
        'post_delete_meta_id' => $post_delete_meta_id,
        'closed_post_id'      => $closed_post_id,
        'password_post_id'    => $password_post_id,
        'private_post_id'     => $private_post_id,
        'parent_page_id'      => $parent_page_id,
        'child_page_id'       => $child_page_id,
    ];
    $data['comments'] = [
        'approved_id'  => $approved_comment_id,
        'hold_id'      => $hold_comment_id,
        'spam_id'      => $spam_comment_id,
        'trackback_id' => $trackback_comment_id,
        'pingback_id'  => $pingback_comment_id,
    ];
    wp_set_current_user(0);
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
