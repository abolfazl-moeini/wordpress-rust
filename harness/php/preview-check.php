<?php
// Private, disposable-fixture-only post preview contract. Payloads hold
// session cookies and nonces; never echo them or pass them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Preview contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode !== 'setup') { throw new RuntimeException('Unknown preview contract mode'); }
require_once ABSPATH . 'wp-admin/includes/post.php';
$ids = get_option('wprs_fixture_ids');
$data['ids'] = $ids;
// Autosaves by the administrator for the published post and the draft.
wp_set_current_user(1);
foreach (['published', 'draft'] as $kind) {
    $result = wp_create_post_autosave(['post_ID' => $ids[$kind], 'post_title' => 'Autosaved ' . $kind . ' title', 'post_content' => '<!-- wp:paragraph --><p>Autosaved ' . $kind . ' body &amp; more.</p><!-- /wp:paragraph -->', 'post_excerpt' => 'Autosaved excerpt']);
    if (is_wp_error($result)) { throw new RuntimeException('Autosave fixture failed'); }
}
// Published post with footnotes and an autosave carrying updated footnotes meta.
$fn_id = wp_insert_post([
    'post_title' => 'Footnoted published',
    'post_content' => '<!-- wp:paragraph --><p>Published<sup data-fn="fn-1" class="fn"><a href="#fn-1" id="fn-1-link">1</a></sup></p><!-- /wp:paragraph --><!-- wp:footnotes /-->',
    'post_status' => 'publish',
    'post_author' => 1,
], true);
if (is_wp_error($fn_id)) { throw new RuntimeException('Footnotes fixture failed'); }
update_post_meta($fn_id, 'footnotes', wp_slash('[{"content":"Published note","id":"fn-1"}]'));
$fn_as = wp_create_post_autosave([
    'post_ID' => $fn_id,
    'post_title' => 'Footnoted autosaved',
    'post_content' => '<!-- wp:paragraph --><p>Autosaved<sup data-fn="fn-2" class="fn"><a href="#fn-2" id="fn-2-link">1</a></sup></p><!-- /wp:paragraph --><!-- wp:footnotes /-->',
]);
if (is_wp_error($fn_as)) { throw new RuntimeException('Footnotes autosave fixture failed'); }
update_metadata('post', $fn_as, 'footnotes', wp_slash('[{"content":"Autosaved note","id":"fn-2"}]'));
$ids['footnotes'] = $fn_id;
$data['ids'] = $ids;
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
    foreach ($ids as $kind => $id) { $nonces[$kind] = wp_create_nonce('post_preview_' . $id); }
    $data['users'][$role] = ['cookie' => LOGGED_IN_COOKIE . '=' . rawurlencode($cookie), 'nonces' => $nonces];
}
wp_set_current_user(0);
unset($_COOKIE[LOGGED_IN_COOKIE]);
$nonces = [];
foreach ($ids as $kind => $id) { $nonces[$kind] = wp_create_nonce('post_preview_' . $id); }
$data['users']['anonymous'] = ['cookie' => '', 'nonces' => $nonces];
$write();
echo "preview fixtures prepared\n";
