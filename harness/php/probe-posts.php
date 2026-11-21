<?php
// Probe-only rows for harness/dynamic_blocks_check.py: `insert <json>` adds
// fixed-ID posts ({id: [type, status, password, content, meta?]}, meta as
// {key: value}) straight into this
// instance's reference posts table (no save filters run); `delete <json>`
// removes them and resets AUTO_INCREMENT to MAX(ID) + 1.
global $wpdb;
$rows = json_decode($args[1], true, 512, JSON_THROW_ON_ERROR);
foreach ($rows as $id => $row) {
    [$type, $status, $password, $content] = $row;
    if ('insert' === $args[0]) {
        $wpdb->insert($wpdb->posts, ['ID' => $id, 'post_author' => 1, 'post_date' => '2024-01-01 00:00:00',
            'post_date_gmt' => '2024-01-01 00:00:00', 'post_modified' => '2024-01-01 00:00:00',
            'post_modified_gmt' => '2024-01-01 00:00:00', 'post_content' => $content,
            'post_title' => $row[6] ?? "Probe $id", 'post_parent' => (int) ($row[5] ?? 0),
            'post_excerpt' => '', 'post_status' => $status, 'post_password' => $password, 'post_name' => "probe-$id",
            'to_ping' => '', 'pinged' => '', 'post_content_filtered' => '', 'post_type' => $type]);
        foreach ($row[4] ?? [] as $key => $value) {
            add_post_meta($id, $key, $value);
        }
    } else {
        $wpdb->delete($wpdb->posts, ['ID' => $id]);
        $wpdb->delete($wpdb->postmeta, ['post_id' => $id]);
    }
}
if ('delete' === $args[0]) {
    $wpdb->query("ALTER TABLE {$wpdb->posts} AUTO_INCREMENT = 1");
    $wpdb->query("ALTER TABLE {$wpdb->postmeta} AUTO_INCREMENT = 1");
}
echo count($rows), " probe rows: {$args[0]}\n";
