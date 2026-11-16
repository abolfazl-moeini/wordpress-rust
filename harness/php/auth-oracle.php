<?php
// Loaded only by WP-CLI against the disposable native reference site.
// Emits JSON lines of {request, expected} for wprs auth-check. Salts and
// session tokens never appear in the output; only derived HMAC values do.
$out = [];
$now = time();
$emit = static function (array $request, $expected) use (&$out, $now): void {
    $request['now'] = $now;
    $out[] = ['request' => $request, 'expected' => $expected];
};
$datas = ['', 'a', 'wprs|1|2', "caf\u{e9} \u{1F600}", str_repeat('x', 300), "nul\0byte"];
foreach (['auth', 'secure_auth', 'logged_in', 'nonce'] as $scheme) {
    foreach ($datas as $data) {
        $emit(['op' => 'hash', 'scheme' => $scheme, 'data' => $data], wp_hash($data, $scheme));
    }
}
$actions = [-1, 'wp_rest', 'log-out', 'update-post_5', '', "caf\u{e9}"];
$tokens = ['', 'abcdef0123456789', "t\u{e9}k"];
foreach ([0, 1] as $uid) {
    wp_set_current_user($uid);
    foreach ($actions as $action) {
        foreach ($tokens as $token) {
            // wp_get_session_token() reads the logged-in cookie.
            $_COOKIE[LOGGED_IN_COOKIE] = $token === '' ? '' : "u|1|{$token}|h";
            $nonce = wp_create_nonce($action);
            $emit(['op' => 'nonce', 'action' => $action, 'uid' => $uid, 'token' => $token], $nonce);
            $emit(['op' => 'verify', 'action' => $action, 'uid' => $uid, 'token' => $token, 'nonce' => $nonce], wp_verify_nonce($nonce, $action));
            $emit(['op' => 'verify', 'action' => $action, 'uid' => $uid, 'token' => $token, 'nonce' => 'ffffffffff'], wp_verify_nonce('ffffffffff', $action));
        }
    }
}
unset($_COOKIE[LOGGED_IN_COOKIE]);
wp_set_current_user(0);
foreach (get_users(['number' => 3, 'orderby' => 'ID']) as $user) {
    foreach (['auth', 'secure_auth', 'logged_in'] as $scheme) {
        foreach ([1, 2000000000] as $expiration) {
            $token = 'tok' . $user->ID . $scheme . $expiration;
            $emit(['op' => 'cookie', 'uid' => $user->ID, 'login' => $user->user_login, 'pass' => $user->user_pass,
                   'expiration' => $expiration, 'scheme' => $scheme, 'token' => $token],
                  wp_generate_auth_cookie($user->ID, $expiration, $scheme, $token));
        }
    }
}
$emit(['op' => 'names', 'siteurl' => get_option('siteurl')], LOGGED_IN_COOKIE);
if (time() !== $now && (int) ceil(time() / 43200) !== (int) ceil($now / 43200)) {
    fwrite(STDERR, "nonce tick changed during oracle generation\n");
    exit(1);
}
foreach ($out as $line) {
    echo wp_json_encode($line, JSON_UNESCAPED_SLASHES), "\n";
}
