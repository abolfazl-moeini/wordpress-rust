<?php
require_once __DIR__ . '/golden-output.php';
require_once ABSPATH . 'wp-includes/SimplePie/autoloader.php';

function wprs_exercise_base_cache(SimplePie\Cache\Base $cache, $data, string $path): array {
    $before = $cache->load();
    $saved = $cache->save($data);
    $loaded = $cache->load();
    $bytes = (string) file_get_contents($path);
    touch($path, 1700000000);
    clearstatcache(true, $path);
    $mtime = $cache->mtime();
    $touched = $cache->touch();
    clearstatcache(true, $path);
    $updated = $cache->mtime() > $mtime;
    $removed = $cache->unlink();
    return [
        'before' => $before,
        'saved' => $saved,
        'loaded' => bin2hex(serialize($loaded)),
        'bytes' => bin2hex($bytes),
        'mtime' => $mtime,
        'touched' => $touched,
        'updated' => $updated,
        'removed' => $removed,
        'after' => $cache->load(),
        'missing_mtime' => $cache->mtime(),
    ];
}

$document = json_decode(file_get_contents($args[0]), true, 512, JSON_THROW_ON_ERROR);
$cases = $document['cases'];
foreach ($cases as &$case) {
    $input = $case['input'];
    $data = ['title' => $input['title'], 'binary' => "\0\xff"];
    if ($input['feed']) {
        $feed = new SimplePie\SimplePie();
        $feed->data = $data;
        $data = $feed;
    }
    $dir = sys_get_temp_dir() . '/wprs-simplepie-cache-' . bin2hex(random_bytes(12));
    if (!mkdir($dir, 0700)) {
        throw new RuntimeException('Could not create fixture directory');
    }
    $path = "$dir/item.{$input['type']}";
    try {
        $case['expected'] = wprs_exercise_base_cache(
            new SimplePie\Cache\File($dir, 'item', $input['type']),
            $data,
            $path
        );
    } finally {
        if (file_exists($path)) {
            unlink($path);
        }
        rmdir($dir);
    }
}
unset($case);
wprs_write_golden($args[1], [
    'reference_version' => get_bloginfo('version'),
    'reference' => 'wp-includes/SimplePie/src/Cache/Base.php::' . $document['function'],
    'function' => $document['function'],
    'cases' => $cases,
]);
