<?php
// Private, disposable-fixture-only block editor REST contract. Adds the state
// the post and site editors read when they open (autosaves, revisions, the
// active theme's user global styles post) and role sessions with wp_rest
// nonces. Payloads hold session cookies and nonces; never echo them or pass
// them on the command line.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Editor contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode !== 'setup') { throw new RuntimeException('Unknown editor contract mode'); }
// docs/DEVIATIONS.md: the reference never loads Pattern Directory patterns.
if (apply_filters('should_load_remote_block_patterns', true)) { throw new RuntimeException('Remote block patterns are enabled in the reference; run ./harness/native start'); }
require_once ABSPATH . 'wp-admin/includes/post.php';
$ids = get_option('wprs_fixture_ids');
$users = [];
foreach (['administrator', 'editor', 'author', 'contributor', 'subscriber'] as $role) {
    // The administrator is user 1, as in the admin screen sessions.
    $user = $role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', 'wprs_' . $role);
    if (!$user) { throw new RuntimeException('Missing role fixture'); }
    $users[$role] = $user->ID;
}
// A revision of the published post, made by an ordinary update.
wp_set_current_user($users['administrator']);
$updated = wp_update_post(['ID' => $ids['published'], 'post_content' => "<!-- wp:paragraph -->\n<p>Revised body &amp; more.</p>\n<!-- /wp:paragraph -->", 'post_excerpt' => 'Revised excerpt'], true);
if (is_wp_error($updated)) { throw new RuntimeException('Revision fixture failed'); }
// Autosaves: the administrator's for the published post, the draft and the
// page; the editor's for the published post.
foreach (['published', 'draft', 'page'] as $kind) {
    $result = wp_create_post_autosave(['post_ID' => $ids[$kind], 'post_title' => 'Autosaved ' . $kind . ' title', 'post_content' => '<!-- wp:paragraph --><p>Autosaved ' . $kind . ' body &amp; more.</p><!-- /wp:paragraph -->', 'post_excerpt' => 'Autosaved excerpt']);
    if (is_wp_error($result)) { throw new RuntimeException('Autosave fixture failed'); }
}
wp_set_current_user($users['editor']);
$result = wp_create_post_autosave(['post_ID' => $ids['published'], 'post_title' => 'Editor autosave', 'post_content' => 'Editor autosaved body.']);
if (is_wp_error($result)) { throw new RuntimeException('Autosave fixture failed'); }
// The active theme's user global styles post (as the editors create it).
wp_set_current_user($users['administrator']);
$data['global_styles'] = WP_Theme_JSON_Resolver::get_user_global_styles_post_id();
$data['ids'] = $ids;
$data['revisions'] = array_map('intval', array_keys(wp_get_post_revisions($ids['published'], ['check_enabled' => false])));
$data['users'] = [];
foreach ($users as $role => $id) {
    $token = bin2hex(random_bytes(20));
    $sessions = get_user_meta($id, 'session_tokens', true);
    $sessions = is_array($sessions) ? $sessions : [];
    $sessions[hash('sha256', $token)] = ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000];
    update_user_meta($id, 'session_tokens', $sessions);
    $cookie = wp_generate_auth_cookie($id, 2000000000, 'logged_in', $token);
    wp_set_current_user($id);
    $_COOKIE[LOGGED_IN_COOKIE] = $cookie;
    $data['users'][$role] = ['id' => $id, 'cookie' => LOGGED_IN_COOKIE . '=' . rawurlencode($cookie), 'nonce' => wp_create_nonce('wp_rest')];
}
wp_set_current_user(0);
unset($_COOKIE[LOGGED_IN_COOKIE]);
$data['users']['anonymous'] = ['id' => 0, 'cookie' => '', 'nonce' => ''];
$write();
echo "editor fixtures prepared\n";
