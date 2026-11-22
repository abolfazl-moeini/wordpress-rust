<?php
// Harness-only state for media_blocks_check: gives two fixture attachments a
// file and image metadata, and published posts featured images, so the cover
// and media-text featured-image branches render. The suite restores its
// checkpoint afterwards.
$args = $GLOBALS['args'] ?? [];
$attachments = get_posts(['post_type' => 'attachment', 'post_status' => 'any', 'numberposts' => -1,
    'meta_key' => '_wprs_cap_fixture', 'orderby' => 'ID', 'order' => 'ASC']);
$by_slug = [];
foreach ($attachments as $attachment) {
    $by_slug[get_post_meta($attachment->ID, '_wprs_cap_fixture', true)] = $attachment->ID;
}
$sizes = function ($name) {
    return [
        'thumbnail' => ['file' => "$name-150x150.png", 'width' => 150, 'height' => 150, 'mime-type' => 'image/png', 'filesize' => 100],
        'medium' => ['file' => "$name-300x200.png", 'width' => 300, 'height' => 200, 'mime-type' => 'image/png', 'filesize' => 200],
        'large' => ['file' => "$name-1024x683.png", 'width' => 1024, 'height' => 683, 'mime-type' => 'image/png', 'filesize' => 300],
    ];
};
foreach (['att-unattached' => 'Cover <b>alt</b> text ', 'att-private' => ''] as $slug => $alt) {
    $id = $by_slug[$slug];
    update_post_meta($id, '_wp_attached_file', "2024/02/$slug.png");
    update_post_meta($id, '_wp_attachment_metadata', [
        'width' => 1200, 'height' => 800, 'file' => "2024/02/$slug.png", 'filesize' => 400,
        'sizes' => $sizes($slug), 'image_meta' => [],
    ]);
    if ($alt !== '') {
        update_post_meta($id, '_wp_attachment_image_alt', $alt);
    }
}
update_post_meta(5, '_thumbnail_id', $by_slug['att-unattached']);
update_post_meta(6, '_thumbnail_id', $by_slug['att-private']);
update_post_meta(12, '_thumbnail_id', 999999999);
// Dynamic galleries (core/attached-media): two image attachments of post 16
// with files, distinct dates and titles (date and title order differ) and a
// caption with markup.
foreach (['att-private-parent' => 'Gallery <i>alt</i>', 'att-trash-parent' => ''] as $slug => $alt) {
    $id = $by_slug[$slug];
    update_post_meta($id, '_wp_attached_file', "2024/03/$slug.png");
    update_post_meta($id, '_wp_attachment_metadata', [
        'width' => 1200, 'height' => 800, 'file' => "2024/03/$slug.png", 'filesize' => 400,
        'sizes' => $sizes($slug), 'image_meta' => [],
    ]);
    if ($alt !== '') {
        update_post_meta($id, '_wp_attachment_image_alt', $alt);
    }
}
wp_update_post(['ID' => $by_slug['att-trash-parent'], 'post_parent' => 16, 'post_title' => 'Alpha attached',
    'post_excerpt' => 'Caption <em>one</em><script>x</script>', 'post_date' => '2000-01-01 00:00:00',
    'post_date_gmt' => '2000-01-01 00:00:00']);
