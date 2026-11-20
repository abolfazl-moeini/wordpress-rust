<?php
// Harness-only setup for authenticated wp-admin screen comparisons.
// Invoke with WP-CLI eval-file on the disposable reference database, then
// transfer the fixture so both sides start from identical rows.
//
// It gives each role user a persisted far-future session and writes the
// matching `auth`-scheme cookie (the wp-admin cookie, ADMIN_COOKIE_PATH) to a
// private payload. It also records the state a long-running site has after
// its own scheduled work, so that a GET of an admin screen performs no
// writes and contacts no remote service on the reference (SPEC §6.21: the
// reference must not call wordpress.org; wprs removes those checks):
//   - fresh update_core/update_plugins/update_themes site transients with
//     nothing to update, so the admin_init _maybe_update_* callbacks return;
//   - browse-happy and serve-happy answers saying no upgrade is needed;
//   - the events admin.php and its admin_init callbacks schedule when missing.
global $wpdb;
$mode = $args[0];
$path = $args[1];
// Fixture families name their role users differently (wprs_editor, unit_editor).
$prefix = $args[2] ?? 'wprs_';
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') {
    throw new RuntimeException('Admin screen setup requires the disposable reference database');
}
if ($mode === 'hierarchy') {
    // Second phase, after the first comparison: nested and orphaned pages
    // (more than one list page of them), an edit lock held by the
    // administrator, an expired lock and a featured image.
    $at = '2024-03-01 10:00:00';
    $page = function ($title, $parent, $order, $status = 'publish') use ($at) {
        $id = wp_insert_post(['post_type' => 'page', 'post_title' => $title, 'post_status' => $status, 'post_parent' => $parent,
            'menu_order' => $order, 'post_author' => 1, 'post_date' => $at, 'post_date_gmt' => $at], true);
        if (is_wp_error($id)) {
            throw new RuntimeException('Could not create hierarchy page');
        }
        return $id;
    };
    $trashed = $page('Harness wprs-trashed-parent', 0, 0);
    wp_trash_post($trashed);
    $page('Harness wprs-orphan', $trashed, 0);
    $first = 0;
    for ($i = 1; $i <= 22; $i++) {
        $id = $page(sprintf('Harness wprs-child-%02d', $i), 12, $i);
        $first = $first ?: $id;
    }
    $page('Harness wprs-grandchild', $first, 0);
    update_post_meta(6, '_edit_lock', '2000000000:1');
    update_post_meta(7, '_edit_lock', '1000:3');
    update_post_meta(5, '_thumbnail_id', 28);
    return;
}
if ($mode !== 'setup') {
    throw new RuntimeException('Unknown admin screen check mode');
}
$roles = ['administrator', 'editor', 'author', 'contributor', 'subscriber'];
$out = ['users' => []];
foreach ($roles as $role) {
    $user = $role === 'administrator' ? get_user_by('id', 1) : get_user_by('login', $prefix . $role);
    if (!$user || !in_array($role, $user->roles, true)) {
        throw new RuntimeException('Missing fixture user for ' . $role);
    }
    $token = 'wprs-admin-screen-' . $role . '-token-' . str_repeat('0', 16);
    $sessions = get_user_meta($user->ID, 'session_tokens', true);
    if (!is_array($sessions)) {
        $sessions = [];
    }
    $sessions[hash('sha256', $token)] = ['expiration' => 2000000000, 'ip' => '127.0.0.1', 'ua' => 'wprs-harness', 'login' => 1700000000];
    update_user_meta($user->ID, 'session_tokens', $sessions);
    $auth = wp_generate_auth_cookie($user->ID, 2000000000, 'auth', $token);
    $logged_in = wp_generate_auth_cookie($user->ID, 2000000000, 'logged_in', $token);
    $cookie = AUTH_COOKIE . '=' . rawurlencode($auth) . '; ' . LOGGED_IN_COOKIE . '=' . rawurlencode($logged_in)
        // wp_user_settings(): an unchanged settings cookie sets no new cookie.
        . '; wp-settings-' . $user->ID . '=' . rawurlencode((string)get_user_option('user-settings', $user->ID));
    $out['users'][$role] = ['id' => $user->ID, 'cookie' => $cookie];
    // Form nonces for the settings form posts, bound to this session.
    $_COOKIE[LOGGED_IN_COOKIE] = $logged_in;
    wp_set_current_user($user->ID);
    $out['users'][$role]['nonces'] = ['general-options' => wp_create_nonce('general-options')];
    $out['users'][$role]['nonces']['reading-options'] = wp_create_nonce('reading-options');
    $out['users'][$role]['nonces']['update-permalink'] = wp_create_nonce('update-permalink');
    $out['users'][$role]['nonces']['dismiss-new-admin-email'] = wp_create_nonce('dismiss-' . get_current_blog_id() . '-new_admin_email');
    wp_set_current_user(0);
    unset($_COOKIE[LOGGED_IN_COOKIE]);
    // The dashboard's Quick Draft keeps one auto-draft per author; a user who
    // has opened the dashboard before already has it. The contributor has
    // not, so its first dashboard request creates one on each side and the
    // final database comparison covers that write.
    if ($role !== 'contributor' && user_can($user, 'edit_posts') && !get_user_option('dashboard_quick_press_last_post_id', $user->ID)) {
        require_once ABSPATH . 'wp-admin/includes/post.php';
        wp_set_current_user($user->ID);
        $draft = get_default_post_to_edit('post', true);
        update_user_option($user->ID, 'dashboard_quick_press_last_post_id', (int)$draft->ID);
        wp_set_current_user(0);
    }
}
$now = time();
$core = new stdClass();
$core->updates = [];
$core->version_checked = wp_get_wp_version();
$core->last_checked = $now;
$core->translations = [];
set_site_transient('update_core', $core);
foreach (['update_plugins', 'update_themes'] as $name) {
    $current = new stdClass();
    $current->last_checked = $now;
    $current->checked = [];
    $current->response = [];
    $current->translations = [];
    $current->no_update = [];
    set_site_transient($name, $current);
}
$no_upgrade = ['platform' => '', 'name' => '', 'version' => '', 'current_version' => '', 'upgrade' => false, 'insecure' => false, 'update_url' => '', 'img_src' => '', 'img_src_ssl' => ''];
set_site_transient('browser_' . md5('wprs-harness-admin'), $no_upgrade, WEEK_IN_SECONDS);
set_site_transient('php_check_' . md5(PHP_VERSION), ['recommended_version' => '8.3', 'minimum_version' => '7.2.24', 'is_supported' => true, 'is_secure' => true, 'is_acceptable' => true, 'is_lower_than_future_minimum' => false], WEEK_IN_SECONDS);
foreach (['wp_scheduled_delete' => 'daily', 'delete_expired_transients' => 'daily', 'wp_update_user_counts' => 'twicedaily', 'wp_scheduled_auto_draft_delete' => 'daily'] as $hook => $recurrence) {
    if (!wp_next_scheduled($hook)) {
        wp_schedule_event(1800000000, $recurrence, $hook);
    }
}
// admin_init's one-off batch events while their completion flags are unset.
foreach (['finished_splitting_shared_terms' => 'wp_split_shared_term_batch', 'finished_updating_comment_type' => 'wp_update_comment_type_batch'] as $flag => $hook) {
    if (!get_option($flag) && !wp_next_scheduled($hook)) {
        wp_schedule_single_event(1800000000, $hook);
    }
}
$out['options'] = ['admin_email' => get_option('admin_email'), 'siteurl' => get_option('siteurl'), 'home' => get_option('home')];
$file = fopen($path, 'x');
if (!$file || !chmod($path, 0600)) {
    throw new RuntimeException('Could not create private admin screen payload');
}
fwrite($file, json_encode($out, JSON_THROW_ON_ERROR));
fclose($file);
