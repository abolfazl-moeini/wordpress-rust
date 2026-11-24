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
    // Off for the programs below; the *-notify programs turn it on.
    update_option('comments_notify', '0');
    $data['ids'] = get_option('wprs_fixture_ids');
    $data['home'] = home_url();
    $write();
    return;
}
if ($mode === 'screens') {
    // One comment in each list-table view, with distinct dates so the
    // comment_date_gmt order has no ties.
    global $wpdb;
    // Several fixture comments share one comment_date_gmt, and MySQL orders
    // such ties by plan, which differs between the PHP-written and the
    // transferred table. Separate them by a second per ID so both servers
    // see one order.
    $wpdb->query("UPDATE {$wpdb->comments} SET comment_date = comment_date - INTERVAL comment_ID SECOND, comment_date_gmt = comment_date_gmt - INTERVAL comment_ID SECOND");
    clean_comment_cache($wpdb->get_col("SELECT comment_ID FROM {$wpdb->comments}"));
    $post = $data['ids']['published'];
    $screen = static function ($text, $approved, $date, $extra = []) use ($post) {
        $id = wp_insert_comment(array_merge(['comment_post_ID' => $post, 'comment_content' => $text, 'comment_approved' => $approved,
            'comment_author' => 'Listed visitor', 'comment_author_email' => 'listed@example.test',
            'comment_date' => $date, 'comment_date_gmt' => $date], $extra));
        if (!$id) { throw new RuntimeException('Could not add comment'); }
        return $id;
    };
    $screen('Held, from an address', '0', '2024-03-01 09:00:00', ['comment_author_IP' => '192.0.2.10']);
    $screen('Spam inserted directly', 'spam', '2024-03-02 09:00:00', ['comment_author_IP' => '2001:db8::7']);
    wp_spam_comment($screen('Approved, then spammed', '1', '2024-03-03 09:00:00'));
    wp_trash_comment($screen('Held, then trashed', '0', '2024-03-04 09:00:00'));
    wp_trash_comment($screen('Approved, then trashed', '1', '2024-03-05 09:00:00', ['comment_author_IP' => '198.51.100.4']));
    $screen('Written by the administrator', '1', '2024-03-06 09:00:00', ['user_id' => 1, 'comment_author' => 'admin']);
    // Rows other roles see differently: a post the author owns, a
    // password-protected post and a private post.
    $author = get_user_by('login', 'wprs_author');
    $own = wp_insert_post(['post_title' => 'Written by the author', 'post_status' => 'publish', 'post_content' => 'x',
        'post_author' => $author->ID], true);
    if (is_wp_error($own)) { throw new RuntimeException('Could not add the author post'); }
    $mine = static function ($postId, $text, $approved, $date) {
        $id = wp_insert_comment(['comment_post_ID' => $postId, 'comment_content' => $text, 'comment_approved' => $approved,
            'comment_author' => 'Listed visitor', 'comment_author_email' => 'listed@example.test',
            'comment_date' => $date, 'comment_date_gmt' => $date, 'comment_author_IP' => '203.0.113.9']);
        if (!$id) { throw new RuntimeException('Could not add comment'); }
    };
    $mine($own, 'On the author post', '1', '2024-03-07 09:00:00');
    $mine($own, 'Held on the author post', '0', '2024-03-08 09:00:00');
    $mine($data['ids']['password'], 'On the password post', '1', '2024-03-09 09:00:00');
    $private = wp_insert_post(['post_title' => 'Private one', 'post_status' => 'private', 'post_content' => 'x'], true);
    if (is_wp_error($private)) { throw new RuntimeException('Could not add the private post'); }
    $mine($private, 'On the private post', '1', '2024-03-10 09:00:00');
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
    case 'referer-param-backslash': case 'bad-nonce-referer-backslash':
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
    case 'bulk-approve': case 'bulk-spam-held':
        $data['targets'] = [$add($post, 'Held one', '0'), $add($post, 'Held two', '0')];
        break;
    case 'bulk-unapprove': case 'bulk-spam': case 'bulk-trash': case 'bulk-editor-trash':
    case 'bulk-bad-nonce': case 'bulk-unknown-action': case 'bulk-no-ids': case 'bulk-paged':
        $data['targets'] = [$add($post, 'Approved one'), $add($post, 'Approved two')];
        break;
    case 'bulk-delete':
        $trashed = $add($post, 'Trashed to delete');
        wp_trash_comment($trashed);
        $data['targets'] = [$trashed, $add($post, 'Spam to delete', 'spam'), $add($post, 'Approved, trashed by delete')];
        break;
    case 'bulk-undo-unspam':
        $one = $add($post, 'Spammed one'); wp_spam_comment($one);
        $two = $add($post, 'Spammed two', '0'); wp_spam_comment($two);
        $data['targets'] = [$one, $two];
        break;
    case 'bulk-undo-untrash':
        $one = $add($post, 'Trashed one'); wp_trash_comment($one);
        $two = $add($post, 'Trashed two', '0'); wp_trash_comment($two);
        $data['targets'] = [$one, $two];
        break;
    case 'bulk-empty-trash': case 'bulk-empty-spam':
        $one = $add($post, 'Old trash'); wp_trash_comment($one);
        $two = $add($post, 'Old spam', 'spam');
        $data['targets'] = [$one, $two];
        break;
    case 'bulk-no-action':
        $data['targets'] = [];
        break;
    // Post author notification mail (comments_notify on): a post written by
    // the author, approved by the administrator, mails the author; approving
    // on the administrator's own post mails nobody.
    case 'approve-notify': case 'approve-notify-pingback': case 'approve-notify-trackback':
    case 'unapprove-notify': case 'approve-own-post-notify': case 'bulk-approve-notify':
        update_option('comments_notify', '1');
        $author = get_user_by('login', 'wprs_author');
        $own = $program === 'approve-own-post-notify' ? $post : wp_insert_post(['post_title' => 'Notified author post',
            'post_status' => 'publish', 'post_content' => 'x', 'post_author' => $author->ID,
            'post_date' => '2024-02-01 08:00:00', 'post_date_gmt' => '2024-02-01 08:00:00'], true);
        if (is_wp_error($own)) { throw new RuntimeException('Could not add the notified post'); }
        if ($program === 'bulk-approve-notify') {
            $data['targets'] = [$add($own, 'Held for bulk approval one', '0'), $add($own, 'Held for bulk approval two', '0')];
        } elseif ($program === 'approve-notify-pingback' || $program === 'approve-notify-trackback') {
            $type = $program === 'approve-notify-pingback' ? 'pingback' : 'trackback';
            $target = wp_insert_comment(['comment_post_ID' => $own, 'comment_content' => '[...] Excerpt for ' . $type . ' [...]',
                'comment_approved' => '0', 'comment_type' => $type, 'comment_author' => 'Referring Site',
                'comment_author_email' => '', 'comment_author_url' => 'https://referring.example/post',
                'comment_author_IP' => '198.51.100.7',
                'comment_date' => '2024-02-01 09:00:00', 'comment_date_gmt' => '2024-02-01 09:00:00']);
            if (!$target) { throw new RuntimeException('Could not add ' . $type); }
        } else {
            $target = $add($own, $program === 'unapprove-notify' ? 'Approved, to unapprove' : 'Held, to approve',
                $program === 'unapprove-notify' ? '1' : '0');
        }
        break;
    case 'confirm-approve-pending': case 'confirm-mac-trashed':
        $target = $add($post, 'Held, to confirm', '0');
        if ($program === 'confirm-mac-trashed') { wp_trash_comment($target); }
        break;
    case 'confirm-trash-approved': case 'confirm-same': case 'confirm-denied': case 'moderate-denied':
        $target = $add($post, 'Approved, to confirm');
        break;
    case 'confirm-dt-spam-reply':
        $parent = $add($post, 'The parent comment');
        $target = wp_insert_comment(['comment_post_ID' => $post, 'comment_content' => "A reply with a link\n\nSecond paragraph",
            'comment_approved' => '1', 'comment_parent' => $parent, 'comment_author' => "Visitor's site",
            'comment_author_email' => 'site@example.test', 'comment_author_url' => 'https://example.test/visitor',
            'comment_date' => '2024-02-01 15:30:00', 'comment_date_gmt' => '2024-02-01 15:30:00']);
        break;
    case 'confirm-cdc-spam':
        $target = wp_insert_comment(['comment_post_ID' => $post, 'comment_content' => 'Spam, no email', 'comment_approved' => 'spam',
            'comment_author' => 'Spammer', 'comment_date' => '2024-02-01 09:00:00', 'comment_date_gmt' => '2024-02-01 09:00:00']);
        break;
    case 'confirm-missing': case 'moderate-missing':
        $target = 999999;
        break;
    default:
        throw new RuntimeException('Unknown moderation program ' . $program);
}
$data['target'] = $target;
$data['post'] = $post;
// Nonces for each role's session, for this comment.
$data['nonces'] = [];
foreach (['administrator', 'editor', 'author'] as $role) {
    $user = $role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $role);
    $token = 'wprs-admin-screen-' . $role . '-token-' . str_repeat('0', 16);
    $_COOKIE[LOGGED_IN_COOKIE] = wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token);
    wp_set_current_user($user->ID);
    $data['nonces'][$role] = ['delete' => wp_create_nonce('delete-comment_' . $target), 'approve' => wp_create_nonce('approve-comment_' . $target),
        'bulk' => wp_create_nonce('bulk-comments')];
}
wp_set_current_user(0);
unset($_COOKIE[LOGGED_IN_COOKIE]);
$write();
