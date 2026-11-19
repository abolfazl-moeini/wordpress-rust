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
