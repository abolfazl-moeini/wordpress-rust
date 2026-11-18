<?php
// Disposable-fixture-only wp-admin/comment.php moderation programs. Run after
// admin-screens-check.php setup, whose sessions use fixed tokens; nonces here
// are bound to those sessions. Payloads hold nonces; never echo them.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Comment moderation contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode === 'setup') {
    // Approving notifies the post author by mail, which the port refuses.
    update_option('comments_notify', '0');
    $data['ids'] = get_option('wprs_fixture_ids');
    $data['home'] = home_url();
    $write();
    return;
}
if ($mode !== 'before') { throw new RuntimeException('Unknown comment moderation mode'); }
$ids = $data['ids'];
$program = $data['case']['program'];
$now = time();
$add = static function ($post, $text, $approved = '1', $parent = 0) {
    $id = wp_insert_comment(['comment_post_ID' => $post, 'comment_content' => $text, 'comment_approved' => $approved,
        'comment_parent' => $parent, 'comment_author' => 'Moderated visitor', 'comment_author_email' => 'moderated@example.test',
        'comment_date' => '2024-02-01 09:00:00', 'comment_date_gmt' => '2024-02-01 09:00:00']);
    if (!$id) { throw new RuntimeException('Could not add comment'); }
    return $id;
};
$post = $ids['published'];
$target = 0;
switch ($program) {
    case 'trash-approved': case 'delete-approved': case 'unapprove-approved': case 'approve-already':
    case 'spam-approved': case 'bad-nonce': case 'referer-param': case 'referer-header': case 'referer-comment-php':
    case 'noredir-original': case 'editor-trash': case 'unknown-action':
        $target = $add($post, 'An approved comment to moderate');
        break;
    case 'approve-pending': case 'spam-pending':
        $target = $add($post, 'A held comment', '0');
        break;
    case 'untrash-approved':
        $target = $add($post, 'Trashed, was approved');
        wp_trash_comment($target);
        break;
    case 'untrash-no-meta':
        $target = $add($post, 'Trashed without stored status', 'trash');
        break;
    case 'unspam-pending':
        $target = $add($post, 'Spammed, was held', '0');
        wp_spam_comment($target);
        break;
    case 'delete-trashed-with-reply':
        $target = $add($post, 'Trashed parent');
        $add($post, 'Reply that moves up', '1', $target);
        add_comment_meta($target, 'wprs_note', 'deleted with the comment');
        wp_trash_comment($target);
        break;
    case 'delete-spam':
        $target = $add($post, 'Spam to delete', 'spam');
        break;
    case 'trashed-post':
        $trashed = wp_insert_post(['post_title' => 'Trashed with comment', 'post_status' => 'publish', 'post_content' => 'x'], true);
        $target = $add($trashed, 'On a trashed post');
        wp_trash_post($trashed);
        break;
    default:
        throw new RuntimeException('Unknown moderation program ' . $program);
}
$data['target'] = $target;
$data['post'] = $post;
// Nonces for each role's session, for this comment.
$data['nonces'] = [];
foreach (['administrator', 'editor'] as $role) {
    $user = $role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $role);
    $token = 'wprs-admin-screen-' . $role . '-token-' . str_repeat('0', 16);
    $_COOKIE[LOGGED_IN_COOKIE] = wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token);
    wp_set_current_user($user->ID);
    $data['nonces'][$role] = ['delete' => wp_create_nonce('delete-comment_' . $target), 'approve' => wp_create_nonce('approve-comment_' . $target)];
}
wp_set_current_user(0);
unset($_COOKIE[LOGGED_IN_COOKIE]);
$write();
