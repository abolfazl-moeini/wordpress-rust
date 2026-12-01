<?php
// Audit an existing HTML golden without a database. Write only to the supplied
// scratch directory. The trace records entry into named pinned HTML methods.
$root = dirname(__DIR__, 2);
$fixtures = [
    'WP_HTML_Tag_Processor::next_token' => 'golden.php',
    'WP_HTML_Tag_Processor::set_modifiable_text' => 'html-processor-golden.php',
    'WP_HTML_Processor::next_token' => 'html-processor-golden.php',
    'WP_HTML_Processor::is_special' => 'html-processor-golden.php',
    'WP_HTML_Doctype_Info::from_doctype_token' => 'html-processor-golden.php',
];
$function = $argv[1] ?? '';
$work = isset($argv[2]) ? realpath($argv[2]) : false;
if (!isset($fixtures[$function]) || !$work || !is_dir($work)) {
    fwrite(STDERR, "Usage: php audit-html-methods.php <HTML golden name> <existing scratch directory>\n");
    exit(2);
}
$fixture = $fixtures[$function];
$golden = "$root/harness/golden/$function.json";
$output_file = "$work/$function.out.json";

$pin = "$root/reference/wordpress/";
define('ABSPATH', $pin);
define('WPINC', 'wp-includes');
define('WP_DEBUG', false);
require ABSPATH . WPINC . '/version.php';
function get_bloginfo($field) {
    if ($field !== 'version') { throw new LogicException('Unexpected option read'); }
    return $GLOBALS['wp_version'];
}
require ABSPATH . WPINC . '/compat.php';
require ABSPATH . WPINC . '/compat-utf8.php';
require ABSPATH . WPINC . '/load.php';
require ABSPATH . WPINC . '/plugin.php';
require ABSPATH . WPINC . '/functions.php';
require ABSPATH . WPINC . '/class-wp-token-map.php';
require ABSPATH . WPINC . '/utf8.php';
require ABSPATH . WPINC . '/formatting.php';
require ABSPATH . WPINC . '/kses.php';
require ABSPATH . WPINC . '/l10n.php';
require ABSPATH . WPINC . '/pomo/translations.php';

function wprs_trace_methods(string $source): string {
    $tokens = token_get_all($source, TOKEN_PARSE);
    $patch = [];
    foreach ($tokens as $i => $t) {
        if (!is_array($t) || $t[0] !== T_FUNCTION) { continue; }
        $j = $i + 1;
        while ($tokens[$j] !== '(' &&
            (!is_array($tokens[$j]) || $tokens[$j][0] !== T_STRING)) { ++$j; }
        if ($tokens[$j] === '(') { continue; } // Anonymous closure.
        while ($tokens[++$j] !== '(') {}
        $depth = 1;
        while ($depth > 0) {
            $next = $tokens[++$j];
            if ($next === '(') { ++$depth; }
            if ($next === ')') { --$depth; }
        }
        while ($tokens[++$j] !== '{' && $tokens[$j] !== ';') {}
        if ($tokens[$j] === '{') { $patch[$j] = true; }
    }
    $copy = '';
    foreach ($tokens as $i => $t) {
        $copy .= is_array($t) ? $t[1] : $t;
        if (isset($patch[$i])) { $copy .= ' $GLOBALS["wprs_calls"][__METHOD__] = true; '; }
    }
    return $copy;
}

preg_match_all("~'/html-api/([^']+)'~", file_get_contents($pin . 'wp-settings.php'), $files);
foreach ($files[1] as $file) {
    $source = $pin . "wp-includes/html-api/$file";
    if (!str_starts_with($file, 'class-')) {
        require $source;
        continue;
    }
    $copy = "$work/$file";
    file_put_contents($copy, wprs_trace_methods(file_get_contents($source)));
    require $copy;
}
$GLOBALS['wprs_calls'] = [];
$args = [$golden, $output_file];
require "$root/harness/php/$fixture";
if (hash_file('sha256', $golden) !== hash_file('sha256', $output_file)) {
    fwrite(STDERR, "Instrumented PHP changed the golden output. Discard this trace.\n");
    exit(1);
}
$called = array_keys($GLOBALS['wprs_calls']);
sort($called);
file_put_contents("$work/$function.called.json", json_encode($called));
