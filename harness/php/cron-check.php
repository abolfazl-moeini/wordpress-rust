<?php
// Disposable-fixture-only wp-cron.php programs. Each program rewrites the
// cron option (and any rows its events act on) in the reference before the
// snapshot is transferred to the target.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Cron contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
$write = static function () use (&$data, $file) { file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR)); chmod($file, 0600); };
if ($mode === 'setup') {
    $data['ids'] = get_option('wprs_fixture_ids');
    $write();
    echo "cron fixtures prepared\n";
    return;
}
if ($mode === 'mirror-site-health') {
    // Target must have written _transient_health-check-site-status-result with
    // the same total test count; counts for runtime/machine-dependent tests
    // (php_version, opcode_cache, dotorg_communication, etc.) differ per
    // DEVIATIONS.md ("Site Health reports wprs runtime facts").
    $target_db = getenv('WPRS_TARGET_DB') ?: '';
    if (!preg_match('/^wprs_test(_[a-z0-9_]+)?$/D', $target_db)) {
        throw new RuntimeException('Unexpected target database name');
    }
    $shared = getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local';
    $c = json_decode(file_get_contents($shared . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
    mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
    $target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], $target_db, 3307);
    $target->set_charset('utf8mb4');
    require_once __DIR__ . '/stored-values.php';
    $name = '_transient_health-check-site-status-result';
    $ref_row = $wpdb->get_row($wpdb->prepare("SELECT option_value FROM {$wpdb->options} WHERE option_name = %s", $name), ARRAY_A);
    $stmt = $target->prepare('SELECT option_value FROM wp_options WHERE option_name = ?');
    $stmt->bind_param('s', $name);
    $stmt->execute();
    $tgt_row = $stmt->get_result()->fetch_assoc();
    if (!$ref_row || !$tgt_row) {
        $data['site_health_error'] = [
            'field' => $name, 'reference_written' => (bool) $ref_row, 'target_written' => (bool) $tgt_row,
        ];
    } else {
        $ref_counts = json_decode($ref_row['option_value'], true);
        $tgt_counts = json_decode(wprs_decode_stored($tgt_row['option_value']), true);
        $valid_counts = static function ($counts) {
            foreach (['good', 'recommended', 'critical'] as $k) {
                if (!isset($counts[$k]) || !is_int($counts[$k])) { return false; }
            }
            return true;
        };
        if (!$valid_counts($ref_counts) || !$valid_counts($tgt_counts)
            || array_sum($ref_counts) !== array_sum($tgt_counts)) {
            $data['site_health_error'] = ['field' => $name, 'reference' => $ref_counts, 'target' => $tgt_counts];
        }
    }
    if (isset($data['site_health_error'])) {
        $write();
        return;
    }
    $value = wprs_encode_stored(maybe_unserialize($ref_row['option_value']));
    $update = $target->prepare('UPDATE wp_options SET option_value = ? WHERE option_name = ?');
    $update->bind_param('ss', $value, $name);
    $update->execute();
    echo "mirrored site health status\n";
    return;
}
if ($mode !== 'before') { throw new RuntimeException('Unknown cron contract mode'); }

$ids = $data['ids'];
$program = $data['case']['program'];
$now = time();
// Keep every fixture event scheduled (so nothing on init reschedules it) but
// out of reach: twenty years later.
$crons = _get_cron_array();
$shifted = [];
foreach ($crons as $timestamp => $hooks) { $shifted[$timestamp + 631152000] = $hooks; }
$events = [];
$single = static function ($timestamp, $hook, $args = []) use (&$events) {
    $events[$timestamp][$hook][md5(serialize($args))] = ['schedule' => false, 'args' => $args];
};
$recurring = static function ($timestamp, $schedule, $interval, $hook, $args = []) use (&$events) {
    $events[$timestamp][$hook][md5(serialize($args))] = ['schedule' => $schedule, 'args' => $args, 'interval' => $interval];
};
$expired_transient = static function ($name, $age) use ($wpdb, $now) {
    $wpdb->insert($wpdb->options, ['option_name' => '_transient_timeout_' . $name, 'option_value' => (string)($now - $age), 'autoload' => 'off']);
    $wpdb->insert($wpdb->options, ['option_name' => '_transient_' . $name, 'option_value' => 'stale ' . $name, 'autoload' => 'off']);
};
$future_in_past = static function ($id, $age) use ($wpdb, $now) {
    $gmt = gmdate('Y-m-d H:i:s', $now - $age);
    $wpdb->update($wpdb->posts, ['post_date_gmt' => $gmt, 'post_date' => get_date_from_gmt($gmt)], ['ID' => $id]);
    clean_post_cache($id);
};

switch ($program) {
    case 'nothing-due':
        $single($now + 3600, 'wprs_cron_probe', ['later']);
        break;
    case 'post-fields':
    case 'post-empty-body':
    case 'publish-future-due':
        $future_in_past($ids['future'], 3600);
        $single($now - 3600, 'publish_future_post', [$ids['future']]);
        break;
    case 'publish-future-due-string-arg':
        $future_in_past($ids['future'], 120);
        $single($now - 120, 'publish_future_post', [(string)$ids['future']]);
        break;
    case 'publish-future-early':
        $single($now - 60, 'publish_future_post', [$ids['future']]);
        break;
    case 'publish-missing-post':
        $single($now - 60, 'publish_future_post', [999999999]);
        break;
    case 'publish-already-published':
        $single($now - 60, 'publish_future_post', [$ids['published']]);
        break;
    case 'publish-draft':
        $single($now - 60, 'publish_future_post', [$ids['draft']]);
        break;
    case 'transients-daily':
        $expired_transient('wprs_cron_old', 7200);
        $expired_transient('wprs_cron_older', 86400 * 3);
        $wpdb->insert($wpdb->options, ['option_name' => '_transient_timeout_wprs_cron_fresh', 'option_value' => (string)($now + 7200), 'autoload' => 'off']);
        $wpdb->insert($wpdb->options, ['option_name' => '_transient_wprs_cron_fresh', 'option_value' => 'fresh', 'autoload' => 'off']);
        $recurring($now - 100, 'daily', DAY_IN_SECONDS, 'delete_expired_transients');
        break;
    case 'recurring-overdue':
        $recurring($now - 3 * DAY_IN_SECONDS - 100, 'daily', DAY_IN_SECONDS, 'wprs_cron_probe');
        $recurring($now - 7300, 'hourly', HOUR_IN_SECONDS, 'wprs_cron_hourly', ['x' => 1]);
        $recurring($now - 1, 'weekly', WEEK_IN_SECONDS, 'wprs_cron_weekly');
        break;
    case 'recurring-due-now':
        $recurring($now, 'twicedaily', 12 * HOUR_IN_SECONDS, 'wprs_cron_probe');
        break;
    case 'unknown-schedule':
        $recurring($now - 60, 'fortnightly', 2 * WEEK_IN_SECONDS, 'wprs_cron_probe');
        break;
    case 'custom-single':
        $single($now - 30, 'wprs_cron_probe', ['a', 2, true, null, ['nested' => 'yes']]);
        break;
    case 'multiple-due':
        $single($now - 500, 'wprs_cron_first');
        $single($now - 500, 'wprs_cron_second', [7]);
        $single($now - 20, 'wprs_cron_third');
        $single($now + 900, 'wprs_cron_later');
        $expired_transient('wprs_cron_multi', 600);
        $recurring($now - 20, 'hourly', HOUR_IN_SECONDS, 'delete_expired_transients');
        break;
    case 'locked-fresh':
    case 'locked-stale':
    case 'doing-param-no-lock':
    case 'doing-param-matching':
    case 'doing-param-mismatch':
        $expired_transient('wprs_cron_lock', 600);
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'delete_expired_transients');
        if ($program === 'locked-fresh') { set_transient('doing_cron', sprintf('%.22F', microtime(true) + 30)); }
        if ($program === 'locked-stale') { set_transient('doing_cron', sprintf('%.22F', $now - 120)); }
        if ($program === 'doing-param-matching' || $program === 'doing-param-mismatch') { set_transient('doing_cron', '1700000000.5000000000000000000000'); }
        break;
    case 'scheduled-delete':
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'wp_scheduled_delete');
        break;
    case 'scheduled-delete-expired':
        $make = static function ($title, $type = 'post') {
            $id = wp_insert_post(['post_title' => $title, 'post_content' => 'Body of ' . $title, 'post_status' => 'draft', 'post_type' => $type], true);
            if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
            add_post_meta($id, 'wprs_cron_meta', 'kept until deleted');
            wp_trash_post($id);
            return $id;
        };
        $old = $make('Expired trash');
        wp_set_post_tags($old, ['wprs-cron-tag'], true);
        update_post_meta($old, '_wp_trash_meta_time', $now - 31 * DAY_IN_SECONDS);
        $old_page = $make('Expired trash page', 'page');
        update_post_meta($old_page, '_wp_trash_meta_time', $now - 40 * DAY_IN_SECONDS);
        $recent = $make('Recent trash');
        update_post_meta($recent, '_wp_trash_meta_time', $now - 29 * DAY_IN_SECONDS);
        // Stray trash meta on a live post and comment is only removed.
        add_post_meta($ids['published'], '_wp_trash_meta_status', 'publish');
        add_post_meta($ids['published'], '_wp_trash_meta_time', $now - 60 * DAY_IN_SECONDS);
        $comment = (int)$wpdb->get_var($wpdb->prepare("SELECT comment_ID FROM $wpdb->comments WHERE comment_approved = '1' AND comment_post_ID = %d ORDER BY comment_ID LIMIT 1", $ids['published']));
        add_comment_meta($comment, '_wp_trash_meta_status', '1');
        add_comment_meta($comment, '_wp_trash_meta_time', $now - 60 * DAY_IN_SECONDS);
        add_post_meta(999999990, '_wp_trash_meta_time', $now - 60 * DAY_IN_SECONDS);
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'wp_scheduled_delete');
        break;
    case 'scheduled-delete-comments':
        $add = static function ($post, $text, $approved = 1, $parent = 0) use ($now) {
            return wp_insert_comment(['comment_post_ID' => $post, 'comment_content' => $text, 'comment_approved' => $approved,
                'comment_parent' => $parent, 'comment_author' => 'Cron tester', 'comment_author_email' => 'cron@example.test',
                'comment_date' => gmdate('Y-m-d H:i:s', $now - 90 * DAY_IN_SECONDS), 'comment_date_gmt' => gmdate('Y-m-d H:i:s', $now - 90 * DAY_IN_SECONDS)]);
        };
        // A trashed comment with a live reply: the reply moves up a level and
        // the post's approved count is recomputed.
        $top = $add($ids['published'], 'Old top-level comment');
        $reply = $add($ids['published'], 'Reply that survives', 1, $top);
        add_comment_meta($top, 'wprs_cron_meta', 'gone with the comment');
        wp_trash_comment($top);
        update_comment_meta($top, '_wp_trash_meta_time', $now - 45 * DAY_IN_SECONDS);
        $recent = $add($ids['published'], 'Recently trashed');
        wp_trash_comment($recent);
        // An expired trashed post that still has comments, approved and held.
        $old = wp_insert_post(['post_title' => 'Expired trash with comments', 'post_content' => 'Body', 'post_status' => 'publish'], true);
        if (is_wp_error($old)) { throw new RuntimeException($old->get_error_message()); }
        $first = $add($old, 'Approved on doomed post');
        $add($old, 'Held on doomed post', 0);
        $add($old, 'Reply on doomed post', 1, $first);
        wp_trash_post($old);
        update_post_meta($old, '_wp_trash_meta_time', $now - 35 * DAY_IN_SECONDS);
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'wp_scheduled_delete');
        break;
    case 'recovery-keys':
        update_option('recovery_keys', [
            'expired' => ['hashed_key' => 'old-hash', 'created_at' => $now - DAY_IN_SECONDS - 100],
            'fresh' => ['hashed_key' => 'new-hash', 'created_at' => $now - 100],
            'undated' => ['hashed_key' => 'no-date'],
        ], false);
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'recovery_mode_clean_expired_keys');
        break;
    case 'recovery-keys-missing':
        delete_option('recovery_keys');
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'recovery_mode_clean_expired_keys');
        break;
    case 'privacy-exports-absent':
        $dir = wp_privacy_exports_dir();
        if (is_dir($dir)) { throw new RuntimeException('Reference has a personal data exports directory'); }
        $recurring($now - 60, 'hourly', HOUR_IN_SECONDS, 'wp_privacy_delete_old_export_files');
        break;
    case 'privacy-cleanup-requests':
        foreach ([['expired-privacy@example.test', DAY_IN_SECONDS + 60], ['fresh-privacy@example.test', 60]] as [$email, $age]) {
            $id = wp_insert_post([
                'post_type'     => 'user_request',
                'post_status'   => 'request-pending',
                'post_title'    => $email,
                'post_name'     => 'export_personal_data',
                'post_password' => 'wprs-secret-key',
            ], true);
            if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
            $modified = wp_date('Y-m-d H:i:s', $now - $age);
            $modified_gmt = gmdate('Y-m-d H:i:s', $now - $age);
            $wpdb->update($wpdb->posts, ['post_modified' => $modified, 'post_modified_gmt' => $modified_gmt], ['ID' => $id]);
            clean_post_cache($id);
        }
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'wp_privacy_personal_data_cleanup_requests');
        break;
    case 'site-health-scheduled-check':
        // A result left by an earlier suite cannot prove this event ran.
        delete_transient('health-check-site-status-result');
        $recurring($now - 60, 'weekly', WEEK_IN_SECONDS, 'wp_site_health_scheduled_check');
        break;
    case 'update-comment-type-batch':
        $cid = wp_insert_comment([
            'comment_post_ID' => $ids['published'],
            'comment_author' => 'Legacy Commenter',
            'comment_author_email' => 'legacy@example.test',
            'comment_content' => 'Comment with empty type',
            'comment_approved' => 1,
        ]);
        if (!$cid) { throw new RuntimeException('Failed to insert comment'); }
        $wpdb->update($wpdb->comments, ['comment_type' => ''], ['comment_ID' => $cid]);
        clean_comment_cache($cid);
        delete_option('update_comment_type.lock');
        delete_option('finished_updating_comment_type');
        $single($now - 60, 'wp_update_comment_type_batch');
        break;
    case 'update-comment-type-done':
        $wpdb->query("UPDATE {$wpdb->comments} SET comment_type = 'comment' WHERE comment_type = ''");
        delete_option('update_comment_type.lock');
        delete_option('finished_updating_comment_type');
        $single($now - 60, 'wp_update_comment_type_batch');
        break;
    case 'update-comment-type-locked':
        $cid = wp_insert_comment([
            'comment_post_ID' => $ids['published'],
            'comment_author' => 'Locked Commenter',
            'comment_author_email' => 'locked@example.test',
            'comment_content' => 'Comment while locked',
            'comment_approved' => 1,
        ]);
        if (!$cid) { throw new RuntimeException('Failed to insert comment'); }
        $wpdb->update($wpdb->comments, ['comment_type' => ''], ['comment_ID' => $cid]);
        clean_comment_cache($cid);
        update_option('update_comment_type.lock', $now - 60, false);
        delete_option('finished_updating_comment_type');
        $single($now - 60, 'wp_update_comment_type_batch');
        break;
    case 'split-shared-term-batch':
        $wpdb->insert($wpdb->terms, ['name' => 'Shared Cron Term', 'slug' => 'shared-cron-term', 'term_group' => 0]);
        $shared_id = (int) $wpdb->insert_id;
        if (!$shared_id) { throw new RuntimeException('Failed to insert shared term'); }
        $wpdb->insert($wpdb->term_taxonomy, ['term_id' => $shared_id, 'taxonomy' => 'category', 'description' => '', 'parent' => 0, 'count' => 0]);
        $wpdb->insert($wpdb->term_taxonomy, ['term_id' => $shared_id, 'taxonomy' => 'post_tag', 'description' => '', 'parent' => 0, 'count' => 0]);
        $wpdb->insert($wpdb->terms, ['name' => 'Child Cron Term', 'slug' => 'child-cron-term', 'term_group' => 0]);
        $child_id = (int) $wpdb->insert_id;
        if (!$child_id) { throw new RuntimeException('Failed to insert child term'); }
        $wpdb->insert($wpdb->term_taxonomy, ['term_id' => $child_id, 'taxonomy' => 'category', 'description' => '', 'parent' => $shared_id, 'count' => 0]);
        clean_term_cache([$shared_id, $child_id], 'category');
        clean_term_cache($shared_id, 'post_tag');
        delete_option('term_split.lock');
        delete_option('finished_splitting_shared_terms');
        delete_option('_split_terms');
        $single($now - 60, 'wp_split_shared_term_batch');
        break;
    case 'split-shared-term-done':
        delete_option('term_split.lock');
        delete_option('finished_splitting_shared_terms');
        delete_option('_split_terms');
        $single($now - 60, 'wp_split_shared_term_batch');
        break;
    case 'split-shared-term-locked':
        $wpdb->insert($wpdb->terms, ['name' => 'Locked Shared Term', 'slug' => 'locked-shared-term', 'term_group' => 0]);
        $shared_id = (int) $wpdb->insert_id;
        if (!$shared_id) { throw new RuntimeException('Failed to insert shared term'); }
        $wpdb->insert($wpdb->term_taxonomy, ['term_id' => $shared_id, 'taxonomy' => 'category', 'description' => '', 'parent' => 0, 'count' => 0]);
        $wpdb->insert($wpdb->term_taxonomy, ['term_id' => $shared_id, 'taxonomy' => 'post_tag', 'description' => '', 'parent' => 0, 'count' => 0]);
        clean_term_cache($shared_id, 'category');
        clean_term_cache($shared_id, 'post_tag');
        update_option('term_split.lock', $now - 60, false);
        delete_option('finished_splitting_shared_terms');
        delete_option('_split_terms');
        $single($now - 60, 'wp_split_shared_term_batch');
        break;
    case 'update-user-counts':
        update_option('user_count', '999', false);
        $recurring($now - 60, 'twicedaily', 12 * HOUR_IN_SECONDS, 'wp_update_user_counts');
        break;
    case 'do-pings-empty':
    case 'publish-future-with-default-pings':
        if ($program === 'do-pings-empty') {
            update_option('ping_sites', '');
        } else {
            if (!trim(get_option('ping_sites'))) {
                throw new RuntimeException('The default ping list must be configured');
            }
            $future_in_past($ids['future'], 45);
            $single($now - 45, 'publish_future_post', [$ids['future']]);
        }
        // A post another family left behind
        // with links in its content (media-upload's "Sized image post") would
        // make the reference fetch URLs mid-case. Only those posts lose their
        // flags; the fixture's link-free _pingme/_encloseme rows stay.
        global $wpdb;
        foreach ($wpdb->get_col("SELECT DISTINCT pm.post_id FROM {$wpdb->postmeta} pm INNER JOIN {$wpdb->posts} p ON p.ID = pm.post_id WHERE pm.meta_key IN ('_pingme', '_encloseme', '_trackbackme') AND p.post_content LIKE '%//%'") as $linked) {
            foreach (['_pingme', '_encloseme', '_trackbackme'] as $key) {
                delete_post_meta((int) $linked, $key);
            }
        }
        $single($now - 60, 'do_pings');
        break;
    case 'importer-cleanup':
        $att_id = wp_insert_post([
            'post_title' => 'Temp Import File',
            'post_type' => 'attachment',
            'post_status' => 'inherit',
            'post_mime_type' => 'text/plain',
        ], true);
        if (is_wp_error($att_id)) { throw new RuntimeException($att_id->get_error_message()); }
        $single($now - 60, 'importer_scheduled_cleanup', [$att_id]);
        break;
    case 'upgrader-cleanup-missing':
        $single($now - 60, 'upgrader_scheduled_cleanup', [999999]);
        break;
    case 'delete-temp-updater-backups':
        delete_option('core_updater.lock');
        delete_option('auto_updater.lock');
        $single($now - 60, 'wp_delete_temp_updater_backups');
        break;
    case 'delete-temp-updater-backups-locked':
        update_option('core_updater.lock', $now - 60, false);
        delete_option('auto_updater.lock');
        $single($now - 60, 'wp_delete_temp_updater_backups');
        break;
    case 'scheduler-single':
        $expired_transient('wprs_cron_sched', 900);
        $single($now - 90, 'delete_expired_transients');
        $single($now - 30, 'wprs_cron_probe', ['scheduled']);
        $single($now + 3600, 'wprs_cron_later');
        break;
    case 'auto-draft-expired':
        foreach ([['Old auto-draft', 'post', 10], ['Old page auto-draft', 'page', 8], ['New auto-draft', 'post', 6]] as [$title, $type, $days]) {
            $id = wp_insert_post(['post_title' => $title, 'post_status' => 'auto-draft', 'post_type' => $type], true);
            if (is_wp_error($id)) { throw new RuntimeException($id->get_error_message()); }
            add_post_meta($id, 'wprs_cron_meta', $title);
            $wpdb->update($wpdb->posts, ['post_date' => gmdate('Y-m-d H:i:s', $now - $days * DAY_IN_SECONDS)], ['ID' => $id]);
            clean_post_cache($id);
        }
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'wp_scheduled_auto_draft_delete');
        break;
    case 'auto-draft-delete':
        $recurring($now - 60, 'daily', DAY_IN_SECONDS, 'wp_scheduled_auto_draft_delete');
        break;
    default:
        throw new RuntimeException('Unknown cron program ' . $program);
}
foreach ($events as $timestamp => $hooks) {
    foreach ($hooks as $hook => $keyed) {
        foreach ($keyed as $key => $event) { $shifted[$timestamp][$hook][$key] = $event; }
    }
}
uksort($shifted, 'strnatcasecmp');
_set_cron_array($shifted);
