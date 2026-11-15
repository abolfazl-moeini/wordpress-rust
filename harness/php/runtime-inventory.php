<?php
// Registered surfaces supplement the lexical inventory; loaded only by WP-CLI.
$path = $args[0];
$data = json_decode(file_get_contents($path), true, 512, JSON_THROW_ON_ERROR);
$add = static function ($kind, $name, $source) use (&$data) {
    $data['symbols'][] = ['id' => $kind . ':' . $source . ':' . $name, 'kind' => $kind, 'name' => $name, 'source' => $source];
};
foreach (rest_get_server()->get_routes() as $route => $endpoints) {
    $methods = [];
    foreach ($endpoints as $endpoint) {
        if (isset($endpoint['methods'])) { $methods = array_merge($methods, array_keys(array_filter($endpoint['methods']))); }
    }
    $methods = array_unique($methods); sort($methods);
    foreach ($methods as $method) { $add('rest-route', $method . ' ' . $route, 'wp-includes/rest-api/'); }
}
require_once ABSPATH . 'wp-admin/includes/admin.php';
require_once ABSPATH . 'wp-admin/includes/ajax-actions.php';
require_once ABSPATH . WPINC . '/class-IXR.php';
require_once ABSPATH . WPINC . '/class-wp-xmlrpc-server.php';
$server = new wp_xmlrpc_server();
foreach (array_keys($server->methods) as $method) { $add('xmlrpc-method', $method, 'wp-includes/class-wp-xmlrpc-server.php'); }
foreach (get_defined_functions()['user'] as $function) {
    if (str_starts_with($function, 'wp_ajax_')) { $add('ajax-callback', $function, 'runtime'); }
}
// admin-ajax's dynamically registered action lists are source data, not guessed routes.
$source = file_get_contents(ABSPATH . 'wp-admin/admin-ajax.php');
foreach (['core_actions_get', 'core_actions_post'] as $name) {
    if (!preg_match('/\$' . $name . '\s*=\s*array\((.*?)\);/s', $source, $match)) { throw new RuntimeException('Cannot find admin-ajax action list'); }
    preg_match_all('/\'([^\']+)\'/s', $match[1], $actions);
    foreach ($actions[1] as $action) { $add('admin-ajax', strtoupper(substr($name, 13)) . ' ' . $action, 'wp-admin/admin-ajax.php'); }
}
// Explicit additional core actions outside the dynamically registered lists.
preg_match_all('/add_action\(\s*\'(wp_ajax_[^\']+)\'/s', $source, $actions);
foreach ($actions[1] as $action) { $add('admin-ajax', $action, 'wp-admin/admin-ajax.php'); }
// Validate lexical discovery against declarations actually loaded by WordPress.
// This independently catches lost class scopes, namespaces and interpolated braces.
$static_ids = array_fill_keys(array_column($data['symbols'], 'id'), true);
$checked = 0;
$check_declaration = static function ($kind, $name, $file) use (&$static_ids, &$checked) {
    if (!$file || !str_starts_with($file, ABSPATH)) { return; }
    $relative = substr($file, strlen(ABSPATH));
    if (!str_starts_with($relative, 'wp-includes/') && !str_starts_with($relative, 'wp-admin/')) { return; }
    $id = $kind . ':' . $relative . ':' . $name;
    if (!isset($static_ids[$id])) { throw new RuntimeException('Lexical inventory omitted loaded declaration: ' . $id); }
    $checked++;
};
foreach (get_defined_functions()['user'] as $name) {
    $reflection = new ReflectionFunction($name);
    $check_declaration('function', $reflection->getName(), $reflection->getFileName());
}
foreach (array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits()) as $name) {
    $reflection = new ReflectionClass($name);
    $check_declaration('class', $reflection->getName(), $reflection->getFileName());
    foreach ($reflection->getMethods() as $method) {
        if ($method->getDeclaringClass()->getName() === $reflection->getName()) {
            $method_name = $reflection->getName() . '::' . $method->getName();
            $file = $method->getFileName();
            $relative = $file && str_starts_with($file, ABSPATH) ? substr($file, strlen(ABSPATH)) : '';
            $id = 'method:' . $relative . ':' . $method_name;
            if ($relative && !isset($static_ids[$id])) {
                // Trait imports and aliases create class methods without a lexical
                // declaration in that class. Confirm the actual source location
                // against its traits before recording the expanded method.
                $traits = array_values($reflection->getTraits());
                while ($traits) {
                    $trait = array_pop($traits);
                    foreach ($trait->getMethods() as $origin) {
                        if ($file === $origin->getFileName() && $method->getStartLine() === $origin->getStartLine()) {
                            $add('method', $method_name, $relative);
                            $static_ids[$id] = true;
                        }
                    }
                    array_push($traits, ...array_values($trait->getTraits()));
                }
            }
            $check_declaration('method', $method_name, $file);
        }
    }
}
echo $checked . " loaded declarations cross-checked with reflection\n";
$unique = [];
foreach ($data['symbols'] as $symbol) { $unique[$symbol['id']] = $symbol; }
ksort($unique); $data['symbols'] = array_values($unique);
file_put_contents($path, json_encode($data, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . "\n");
echo count($data['symbols']) . " total symbols and registrations\n";
