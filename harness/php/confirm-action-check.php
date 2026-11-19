<?php
// Private, disposable-fixture-only personal data request contract
// (wp-login.php?action=confirmaction). Payloads hold confirmation keys;
// never echo them.
//
// Mode before: create the program's user_request with core's own
// wp_create_user_request() and wp_generate_user_request_key() in the
// reference, then shape it for the program (an expired key, an already
// confirmed request). The driver transfers the fixture afterwards, so both
// sides validate the same stored key hash.
global $wpdb;
if (strpos($wpdb->dbname, 'wprs_reference') !== 0 || $wpdb->prefix !== 'wp_') { throw new RuntimeException('Confirm-action contract requires the disposable reference'); }
$mode = $args[0];
$file = $args[1];
$data = json_decode(file_get_contents($file), true, 512, JSON_THROW_ON_ERROR);
if ($mode === 'setup-requests') {
    // export-personal-data.php programs: the requests that exist before the
    // request (none, a pending one for the duplicate check, or one of each
    // listable status).
    $data['ids'] = [];
    foreach ($data['requests'] as [$email, $status]) {
        // 'expired': pending, last modified two days ago (the cleanup fails
        // it); 'failed': already failed.
        $create = in_array($status, ['expired', 'failed'], true) ? 'pending' : $status;
        $id = wp_create_user_request($email, $data['type'] ?? 'export_personal_data', [], $create);
        if ($status === 'expired') {
            $wpdb->update($wpdb->posts, ['post_modified' => date('Y-m-d H:i:s', strtotime(get_post_field('post_modified', $id)) - 2 * DAY_IN_SECONDS),
                'post_modified_gmt' => gmdate('Y-m-d H:i:s', time() - 2 * DAY_IN_SECONDS)], ['ID' => $id]);
            clean_post_cache($id);
        }
        if ($status === 'failed') {
            $wpdb->update($wpdb->posts, ['post_status' => 'request-failed'], ['ID' => $id]);
            clean_post_cache($id);
        }
        if (is_wp_error($id)) { throw new RuntimeException('Could not create the request'); }
        $data['ids'][] = $id;
        if ($status === 'confirmed') { update_post_meta($id, '_wp_user_request_confirmed_timestamp', time()); }
    }
    // Comments by a requester, for the comment eraser: [email, IP, approved].
    $post = (int) $wpdb->get_var("SELECT ID FROM {$wpdb->posts} WHERE post_type = 'post' AND post_status = 'publish' ORDER BY ID LIMIT 1");
    foreach ($data['comments'] ?? [] as [$email, $ip, $approved]) {
        $id = wp_insert_comment(['comment_post_ID' => $post, 'comment_content' => 'By a requester', 'comment_approved' => $approved,
            'comment_author' => 'Requester', 'comment_author_email' => $email, 'comment_author_url' => 'https://requester.example.test/',
            'comment_author_IP' => $ip, 'comment_agent' => 'Agent/1.0', 'comment_date' => '2024-02-01 09:00:00',
            'comment_date_gmt' => '2024-02-01 09:00:00']);
        if (!$id) { throw new RuntimeException('Could not add comment'); }
    }
    file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
    chmod($file, 0600);
    return;
}
if ($mode === 'prove-request') {
    // wp_send_user_request() stored wp_fast_hash() of a fresh random key in
    // the new request's post_password on each side and mailed the key. Prove
    // each key against its side's hash and that they differ, then copy the
    // reference's hash to the target.
    $c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
    mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
    $target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
    $target->set_charset('utf8mb4');
    $id = (int) $data['request_id'];
    $stored = [
        'reference' => (string) $wpdb->get_var($wpdb->prepare("SELECT post_password FROM $wpdb->posts WHERE ID = %d", $id)),
        'wprs' => (string) (($target->query("SELECT post_password FROM wp_posts WHERE ID = $id")->fetch_row() ?? [''])[0]),
    ];
    $verified = [];
    foreach (['reference', 'wprs'] as $side) {
        $verified[$side] = $stored[$side] !== '' && wp_verify_fast_hash($data['keys'][$side], $stored[$side]);
    }
    $verified['distinct'] = $data['keys']['reference'] !== $data['keys']['wprs'];
    $verified['shape'] = (bool) preg_match('/^[A-Za-z0-9]{20}$/', $data['keys']['reference'])
        && (bool) preg_match('/^[A-Za-z0-9]{20}$/', $data['keys']['wprs']);
    $data['verified'] = $verified;
    $statement = $target->prepare('UPDATE wp_posts SET post_password=? WHERE ID=?');
    $statement->bind_param('si', $stored['reference'], $id);
    $statement->execute();
    file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
    chmod($file, 0600);
    return;
}
if ($mode === 'exports-dir') {
    $data['dir'] = wp_privacy_exports_dir();
    file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
    chmod($file, 0600);
    return;
}
if ($mode === 'align-export') {
    // Each side stored its random archive name in _export_file_name; the
    // driver proved both names' shape and the archives' contents. Copy the
    // reference's name to the target.
    $c = json_decode(file_get_contents((getenv('WPRS_HARNESS_SHARED') ?: dirname(__DIR__) . '/.local') . '/credentials.json'), true, 512, JSON_THROW_ON_ERROR);
    mysqli_report(MYSQLI_REPORT_ERROR | MYSQLI_REPORT_STRICT);
    $target = new mysqli('127.0.0.1', 'wprs_test', $c['wprs_password'], getenv('WPRS_TARGET_DB') ?: 'wprs_test', 3307);
    $target->set_charset('utf8mb4');
    $id = (int) $data['request_id'];
    $stored = [
        'reference' => (string) get_post_meta($id, '_export_file_name', true),
        'wprs' => (string) (($target->query("SELECT meta_value FROM wp_postmeta WHERE post_id = $id AND meta_key = '_export_file_name'")->fetch_row() ?? [''])[0]),
    ];
    $data['verified'] = [
        'reference' => $stored['reference'] === $data['names']['reference'],
        'wprs' => $stored['wprs'] === $data['names']['wprs'],
    ];
    $statement = $target->prepare("UPDATE wp_postmeta SET meta_value=? WHERE post_id=? AND meta_key='_export_file_name'");
    $statement->bind_param('si', $stored['reference'], $id);
    $statement->execute();
    file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
    chmod($file, 0600);
    return;
}
if ($mode !== 'before') { throw new RuntimeException('Unknown confirm-action mode'); }
$program = $data['program'];
$action = str_contains($program, 'erase') ? 'remove_personal_data' : 'export_personal_data';
$id = wp_create_user_request('requester@example.test', $action, [], 'pending');
if (is_wp_error($id)) { throw new RuntimeException('Could not create the request'); }
$key = wp_generate_user_request_key($id);
if ($program === 'expired-key') {
    $wpdb->update($wpdb->posts, ['post_modified_gmt' => gmdate('Y-m-d H:i:s', time() - 2 * DAY_IN_SECONDS)], ['ID' => $id]);
}
if ($program === 'already-confirmed') {
    $wpdb->update($wpdb->posts, ['post_status' => 'request-confirmed'], ['ID' => $id]);
}
clean_post_cache($id);
$data['request_id'] = $id;
$data['key'] = $key;
file_put_contents($file, json_encode($data, JSON_THROW_ON_ERROR));
chmod($file, 0600);
