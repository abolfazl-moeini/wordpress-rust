<?php
// link-template.php URL builder oracle, compared with `wprs link-template-check`.
// The harness stores the permalink structure before each run so that the
// rewrite and taxonomy registrations see it at boot. Missing posts and terms give false.
$programs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$out = [];
foreach ($programs as $program) {
    $results = [];
    foreach ($program['calls'] as $c) {
        $id = $c['id'] ?? 0;
        switch ($c['fn']) {
            case 'get_permalink':
            case 'get_the_permalink':
            case 'get_page_link':
            case '_get_page_link':
            case 'get_attachment_link':
            case 'get_post_comments_feed_link':
                $fn = $c['fn'];
                // The Rust side models an absent post as false (get_post() null).
                $r = get_post($id) ? $fn($id) : false;
                break;
            case 'get_year_link':
                $r = get_year_link($c['year']);
                break;
            case 'get_month_link':
                $r = get_month_link($c['year'], $c['month']);
                break;
            case 'get_day_link':
                $r = get_day_link($c['year'], $c['month'], $c['day']);
                break;
            case 'get_feed_link':
                $r = get_feed_link($c['feed']);
                break;
            case 'get_search_link':
                $r = get_search_link($c['query']);
                break;
            case 'get_search_feed_link':
                $r = get_search_feed_link($c['query']);
                break;
            case 'get_author_feed_link':
                $r = get_author_feed_link($id);
                break;
            case 'get_term_feed_link':
                $r = get_term_feed_link($id, $c['taxonomy']);
                break;
            case 'user_trailingslashit':
                $r = user_trailingslashit($c['url'], $c['type']);
                break;
            default:
                $r = ['error' => 'unknown fn'];
        }
        $results[] = $r;
    }
    $out[] = $results;
}
echo wp_json_encode($out);
