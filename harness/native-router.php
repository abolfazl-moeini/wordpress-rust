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
// Everything else reaches index.php as WordPress's rewrite rules send it on
// a production server: PHP_SELF and SCRIPT_NAME name index.php and there is
// no PATH_INFO. The built-in server would otherwise report the request path
// as PATH_INFO (decoded) and PHP_SELF, which WP::parse_request reads.
// Requests for /index.php/... keep the PATH_INFO a server gives them.
if (!str_starts_with($path, '/index.php/')) {
    $_SERVER['PHP_SELF'] = $_SERVER['SCRIPT_NAME'] = '/index.php';
    $_SERVER['SCRIPT_FILENAME'] = $root . '/index.php';
    unset($_SERVER['PATH_INFO'], $_SERVER['ORIG_PATH_INFO']);
}
require $root . '/index.php';
