"""Observe pinned load.php::is_multisite in isolated PHP processes."""
import json


def generate(native, root):
    values = [False, True, 0, 1, -1, '', '0', 'false', 'true']
    programs = [{}] + [{'MULTISITE': value} for value in values]
    for name in ['SUBDOMAIN_INSTALL', 'VHOST', 'SUNRISE']:
        for value in values:
            programs.extend([{name: value}, {'MULTISITE': False, name: value},
                             {'MULTISITE': True, name: value}])
    programs += [{name: value} for name, value in [
        ('WP_ALLOW_MULTISITE', True), ('DOMAIN_CURRENT_SITE', 'example.test'),
        ('PATH_CURRENT_SITE', '/'), ('SITE_ID_CURRENT_SITE', 1), ('BLOG_ID_CURRENT_SITE', 1)]]
    cases = []
    for index, constants in enumerate(programs):
        enabled = json.loads(native.run([native.PHP, root / 'harness/php/multisite-detection.php',
                                        root / 'reference/wordpress/wp-includes/load.php'],
                                       input=json.dumps(constants)))
        cases.append({'id': f'config:multisite:{index:04}', 'constants': constants, 'multisite': enabled})
    pin = json.loads((root / 'reference/REFERENCE_VERSION').read_text())
    (root / 'harness/golden/config.json').write_text(json.dumps({
        'reference_version': pin['version'], 'source': 'wp-includes/load.php::is_multisite',
        'cases': cases}, indent=2) + '\n')
    return len(cases)
