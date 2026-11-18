<?php
// Loaded only by WP-CLI against the disposable native reference site.
// Dumps the default script module registrations (wp_default_script_modules()
// over wp-includes/assets/script-modules-packages.php) in registration
// order, with the site URL in sources replaced by {{site_url}}. Committed as
// wp-includes/wprs-scripts/data/script-modules.json; the block editor screen
// cases re-verify the printed import map and module tags.
//
// Regenerate:
//   wp eval-file harness/php/script-module-registry.php > wp-includes/wprs-scripts/data/script-modules.json
wp_default_script_modules();
$modules = wp_script_modules();
$property = new ReflectionProperty($modules, 'registered');
$property->setAccessible(true);
$site = site_url();
$out = ['reference_version' => get_bloginfo('version'), 'modules' => []];
foreach ($property->getValue($modules) as $id => $module) {
    $src = $module['src'];
    if (str_starts_with($src, $site)) {
        $src = '{{site_url}}' . substr($src, strlen($site));
    }
    $out['modules'][] = ['id' => $id, 'src' => $src, 'version' => $module['version'], 'dependencies' => $module['dependencies'],
        'in_footer' => $module['in_footer'], 'fetchpriority' => $module['fetchpriority']];
}
echo json_encode($out, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT), "\n";
