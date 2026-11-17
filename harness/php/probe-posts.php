<?php
// Probe-only rows for harness/dynamic_blocks_check.py: `insert <json>` adds
// fixed-ID posts ({id: [type, status, password, content]}) straight into this
// instance's reference posts table (no save filters run); `delete <json>`
// removes them and resets AUTO_INCREMENT to MAX(ID) + 1.
global $wpdb;
$rows = json_decode($args[1], true, 512, JSON_THROW_ON_ERROR);
foreach ($rows as $id => [$type, $status, $password, $content]) {
    if ('insert' === $args[0]) {
        $wpdb->insert($wpdb->posts, ['ID' => $id, 'post_author' => 1, 'post_date' => '2024-01-01 00:00:00',
            'post_date_gmt' => '2024-01-01 00:00:00', 'post_modified' => '2024-01-01 00:00:00',
            'post_modified_gmt' => '2024-01-01 00:00:00', 'post_content' => $content, 'post_title' => "Probe $id",
            'post_excerpt' => '', 'post_status' => $status, 'post_password' => $password, 'post_name' => "probe-$id",
            'to_ping' => '', 'pinged' => '', 'post_content_filtered' => '', 'post_type' => $type]);
    } else {
        $wpdb->delete($wpdb->posts, ['ID' => $id]);
    }
}
if ('delete' === $args[0]) {
    $wpdb->query("ALTER TABLE {$wpdb->posts} AUTO_INCREMENT = 1");
}
echo count($rows), " probe rows: {$args[0]}\n";
