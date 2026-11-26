<?php
require_once __DIR__ . '/golden-output.php';
// Test oracle only. Runs the pinned TinyMCE script registration and printing helpers, each case in
// a fresh PHP process (class statics, SCRIPT_DEBUG).
$inputs = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$function = $inputs['function'];
$output = [];
foreach ($inputs['cases'] as $case) {
    $in = $case['input'];
    $script = tempnam(sys_get_temp_dir(), 'wprs-tc');
    $define = !empty($in['debug']) ? 'define("SCRIPT_DEBUG", true);' : '';
    file_put_contents($script, '<?php
' . $define . '
define("WP_USE_THEMES", false);
require $argv[1] . "wp-load.php";
require $argv[2];
$input = json_decode($argv[4], true);
echo "\n@@" . json_encode(tc_run($argv[3], $input)) . "@@\n";
');
    $cmd = escapeshellarg(PHP_BINARY) . ' ' . escapeshellarg($script) . ' ' . escapeshellarg(ABSPATH) . ' '
        . escapeshellarg(__DIR__ . '/tinymce-case.php') . ' ' . escapeshellarg($function) . ' ' . escapeshellarg(json_encode($in));
    $raw = shell_exec($cmd . ' 2>/dev/null');
    unlink($script);
    if (!preg_match('/@@(.*)@@/s', (string) $raw, $m)) { throw new Exception('case child failed: ' . substr((string) $raw, 0, 300)); }
    $output[] = ['id' => $case['id'], 'input' => $in, 'expected' => json_decode($m[1], true, 512, JSON_THROW_ON_ERROR)];
}
$sources = [
    'wp_register_tinymce_scripts' => 'wp-includes/script-loader.php',
    'wp_register_development_scripts' => 'wp-includes/script-loader.php',
    'wp_tinymce_inline_scripts' => 'wp-includes/script-loader.php',
];
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'function' => $function,
    'reference' => ($sources[$function] ?? 'wp-includes/class-wp-editor.php') . '::' . $function,
    'cases' => $output,
]);
echo count($output) . " {$function} cases written\n";
