<?php
// A fresh PHP process is necessary: wp_check_invalid_utf8 has a static charset.
// Load the actual pinned functions without bootstrapping (which would initialize
// that static before the test). The real get_option path is short-circuited by
// its public filter; WP_SETUP_CONFIG handles a false result without needing SQL.
define('ABSPATH', $argv[1] . '/');
define('WPINC', 'wp-includes');
define('WP_SETUP_CONFIG', true);
require ABSPATH . WPINC . '/compat.php';
require ABSPATH . WPINC . '/compat-utf8.php';
require ABSPATH . WPINC . '/utf8.php';
require ABSPATH . WPINC . '/plugin.php';
require ABSPATH . WPINC . '/functions.php';
require ABSPATH . WPINC . '/formatting.php';
$program = json_decode(stream_get_contents(STDIN), true, 512, JSON_THROW_ON_ERROR);
$charset = $program['charset'];
$reads = 0;
add_filter('pre_option_blog_charset', static function () use (&$charset, &$reads) {
    ++$reads;
    return $charset;
});
$out = [];
foreach ($program['actions'] as $action) {
    if (array_key_exists('charset', $action)) {
        $charset = $action['charset'];
        continue;
    }
    if (array_key_exists('slug', $action)) {
        $result = is_utf8_charset($action['slug']);
    } else {
        $result = bin2hex(wp_check_invalid_utf8(hex2bin($action['hex']), $action['strip']));
    }
    $out[] = ['result' => $result, 'reads' => $reads];
}
echo json_encode($out, JSON_THROW_ON_ERROR);
