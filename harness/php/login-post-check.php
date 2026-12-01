<?php
// Private, disposable-fixture-only login contract. Payloads may contain cookies
// and passwords; never echo them or pass them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Login contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode === 'setup') {
    $data['users'] = [];
    foreach (['administrator', 'editor', 'subscriber', 'privacy_admin'] as $role) {
        $user = $role === 'privacy_admin' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $role);
        if (!$user) { throw new RuntimeException('Missing role fixture'); }
        $id = $user->ID;
        $wpdb->update($wpdb->users, ['user_pass' => wp_hash_password($data['password']), 'user_activation_key' => 'login-contract-pending'], ['ID' => $id]);
        update_user_meta($id, 'session_tokens', [
            str_repeat('a', 64) => ['expiration' => time() + DAY_IN_SECONDS, 'ip' => '192.0.2.1', 'ua' => 'retained-session', 'login' => time() - 30],
            str_repeat('b', 64) => ['expiration' => time() - DAY_IN_SECONDS],
            str_repeat('c', 64) => time() + DAY_IN_SECONDS,
        ]);
        $data['users'][$role] = ['id' => $id, 'login' => $user->user_login, 'email' => $user->user_email];
    }
    // Auth cookies of a session that no longer exists, for login POSTs made
    // while a browser still holds cookies (the logged-in-* programs).
    $editor = $data['users']['editor']['id'];
    $data['stale_cookie'] = AUTH_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie($editor, time() + DAY_IN_SECONDS, 'auth', str_repeat('d', 43)))
        . '; ' . LOGGED_IN_COOKIE . '=' . rawurlencode(wp_generate_auth_cookie($editor, time() + DAY_IN_SECONDS, 'logged_in', str_repeat('d', 43)));
    $write();
    echo "login fixtures prepared\n";
    return;
}
$id = (int)$data['case']['id'];
if (!in_array($id, array_column($data['users'], 'id'), true)) { throw new RuntimeException('Unknown login fixture user'); }
if ($mode === 'before') {
    $wpdb->update($wpdb->users, ['user_activation_key' => 'login-contract-pending'], ['ID' => $id]);
    update_option('admin_email_lifespan', empty($data['case']['confirm_email']) ? time() + DAY_IN_SECONDS : 1);
    $data['before'] = [];
    foreach ((array)get_user_meta($id, 'session_tokens', true) as $key => $session) {
        if (is_int($session)) { $session = ['expiration' => $session]; }
        if ($session['expiration'] >= time()) { $data['before'][$key] = $session; }
    }
    $write();
    return;
}
require_once __DIR__ . '/stored-values.php';
$c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
$target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
$target->set_charset('utf8mb4');
$user = get_userdata($id);
$problem = static function ($message) { throw new RuntimeException('Login contract: ' . $message); };
$read_target = static function () use ($target, $id) {
    $rows = $target->query("SELECT meta_value FROM wp_usermeta WHERE user_id=$id AND meta_key='session_tokens' ORDER BY umeta_id")->fetch_all();
    if (count($rows) !== 1) { throw new RuntimeException('Login contract: session meta multiplicity'); }
    return wprs_decode_stored($rows[0][0]);
};
if ($mode === 'validate') {
    $data['nonce'] = [];
    $new_tokens = [];
    foreach (['reference', 'wprs'] as $side) {
        $sessions = $side === 'reference' ? get_user_meta($id, 'session_tokens', true) : $read_target();
        $raw = $data['responses'][$side];
        $cookies = [];
        foreach ($raw['headers'] as [$name, $value]) {
            if (strtolower($name) !== 'set-cookie') { continue; }
            $parts = explode('; ', $value);
            [$name, $value] = explode('=', array_shift($parts), 2);
            $attrs = [];
            foreach ($parts as $part) {
                $pair = explode('=', $part, 2);
                $attrs[strtolower($pair[0])] = $pair[1] ?? true;
            }
            if (rawurlencode(rawurldecode($value)) !== $value) { $problem('cookie value encoding'); }
            $cookies[] = [$name, rawurldecode($value), $attrs];
        }
        $site = get_option('siteurl');
        $expected = [[TEST_COOKIE, COOKIEPATH], [AUTH_COOKIE, PLUGINS_COOKIE_PATH], [AUTH_COOKIE, ADMIN_COOKIE_PATH], [LOGGED_IN_COOKIE, COOKIEPATH]];
        if (COOKIEPATH !== SITECOOKIEPATH) { $expected[] = [LOGGED_IN_COOKIE, SITECOOKIEPATH]; }
        if (count($cookies) !== count($expected)) { $problem('cookie count'); }
        $token = null;
        $expiration = null;
        $logged = null;
        foreach ($expected as $i => [$name, $path]) {
            [$actual_name, $value, $attrs] = $cookies[$i];
            if ($actual_name !== $name || ($attrs['path'] ?? '') !== $path || ($attrs['httponly'] ?? false) !== true || (isset($attrs['secure']) || isset($attrs['domain']))) { $problem('cookie name/path/flags'); }
            if ($i === 0) {
                if ($value !== 'WP Cookie check' || count($attrs) !== 2) { $problem('test cookie'); }
                continue;
            }
            $pieces = explode('|', $value);
            if (count($pieces) !== 4 || $pieces[0] !== $user->user_login || !ctype_digit($pieces[1]) || !preg_match('/^[A-Za-z0-9]{43}$/D', $pieces[2])) { $problem('cookie payload'); }
            $scheme = $name === AUTH_COOKIE ? 'auth' : 'logged_in';
            if (!hash_equals(wp_generate_auth_cookie($id, (int)$pieces[1], $scheme, $pieces[2]), $value)) { $problem('cookie signature'); }
            if ($token !== null && ($token !== $pieces[2] || $expiration !== (int)$pieces[1])) { $problem('cookie session binding'); }
            $token = $pieces[2];
            $expiration = (int)$pieces[1];
            $duration = (!empty($data['case']['remember']) ? 14 : 2) * DAY_IN_SECONDS;
            if ($expiration < $data['start'] + $duration - 1 || $expiration > $data['end'] + $duration + 1) { $problem('signed expiration'); }
            if (!empty($data['case']['remember'])) {
                if (count($attrs) !== 4 || strtotime($attrs['expires']) !== $expiration + 12 * HOUR_IN_SECONDS || abs((int)$attrs['max-age'] - ($expiration + 12 * HOUR_IN_SECONDS - time())) > 10) { $problem('persistent cookie expiration'); }
            } elseif (count($attrs) !== 2) { $problem('session cookie expiration'); }
            if ($name === LOGGED_IN_COOKIE) { $logged = $value; }
        }
        $verifier = hash('sha256', $token);
        if (!is_array($sessions) || !isset($sessions[$verifier])) { $problem('stored verifier missing'); }
        $new = $sessions[$verifier];
        if (array_keys($new) !== ['expiration', 'ip', 'ua', 'login'] || $new['expiration'] !== $expiration || $new['ip'] !== '127.0.0.1' || $new['ua'] !== 'wprs-differential/0.1' || $new['login'] < $data['start'] - 1 || $new['login'] > $data['end'] + 1) { $problem('session information'); }
        if (str_contains(json_encode($sessions), $token)) { $problem('raw token persisted'); }
        unset($sessions[$verifier]);
        if ($sessions !== $data['before']) { $problem('existing session preservation/pruning'); }
        $new_tokens[] = $token;
        wp_set_current_user($id);
        $_COOKIE[LOGGED_IN_COOKIE] = $logged;
        $data['nonce'][$side] = wp_create_nonce('wp_rest');
        $data['logout_nonce'][$side] = wp_create_nonce('log-out');
    }
    if ($new_tokens[0] === $new_tokens[1]) { $problem('tokens are not independently random'); }
    $write();
    echo "cookie signatures and session state verified\n";
    return;
}
if ($mode === 'logged-out') {
    // wp_logout destroyed exactly the new session on each side.
    wp_cache_delete($id, 'user_meta');
    foreach (['reference' => get_user_meta($id, 'session_tokens', true), 'wprs' => $read_target()] as $side => $sessions) {
        if ($sessions !== $data['before']) { $problem('logout session destruction (' . $side . ')'); }
    }
    return;
}
if ($mode === 'canonicalize') {
    // Called only after validation and actual REST cookie replay. Align the
    // proven random session fields so the shared full-database comparison can
    // check every remaining row/column/index without blanket session masks.
    $sessions = get_user_meta($id, 'session_tokens', true);
    $statement = $target->prepare("UPDATE wp_usermeta SET meta_value=? WHERE user_id=? AND meta_key='session_tokens'");
    $encoded = wprs_encode_stored($sessions);
    $statement->bind_param('si', $encoded, $id);
    $statement->execute();
    return;
}
throw new RuntimeException('Unknown login contract mode');
