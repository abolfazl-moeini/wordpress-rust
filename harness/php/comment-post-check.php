<?php
// Private, disposable-fixture-only comment submission contract. Payloads hold
// session cookies; never echo them or pass them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Comment contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode === 'setup') {
    // Notification email needs wp_mail, which the port refuses explicitly;
    // the compared programs run with both notifications off.
    update_option('comments_notify', '0');
    update_option('moderation_notify', '0');
    $ids = get_option('wprs_fixture_ids');
    $data['ids'] = $ids;
    $data['hash'] = COOKIEHASH;
    $comments = get_comments(['post_id' => $ids['published'], 'meta_key' => 'wprs_fixture', 'number' => 0, 'status' => 'all', 'orderby' => 'comment_ID', 'order' => 'ASC']);
    $data['comments'] = array_map(static fn($c) => (int)$c->comment_ID, $comments);
    $data['users'] = [];
    foreach (['administrator', 'editor', 'author', 'subscriber'] as $role) {
        $user = get_user_by('login', 'wprs_' . $role);
        if (!$user) { throw new RuntimeException('Missing role fixture'); }
        $token = bin2hex(random_bytes(20));
        $sessions = get_user_meta($user->ID, 'session_tokens', true);
        $sessions = is_array($sessions) ? $sessions : [];
        $sessions[hash('sha256', $token)] = ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000];
        update_user_meta($user->ID, 'session_tokens', $sessions);
        $cookie = wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token);
        wp_set_current_user($user->ID);
        $_COOKIE[LOGGED_IN_COOKIE] = $cookie;
        $nonces = [];
        foreach ($ids as $kind => $id) { $nonces[$kind] = wp_create_nonce('unfiltered-html-comment_' . $id); }
        $data['users'][$role] = ['id' => $user->ID, 'cookie' => LOGGED_IN_COOKIE . '=' . rawurlencode($cookie), 'nonces' => $nonces];
    }
    wp_set_current_user(0);
    unset($_COOKIE[LOGGED_IN_COOKIE]);
    $write();
    echo "comment fixtures prepared\n";
    return;
}
if ($mode === 'before') {
    foreach ($data['case']['options'] as $name => $value) { update_option($name, $value); }
    return;
}
throw new RuntimeException('Unknown comment contract mode');
