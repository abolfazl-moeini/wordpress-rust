<?php
// WP_Date_Query oracle. Loads generated rows into connection-local
// temporary tables that shadow posts/comments/users, then for each case runs
// `new WP_Date_Query( $date_query, $column )->get_sql()`, the IDs that SQL
// selects, the `doing_it_wrong_run` notices, and (for post cases) a WP_Query
// given the same `date_query`. Compared with `wprs date-query-check`.
global $wpdb;
$input = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$wpdb->suppress_errors(true);
foreach ($input['setup'] as $statement) {
    $wpdb->query(str_replace('{prefix}', $wpdb->prefix, $statement));
    if ($wpdb->last_error) {
        fwrite(STDERR, 'setup failed: ' . $wpdb->last_error . "\n");
        exit(1);
    }
}
$notices = [];
add_action('doing_it_wrong_run', function ($function, $message, $version) use (&$notices) {
    $notices[] = [$function, $message, $version];
}, 10, 3);
$out = [];
foreach ($input['cases'] as $case) {
    $notices = [];
    if (getenv('WPRS_PROBE_TRACE')) { fwrite(STDERR, $case['id'] . "\n"); }
    wp_cache_flush();
    $options = $case['options'] ?? [];
    foreach ($options as $name => $value) {
        add_filter("pre_option_$name", fn() => $value);
    }
    $column = $case['column'] ?? 'post_date';
    $row = ['id' => $case['id']];
    try {
        $query = new WP_Date_Query($case['date_query'], $column);
        $sql = $query->get_sql();
        $tables = ['comment_date' => ['comments', 'comment_ID'], 'user_registered' => ['users', 'ID']];
        [$table, $id] = $tables[$column] ?? ['posts', 'ID'];
        $wpdb->last_error = '';
        $ids = $wpdb->get_col("SELECT $id FROM {$wpdb->prefix}$table WHERE 1=1 $sql ORDER BY $id");
        $row['ids'] = $wpdb->last_error ? 'database error' : $ids;
        $row['sql'] = $wpdb->remove_placeholder_escape($sql);
    } catch (Throwable $error) {
        $row['error'] = 'php: ' . get_class($error);
    }
    if (!empty($case['wp_query'])) {
        try {
            $wpdb->last_error = '';
            $q = new WP_Query(['date_query' => $case['date_query'], 'posts_per_page' => -1,
                'ignore_sticky_posts' => true, 'no_found_rows' => true]);
            if ($wpdb->last_error) {
                $row['query_error'] = 'database error';
            } else {
                $row['request'] = $q->request === null ? null : $wpdb->remove_placeholder_escape($q->request);
                $row['posts'] = array_map(fn($post) => (int) $post->ID, $q->posts);
            }
        } catch (Throwable $error) {
            $row['query_error'] = 'php: ' . get_class($error);
        }
    }
    $row['notices'] = $notices;
    foreach ($options as $name => $value) {
        remove_all_filters("pre_option_$name");
    }
    $out[] = $row;
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_INVALID_UTF8_SUBSTITUTE);
