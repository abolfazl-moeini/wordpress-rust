<?php
// Private, disposable-fixture-only media upload contract. Payloads hold
// session cookies; never echo them or pass them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Media contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode === 'setup') {
    $ids = get_option('wprs_fixture_ids');
    $data['ids'] = ['published' => (int)$ids['published'], 'page' => (int)$ids['page']];
    $attachment = get_posts(['post_type' => 'attachment', 'post_status' => 'any', 'numberposts' => 1, 'orderby' => 'ID', 'order' => 'ASC', 'fields' => 'ids']);
    $data['ids']['attachment'] = $attachment ? (int)$attachment[0] : 0;
    $data['uploads'] = wp_get_upload_dir()['basedir'];
    $data['users'] = [];
    $logged_in = [];
    foreach (['administrator', 'author', 'subscriber'] as $role) {
        $user = get_user_by('login', 'wprs_' . $role);
        if (!$user) { throw new RuntimeException('Missing role fixture'); }
        $token = bin2hex(random_bytes(20));
        $sessions = get_user_meta($user->ID, 'session_tokens', true);
        $sessions = is_array($sessions) ? $sessions : [];
        $sessions[hash('sha256', $token)] = ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000];
        update_user_meta($user->ID, 'session_tokens', $sessions);
        $cookie = wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token);
        $logged_in[$role] = [$user->ID, $cookie];
        wp_set_current_user($user->ID);
        $_COOKIE[LOGGED_IN_COOKIE] = $cookie;
        $data['users'][$role] = ['id' => $user->ID, 'cookie' => LOGGED_IN_COOKIE . '=' . rawurlencode($cookie), 'nonce' => wp_create_nonce('wp_rest'),
            'auth' => AUTH_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie($user->ID, 2000000000, 'auth', $token)),
            'media_nonce' => wp_create_nonce('media-form'), 'bulk_media_nonce' => wp_create_nonce('bulk-media')];
    }
    wp_set_current_user(0);
    unset($_COOKIE[LOGGED_IN_COOKIE]);
    // No scheduled event may come due while the programs run: a due event
    // makes the reference spawn a background wp-cron.php request whose
    // writes land at an arbitrary moment. The pristine checkpoint restores
    // the original schedule afterwards.
    $crons = _get_cron_array();
    $shifted = [];
    $slot = 1800000000;
    foreach ($crons as $hooks) {
        $shifted[$slot++] = $hooks;
    }
    _set_cron_array($shifted);
    // A sized image attachment with fixed metadata (no files are read for
    // srcset) and a post showing it in an image block and as its featured
    // image, for the front-end image markup.
    $sized = wp_insert_attachment(['post_title' => 'Sized fixture', 'post_mime_type' => 'image/jpeg', 'post_status' => 'inherit',
                                   'post_date' => '2020-01-15 10:00:00', 'guid' => content_url('uploads/2020/01/sized.jpg')], '2020/01/sized.jpg');
    $sizes = [];
    foreach (['medium' => [300, 225], 'large' => [1024, 768], 'thumbnail' => [150, 150], 'medium_large' => [768, 576], '1536x1536' => [1536, 1152]] as $name => [$w, $h]) {
        $sizes[$name] = ['file' => "sized-{$w}x{$h}.jpg", 'width' => $w, 'height' => $h, 'mime-type' => 'image/jpeg', 'filesize' => 1000 + $w];
    }
    update_post_meta($sized, '_wp_attachment_metadata', ['width' => 1600, 'height' => 1200, 'file' => '2020/01/sized.jpg', 'filesize' => 54321, 'sizes' => $sizes,
        'image_meta' => ['aperture' => '0', 'credit' => '', 'camera' => '', 'caption' => '', 'created_timestamp' => '0', 'copyright' => '', 'focal_length' => '0', 'iso' => '0', 'shutter_speed' => '0', 'title' => '', 'orientation' => '0', 'keywords' => [], 'alt' => '']]);
    update_post_meta($sized, '_wp_attachment_image_alt', 'A sized fixture');
    $url = content_url('uploads/2020/01/');
    $blocks = "<!-- wp:image {\"id\":$sized,\"sizeSlug\":\"large\",\"linkDestination\":\"none\"} -->\n<figure class=\"wp-block-image size-large\"><img src=\"{$url}sized-1024x768.jpg\" alt=\"\" class=\"wp-image-$sized\"/></figure>\n<!-- /wp:image -->\n\n"
        . "<!-- wp:image {\"id\":$sized,\"sizeSlug\":\"medium\",\"linkDestination\":\"media\",\"align\":\"right\"} -->\n<figure class=\"wp-block-image alignright size-medium\"><a href=\"{$url}sized.jpg\"><img src=\"{$url}sized-300x225.jpg\" alt=\"\" class=\"wp-image-$sized\"/></a></figure>\n<!-- /wp:image -->\n\n"
        . "<!-- wp:image {\"id\":$sized,\"sizeSlug\":\"full\"} -->\n<figure class=\"wp-block-image size-full\"><img src=\"{$url}sized.jpg\" alt=\"Full\" class=\"wp-image-$sized\"/><figcaption class=\"wp-element-caption\">A caption</figcaption></figure>\n<!-- /wp:image -->";
    $shown = wp_insert_post(['post_title' => 'Sized image post', 'post_status' => 'publish', 'post_content' => $blocks, 'post_date' => '2020-01-16 10:00:00']);
    set_post_thumbnail($shown, $sized);
    $data['ids']['sized'] = $sized;
    // The media modal's save-attachment nonce for the sized fixture, per user.
    foreach ($logged_in as $role => [$user_id, $cookie]) {
        wp_set_current_user($user_id);
        $_COOKIE[LOGGED_IN_COOKIE] = $cookie;
        $data['users'][$role]['sized_update_nonce'] = wp_create_nonce('update-post_' . $sized);
        $data['users'][$role]['sized_delete_nonce'] = wp_create_nonce('delete-post_' . $sized);
    }
    wp_set_current_user(0);
    unset($_COOKIE[LOGGED_IN_COOKIE]);
    $data['ids']['sized_post'] = $shown;
    // Test images drawn with GD: no EXIF, IPTC or XMP segments.
    $images = [];
    foreach ([['jpeg', 120, 90], ['png', 64, 48], ['gif', 40, 30], ['webp', 100, 100], ['png', 150, 150], ['png', 800, 600], ['jpeg', 1600, 1200], ['jpeg', 3000, 2000], ['jpeg', 150, 150], ['jpeg', 300, 225], ['jpeg', 2600, 80]] as [$type, $w, $h]) {
        $image = imagecreatetruecolor($w, $h);
        for ($x = 0; $x < $w; $x += 10) {
            imagefilledrectangle($image, $x, 0, min($x + 9, $w - 1), $h - 1, imagecolorallocate($image, ($x * 7) % 256, ($x * 3) % 256, 200));
        }
        ob_start();
        ['jpeg' => 'imagejpeg', 'png' => 'imagepng', 'gif' => 'imagegif', 'webp' => 'imagewebp'][$type]($image);
        $images["{$type}-{$w}x{$h}"] = base64_encode(ob_get_clean());
    }
    $data['images'] = $images;
    // Edited-image backups are located relative to metadata's file, even
    // when the current attached file is in a different upload directory.
    $edited = wp_insert_attachment([
        'post_title' => 'Edited-image cleanup fixture',
        'post_mime_type' => 'image/jpeg',
        'post_status' => 'inherit',
        'post_date' => '2020-02-15 10:00:00',
        'guid' => content_url('uploads/2020/02/edited.jpg'),
    ], '2020/02/edited.jpg');
    update_post_meta($edited, '_wp_attachment_metadata', [
        'file' => '2020/01/edited.jpg', 'width' => 120, 'height' => 90, 'sizes' => [],
    ]);
    update_post_meta($edited, '_wp_attachment_backup_sizes', [
        'full-orig' => ['file' => 'edited-original.jpg', 'width' => 120, 'height' => 90],
        'thumbnail-orig' => ['file' => 'edited-missing.jpg', 'width' => 60, 'height' => 45],
    ]);
    $data['ids']['edited_backup'] = $edited;
    // The ID the first attachment a program uploads receives (each program
    // starts from the same checkpoint, which keeps AUTO_INCREMENT), and its
    // post.php nonces per user, for programs that edit their own upload.
    $wpdb->query('ANALYZE TABLE ' . $wpdb->posts);
    $next = (int) $wpdb->get_var($wpdb->prepare('SELECT AUTO_INCREMENT FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE() AND TABLE_NAME=%s', $wpdb->posts));
    $data['ids']['next_upload'] = $next;
    foreach ($logged_in as $role => [$user_id, $cookie]) {
        wp_set_current_user($user_id);
        $_COOKIE[LOGGED_IN_COOKIE] = $cookie;
        $data['users'][$role]['next_update_nonce'] = wp_create_nonce('update-post_' . $next);
    }
    wp_set_current_user(0);
    unset($_COOKIE[LOGGED_IN_COOKIE]);
    $write();
    echo "media fixtures prepared\n";
    return;
}
if ($mode === 'theme-options') {
    $logos = [];
    foreach (['site_logo', 'custom_logo'] as $name) {
        $logos[$name] = wp_insert_attachment([
            'post_title' => $name . ' deletion fixture',
            'post_mime_type' => 'image/png',
            'post_status' => 'inherit',
            'post_date' => '2020-02-15 10:00:00',
            'guid' => content_url("uploads/2020/02/{$name}.png"),
        ]);
    }
    // The site logo overrides the custom logo ID during deletion. The header
    // URL is normalised, while the background URL is compared as stored.
    $logo_url = wp_get_attachment_url($logos['site_logo']);
    $mods = array_merge(get_theme_mods(), [
        'custom_logo' => $logos['custom_logo'],
        'header_text' => false,
        'header_image' => '  ' . set_url_scheme($logo_url, 'https') . '  ',
        'header_image_data' => ['attachment_id' => $logos['custom_logo']],
        'background_image' => $logo_url,
        'background_image_thumb' => $logo_url,
    ]);
    update_option('theme_mods_' . get_stylesheet(), $mods);
    update_option('site_logo', $logos['site_logo']);
    $data['ids'] += $logos;
    $write();
    return;
}
if ($mode === 'attachment-comments') {
    $attachment = wp_insert_attachment([
        'post_title' => 'Attachment with comments',
        'post_mime_type' => 'image/png',
        'post_status' => 'inherit',
        'post_date' => '2020-02-15 10:00:00',
        'guid' => content_url('uploads/2020/02/commented.png'),
        'comment_status' => 'open',
    ], false, $data['ids']['published'], true);
    if (is_wp_error($attachment)) {
        throw new RuntimeException($attachment->get_error_message());
    }
    $comment = [
        'comment_post_ID' => $attachment,
        'comment_content' => 'Attachment comment',
        'comment_date' => '2020-02-15 10:00:00',
        'comment_approved' => '1',
    ];
    $parent = wp_insert_comment($comment);
    $child = wp_insert_comment(array_merge($comment, [
        'comment_parent' => $parent,
        'comment_approved' => '0',
    ]));
    $survivor = wp_insert_comment(array_merge($comment, [
        'comment_post_ID' => $data['ids']['published'],
        'comment_parent' => $child,
    ]));
    if (!$parent || !$child || !$survivor) {
        throw new RuntimeException('Attachment comment fixture failed');
    }
    update_comment_meta($parent, 'media_deletion_fixture', 'parent meta');
    update_comment_meta($child, 'media_deletion_fixture', 'child meta');
    update_comment_meta($survivor, 'media_deletion_fixture', 'surviving meta');
    $data['ids'] += ['commented_attachment' => $attachment, 'attachment_comment' => $parent,
        'attachment_reply' => $child, 'external_reply' => $survivor];
    $write();
    return;
}
if ($mode === 'attachment-menu-items') {
    $attachment = wp_insert_attachment([
        'post_title' => 'Attachment linked from a menu',
        'post_mime_type' => 'image/png',
        'post_status' => 'inherit',
        'post_date' => '2020-02-15 10:00:00',
        'guid' => content_url('uploads/2020/02/menu-attachment.png'),
    ], false, $data['ids']['published'], true);
    $menu = wp_create_nav_menu('Media deletion fixture');
    if (is_wp_error($attachment) || is_wp_error($menu)) {
        throw new RuntimeException('Attachment menu fixture failed');
    }
    $linked = [
        'menu-item-type' => 'post_type',
        'menu-item-object' => 'attachment',
        'menu-item-object-id' => $attachment,
        'menu-item-status' => 'publish',
    ];
    $published = wp_update_nav_menu_item($menu, 0, $linked);
    $draft = wp_update_nav_menu_item($menu, 0, array_replace($linked, ['menu-item-status' => 'draft']));
    $custom = wp_update_nav_menu_item($menu, 0, [
        'menu-item-type' => 'custom',
        'menu-item-title' => 'Custom link to the attachment',
        'menu-item-url' => wp_get_attachment_url($attachment),
        'menu-item-status' => 'publish',
    ]);
    foreach ([$published, $draft, $custom] as $item) {
        if (is_wp_error($item) || !$item) {
            throw new RuntimeException('Attachment menu item fixture failed');
        }
    }
    // Even with the same stored object ID, the custom link must survive.
    update_post_meta($custom, '_menu_item_object_id', $attachment);
    $cat = wp_insert_term('Media category fixture', 'category');
    $tag = wp_insert_term('Media tag fixture', 'post_tag');
    if (is_wp_error($cat) || is_wp_error($tag)) {
        throw new RuntimeException('Attachment term fixture failed');
    }
    wp_set_object_terms($attachment, [(int)$cat['term_id']], 'category');
    wp_set_object_terms($attachment, [(int)$tag['term_id']], 'post_tag');
    wp_set_object_terms($data['ids']['published'], [(int)$cat['term_id']], 'category', true);
    $wpdb->update($wpdb->term_taxonomy, ['count' => 5], ['term_taxonomy_id' => (int)$cat['term_taxonomy_id']]);
    $wpdb->update($wpdb->term_taxonomy, ['count' => 3], ['term_taxonomy_id' => (int)$tag['term_taxonomy_id']]);
    clean_term_cache([(int)$cat['term_id']], 'category');
    clean_term_cache([(int)$tag['term_id']], 'post_tag');
    $data['ids'] += ['menu_attachment' => $attachment, 'attachment_menu' => $menu,
        'published_attachment_link' => $published, 'draft_attachment_link' => $draft,
        'custom_attachment_link' => $custom,
        'attachment_category' => (int)$cat['term_id'], 'attachment_tag' => (int)$tag['term_id']];
    $write();
    return;
}
throw new RuntimeException('Unknown media contract mode');
