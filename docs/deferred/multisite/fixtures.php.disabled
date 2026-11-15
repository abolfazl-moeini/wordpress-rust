<?php
if (!is_multisite()) { throw new RuntimeException('Multisite fixture requires a real multisite bootstrap'); }
$domain = parse_url(network_home_url(), PHP_URL_HOST);
$sites = get_sites(['number' => 0]);
$second = array_values(array_filter($sites, static fn($site) => $site->path === '/second/'));
if (!$second) {
    $id = wpmu_create_blog($domain . (parse_url(network_home_url(), PHP_URL_PORT) ? ':' . parse_url(network_home_url(), PHP_URL_PORT) : ''),
        '/second/', 'Harness second site', get_current_user_id() ?: 1, ['public' => 1], get_current_network_id());
    if (is_wp_error($id)) { throw new RuntimeException('Could not create child site'); }
}
foreach (get_sites(['number' => 0]) as $site) {
    switch_to_blog($site->blog_id);
    update_option('wprs_db_version', '1', false);
    update_option('wprs_multisite_fixture', ['blog_id' => (int) $site->blog_id, 'ordered' => ['b' => 2, 'a' => 1]], false);
    restore_current_blog();
}
update_network_option(get_current_network_id(), 'wprs_multisite_network', ['ordered' => ['b' => 2, 'a' => 1], 'list' => [false, null, 'é']]);
add_network_option(get_current_network_id(), 'wprs_multisite_null', null);
update_network_option(get_current_network_id(), 'wprs_multisite_profile', 'multisite-v1');
echo count(get_sites(['number' => 0])) . " real multisite fixture sites prepared\n";
