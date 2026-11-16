<?php
// Test oracle only. Never included in the Rust product.
$path = rawurldecode(parse_url($_SERVER['REQUEST_URI'], PHP_URL_PATH));
$root = realpath($_SERVER['DOCUMENT_ROOT']);
$file = realpath($root . $path);
if ($file !== false && str_starts_with($file, $root . DIRECTORY_SEPARATOR) && is_file($file)) {
    return false;
}
// Directory requests ending in a slash use the directory's index.php, as a
// web server's DirectoryIndex does (e.g. /wp-admin/).
if ($file !== false && str_ends_with($path, '/') && str_starts_with($file, $root . DIRECTORY_SEPARATOR)
    && is_dir($file) && is_file($file . '/index.php')) {
    return false;
}
require $root . '/index.php';
