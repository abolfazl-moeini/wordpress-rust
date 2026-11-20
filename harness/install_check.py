"""wp-admin/install.php parity: PHP and wprs each install a site from an empty
database through the same install.php requests.

The reference side is a probe copy of this instance's reference site
(hard links, so no files are copied) with its own wp-config.php pointing at an
empty probe database and its own PHP server. Its must-use plugins are the
instance's (mail capture) plus harness/php/install-probe/, which blocks
external HTTP as SPEC §6.21 requires: the translations API then fails, so the
language chooser is skipped, and wp_install() runs as `installer:fresh-site`
runs it (no update-check cron, plain permalinks). WP_HOME and WP_SITEURL are
not defined, so both sides guess the site address from the request.

The target is `wprs serve` on another empty probe database: setup mode.

Compared per request: status, Location, X-Redirect-By, Cache-Control,
Expires, Content-Type (with a body) and the body. Random values are proven,
then masked on both sides:
- the setup form's suggested password (data-pw): wp_generate_password(18),
  18 characters from [A-Za-z0-9!@#$%^&*()], different on each side;
- a generated administrator password (success screen <code>, new-site email
  "Password:" line): 12 characters from [A-Za-z0-9], each verified against
  that side's stored hash by harness/php/install-check.php.
After each install, all 12 tables are compared (install-check.php compare)
and the new-site email is compared as captured mail.

setup-config.php: a probe site without wp-config.php against `wprs serve`
without its configuration file. Screens and error pages are compared as
above (error pages name the database user, so both sides post the target's
credentials); on success each side's written file is proven (posted settings,
eight distinct 64-character keys from setup-config.php's alphabet, wprs.toml
private to its owner), then "Run the installation" continues on both.
"""
import http.client
import json
import os
import re
import secrets
import shutil
import socket
import subprocess
import time
import tomllib
import urllib.parse

import instance
import mail_capture

SUGGESTED = re.compile(rb'data-pw="([^"]*)"')
SUGGESTED_SHAPE = re.compile(rb'[A-Za-z0-9!@#$%^&*()]{18}')
GENERATED = re.compile(rb'<code>([^<]*)</code><br />')
GENERATED_SHAPE = re.compile(r'[A-Za-z0-9]{12}')
MAIL_PASSWORD = re.compile(rb'(\r?\nPassword: )([A-Za-z0-9]{12})(\r?\n)')
COMPARED_HEADERS = ['location', 'x-redirect-by', 'cache-control', 'expires']

FORM = {'weblog_title': ' Probe <b>Site</b> & "Co" ', 'user_name': 'admin', 'admin_password': 'secret-pass',
        'admin_password2': 'secret-pass', 'admin_email': 'admin@example.test', 'language': ''}

# (name, method, path, form fields or None)
SCREENS = [
    ('redirect-root', 'GET', '/', None),
    ('redirect-login', 'GET', '/wp-login.php?redirect_to=%2Fwp-admin%2F', None),
    ('redirect-admin', 'GET', '/wp-admin/', None),
    ('redirect-rest', 'GET', '/?rest_route=/wp/v2/posts', None),
    ('step-0', 'GET', '/wp-admin/install.php', None),
    ('step-1', 'GET', '/wp-admin/install.php?step=1', None),
    ('step-1-language', 'GET', "/wp-admin/install.php?step=1&language=fr'FR", None),
    ('step-unknown', 'GET', '/wp-admin/install.php?step=3', None),
    ('error-username-empty', 'POST', '/wp-admin/install.php?step=2',
     {**FORM, 'user_name': '', 'blog_public': '0', 'language': "fr'FR"}),
    ('error-username-zero', 'POST', '/wp-admin/install.php?step=2', {**FORM, 'user_name': '0'}),
    ('error-username-invalid', 'POST', '/wp-admin/install.php?step=2', {**FORM, 'user_name': 'bad<b>name'}),
    ('error-password-mismatch', 'POST', '/wp-admin/install.php?step=2',
     {**FORM, 'admin_password': 'one"\\pass', 'admin_password2': 'two'}),
    ('error-email-empty', 'POST', '/wp-admin/install.php?step=2', {**FORM, 'admin_email': '  '}),
    ('error-email-invalid', 'POST', '/wp-admin/install.php?step=2', {**FORM, 'admin_email': 'not-an-email'}),
]

# (name, form): each installs into fresh probe databases.
INSTALLS = [
    ('given-password-private', {**FORM, 'blog_public': '0'}),
    ('generated-password-public', {**FORM, 'admin_password': '', 'admin_password2': ''}),
]


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def request(port, method, path, form=None):
    connection = http.client.HTTPConnection('127.0.0.1', port, timeout=60)
    headers = {'Host': instance.HOST, 'User-Agent': 'wprs-harness'}
    body = None
    if form is not None:
        body = urllib.parse.urlencode(form)
        headers['Content-Type'] = 'application/x-www-form-urlencoded'
    try:
        connection.request(method, path, body=body, headers=headers)
        response = connection.getresponse()
        return {'status': response.status,
                'headers': {name.lower(): value for name, value in response.getheaders()},
                'body': response.read()}
    finally:
        connection.close()


def wait_for(port, process, log):
    for _ in range(200):
        if process.poll() is not None:
            raise RuntimeError(f'Installer probe server exited; inspect {log}')
        try:
            with socket.create_connection(('127.0.0.1', port), timeout=0.2):
                return
        except OSError:
            time.sleep(0.05)
    raise RuntimeError(f'Installer probe server did not start; inspect {log}')


def stop(process):
    if process is None:
        return
    process.terminate()
    try:
        process.wait(timeout=10)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def probe_site(native, root, local, database, prefix, configured=True):
    """A hard-linked copy of this instance's reference site whose wp-config.php
    uses the probe database and does not define WP_HOME/WP_SITEURL; without
    `configured`, it has no wp-config.php (setup-config.php writes one)."""
    site = local / 'install-probe-site'
    if site.exists():
        shutil.rmtree(site)
    source = native.SITE
    for directory, names, files in os.walk(source):
        relative = os.path.relpath(directory, source)
        (site / relative).mkdir(parents=True, exist_ok=True)
        for name in files:
            if relative == '.' and name in ('wp-config.php', 'wprs-native-health.txt'):
                continue
            os.link(os.path.join(directory, name), site / relative / name)
    plugin = site / 'wp-content/mu-plugins/wprs-install-probe.php'
    shutil.copyfile(root / 'harness/php/install-probe/wprs-install-probe.php', plugin)
    if not configured:
        return site
    config = (source / 'wp-config.php').read_text()
    lines = []
    for line in config.splitlines():
        if line.startswith(("define('WP_HOME'", "define('WP_SITEURL'")):
            continue
        if line.startswith("define('DB_NAME'"):
            line = f"define('DB_NAME', '{database}');"
        if line.startswith('$table_prefix'):
            line = f"$table_prefix = '{prefix}';"
        lines.append(line)
    if f"define('DB_NAME', '{database}');" not in lines or f"$table_prefix = '{prefix}';" not in lines:
        raise RuntimeError('Could not write the installer probe wp-config.php')
    native.private_file(site / 'wp-config.php', '\n'.join(lines) + '\n')
    return site


class Probe:
    """Both servers on fresh, empty probe databases."""

    def __init__(self, native, root, local, binary, config_path, prefix, configured=True):
        self.native, self.root, self.local, self.binary = native, root, local, binary
        self.prefix = prefix
        self.configured = configured
        tag = re.sub('[^a-z0-9]', '', instance.NAME.lower())
        self.reference_db = f'wprs_install_probe_{tag}_{secrets.token_hex(6)}'
        self.target_db = f'wprs_install_probe_{tag}_{secrets.token_hex(6)}'
        self.source = tomllib.loads(config_path.read_text())
        self.php = self.wprs = None
        self.created = []
        # Unconfigured: wprs starts without its file; setup-config.php writes it
        # in this directory (its mail log, wprs-mail.log, lands beside it).
        self.config_dir = local / 'setup-probe'
        self.config = (self.config_dir / 'wprs.toml') if not configured else local / (self.target_db + '.toml')

    def __enter__(self):
        for database, user in [(self.reference_db, 'wprs_reference'), (self.target_db, 'wprs_test')]:
            self.native.sql(f'CREATE DATABASE `{database}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci')
            self.created.append((database, user))
            self.native.sql(f"GRANT ALL ON `{database}`.* TO '{user}'@'127.0.0.1'")
        self.site = probe_site(self.native, self.root, self.local, self.reference_db, self.prefix, self.configured)
        self.php_port = free_port()
        self.php_log = self.local / 'install-probe-php.log'
        with self.php_log.open('a') as log:
            self.php = subprocess.Popen([str(self.native.PHP), '-S', f'127.0.0.1:{self.php_port}', '-t', str(self.site),
                                         str(self.root / 'harness/native-router.php')],
                                        stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
        wait_for(self.php_port, self.php, self.php_log)
        settings = dict(self.source['database'], name=self.target_db, prefix=self.prefix)
        lines = ['[database]'] + [f'{name} = {json.dumps(value)}' for name, value in settings.items()]
        # The new-site email goes to this instance's mail log, never out.
        lines += ['[mail]', 'transport = "log"', 'log_path = ' + json.dumps(str(mail_capture.TARGET))]
        lines += ['[wordpress]'] + [f'{name} = {json.dumps(value)}' for name, value in self.source['wordpress'].items()]
        if self.configured:
            self.native.private_file(self.config, '\n'.join(lines) + '\n')
        else:
            shutil.rmtree(self.config_dir, ignore_errors=True)
            self.config_dir.mkdir(mode=0o700)
        self.wprs_port = free_port()
        self.wprs_log = self.local / 'install-probe-wprs.log'
        with self.wprs_log.open('a') as log:
            self.wprs = subprocess.Popen([str(self.binary), 'serve', '--config', str(self.config),
                                          '--listen', f'127.0.0.1:{self.wprs_port}'],
                                         cwd=self.root, stdout=log, stderr=log)
        wait_for(self.wprs_port, self.wprs, self.wprs_log)
        return self

    def __exit__(self, *_):
        stop(self.wprs)
        stop(self.php)
        self.config.unlink(missing_ok=True)
        if not self.configured:
            shutil.rmtree(self.config_dir, ignore_errors=True)
        for database, user in self.created:
            try:
                self.native.sql(f"REVOKE ALL PRIVILEGES ON `{database}`.* FROM '{user}'@'127.0.0.1'")
            finally:
                self.native.sql(f'DROP DATABASE `{database}`')
        shutil.rmtree(self.local / 'install-probe-site', ignore_errors=True)

    def both(self, method, path, form=None):
        return (request(self.php_port, method, path, form), request(self.wprs_port, method, path, form))


def compare(reference, wprs, errors):
    """Compare two responses after masking proven random values in place."""
    for side, response in (('reference', reference), ('wprs', wprs)):
        if b'Fatal error' in response['body'] or b'Warning</b>' in response['body']:
            errors.append({'field': 'php-error', 'side': side})
    if reference['status'] != wprs['status']:
        errors.append({'field': 'status', 'reference': reference['status'], 'wprs': wprs['status']})
    names = list(COMPARED_HEADERS)
    if reference['body'] or wprs['body']:
        names.append('content-type')
    for name in names:
        if reference['headers'].get(name) != wprs['headers'].get(name):
            errors.append({'field': 'header', 'name': name, 'reference': reference['headers'].get(name),
                           'wprs': wprs['headers'].get(name)})
    if reference['body'] != wprs['body']:
        errors.append({'field': 'body', 'reference': reference['body'].decode(errors='replace'),
                       'wprs': wprs['body'].decode(errors='replace')})


def mask_suggested(reference, wprs, form, errors):
    """The setup form's data-pw: a fresh wp_generate_password(18) unless the
    form posted admin_password, which is then echoed."""
    found = {side: SUGGESTED.findall(response['body']) for side, response in
             (('reference', reference), ('wprs', wprs))}
    if form is not None and 'admin_password' in form:
        return
    if not all(len(values) == 1 for values in found.values()):
        return
    # esc_attr() leaves the generator's alphabet unchanged except &.
    values = {side: values[0].replace(b'&amp;', b'&') for side, values in found.items()}
    if not all(SUGGESTED_SHAPE.fullmatch(value) for value in values.values()) or values['reference'] == values['wprs']:
        errors.append({'field': 'suggested-password-shape'})
    for response in (reference, wprs):
        response['body'] = SUGGESTED.sub(b'data-pw="<generated>"', response['body'])


def install_round(probe, name, form, errors):
    """POST the form to both; returns each side's administrator password."""
    mail_capture.reset()
    reference, wprs = probe.both('POST', '/wp-admin/install.php?step=2', form)
    plain = {'reference': form['admin_password'].strip(), 'wprs': form['admin_password'].strip()}
    if not plain['reference']:
        for side, response in (('reference', reference), ('wprs', wprs)):
            shown = GENERATED.findall(response['body'])
            if len(shown) != 1 or not GENERATED_SHAPE.fullmatch(shown[0].decode()):
                errors.append({'field': 'generated-password', 'side': side})
                continue
            plain[side] = shown[0].decode()
            response['body'] = GENERATED.sub(b'<code><generated></code><br />', response['body'])
        if plain['reference'] == plain['wprs']:
            errors.append({'field': 'generated-password-distinct'})
    compare(reference, wprs, errors)
    return plain


def install_mail(plain, generated, errors):
    def substitute(side, entry, mail_errors):
        if generated:
            match = MAIL_PASSWORD.search(entry['message'])
            if not match or match.group(2).decode() != plain['reference' if side == 'reference' else 'wprs']:
                mail_errors.append({'field': 'mail-password', 'side': side})
            entry = {**entry, 'message': MAIL_PASSWORD.sub(rb'\1<generated>\3', entry['message'])}
        return entry
    errors.extend(mail_capture.compare(substitute))
    if mail_capture.count() != 1:
        errors.append({'field': 'mail-count', 'reference': mail_capture.count()})
    mail_capture.reset()



SETUP_SCREENS = [
    ('redirect-root', 'GET', '/', None),
    ('redirect-install', 'GET', '/wp-admin/install.php', None),
    ('redirect-login', 'GET', '/wp-login.php', None),
    ('step-default', 'GET', '/wp-admin/setup-config.php', None),
    ('step-0-noapi', 'GET', '/wp-admin/setup-config.php?step=0&noapi=1&language=fr_FR', None),
    ('step-1', 'GET', '/wp-admin/setup-config.php?step=1', None),
    ('step-1-noapi-language', 'GET', "/wp-admin/setup-config.php?step=1&noapi&language=de'DE", None),
    ('step-unknown', 'GET', '/wp-admin/setup-config.php?step=7', None),
]
SALT = re.compile(r'[A-Za-z0-9!@#$%^&*()\-_ \[\]{}<>~`+=,.;:/?|]{64}')
SALT_NAMES = ['AUTH_KEY', 'SECURE_AUTH_KEY', 'LOGGED_IN_KEY', 'NONCE_KEY',
              'AUTH_SALT', 'SECURE_AUTH_SALT', 'LOGGED_IN_SALT', 'NONCE_SALT']


def written_configs(probe, reference_form, wprs_form, errors):
    """Prove what each side's step 2 wrote: the posted settings and eight
    fresh 64-character keys and salts (setup-config.php's alphabet)."""
    php = (probe.site / 'wp-config.php')
    salts = {}
    if not php.exists():
        errors.append({'field': 'config-written', 'side': 'reference'})
    else:
        text = php.read_text()
        defines = dict(re.findall(r"^define\( '([A-Z_]+)',\s*'((?:[^'\\]|\\.)*)' \);", text, re.M))
        expected = {'DB_NAME': reference_form['dbname'], 'DB_USER': reference_form['uname'],
                    'DB_PASSWORD': reference_form['pwd'], 'DB_HOST': reference_form['dbhost'], 'DB_CHARSET': 'utf8mb4'}
        if any(defines.get(k) != v for k, v in expected.items()) or f"$table_prefix = '{reference_form['prefix']}';" not in text:
            errors.append({'field': 'config-settings', 'side': 'reference'})
        salts['reference'] = [defines.get(name, '') for name in SALT_NAMES]
    if not probe.config.exists():
        errors.append({'field': 'config-written', 'side': 'wprs'})
    else:
        if probe.config.stat().st_mode & 0o077:
            errors.append({'field': 'config-mode', 'side': 'wprs'})
        written = tomllib.loads(probe.config.read_text())
        host, _, port = wprs_form['dbhost'].partition(':')
        database = written.get('database', {})
        expected = {'host': host, 'port': int(port), 'name': wprs_form['dbname'], 'user': wprs_form['uname'],
                    'password': wprs_form['pwd'], 'prefix': wprs_form['prefix'], 'charset': 'utf8mb4'}
        if any(database.get(k) != v for k, v in expected.items()):
            errors.append({'field': 'config-settings', 'side': 'wprs'})
        salts['wprs'] = [written.get('wordpress', {}).get(name, '') for name in SALT_NAMES]
    for side, values in salts.items():
        if not all(SALT.fullmatch(v) for v in values) or len(set(values)) != 8:
            errors.append({'field': 'config-salts', 'side': side})
    if len(salts) == 2 and set(salts['reference']) & set(salts['wprs']):
        errors.append({'field': 'config-salts-distinct'})


def setup_config_cases(native, root, local, binary, config_path, wanted, results):
    credentials = json.loads((instance.SHARED / 'credentials.json').read_text())
    with Probe(native, root, local, binary, config_path, 'wp_', configured=False) as probe:
        for name, method, path, fields in SETUP_SCREENS:
            case_id = f'installer:setup-config:{name}'
            if case_id in wanted:
                errors = []
                compare(*probe.both(method, path, fields), errors)
                results[case_id] = errors
        host = f'127.0.0.1:{instance.MYSQL_PORT}'
        # Error pages name the database user, so both sides post the target's.
        test_form = {'dbname': probe.target_db, 'uname': 'wprs_test', 'pwd': credentials['wprs_password'],
                     'dbhost': host, 'prefix': 'wp_', 'language': '', 'submit': 'Submit'}
        for name, query, fields in [
            ('error-prefix-empty', 'step=2', {**test_form, 'prefix': '  '}),
            ('error-prefix-invalid', 'step=2&noapi', {**test_form, 'prefix': 'wp-x', 'noapi': '1', 'language': "fr'FR"}),
            ('error-connect', 'step=2', {**test_form, 'pwd': 'not-the-password'}),
            ('error-select', 'step=2', {**test_form, 'dbname': 'wprs_no_such_db<x>'}),
            ('error-prefix-value', 'step=2', {**test_form, 'prefix': '123'}),
        ]:
            case_id = f'installer:setup-config:{name}'
            if case_id in wanted:
                errors = []
                compare(*probe.both('POST', '/wp-admin/setup-config.php?' + query, fields), errors)
                results[case_id] = errors
        if not any(c in wanted for c in ('installer:setup-config:success', 'installer:setup-config:install')):
            return
        reference_form = {**test_form, 'dbname': probe.reference_db, 'uname': 'wprs_reference',
                          'pwd': credentials['reference_password']}
        errors = []
        reference = request(probe.php_port, 'POST', '/wp-admin/setup-config.php?step=2', reference_form)
        wprs = request(probe.wprs_port, 'POST', '/wp-admin/setup-config.php?step=2', test_form)
        compare(reference, wprs, errors)
        written_configs(probe, reference_form, test_form, errors)
        compare(*probe.both('GET', '/wp-admin/setup-config.php'), errors)
        results['installer:setup-config:success'] = errors
        # "Run the installation": install.php?language=en_US, then install.
        errors = []
        reference, wprs = probe.both('GET', '/wp-admin/install.php?language=en_US')
        mask_suggested(reference, wprs, None, errors)
        compare(reference, wprs, errors)
        form = {**FORM, 'language': 'en_US'}
        started = int(time.time())
        mail_log = probe.config_dir / 'wprs-mail.log'
        plain = install_round(probe, 'after-setup-config', form, errors)
        # This wprs.toml has no [mail]: the default log is next to it.
        mail_capture.TARGET.write_bytes(mail_log.read_bytes() if mail_log.exists() else b'')
        install_mail(plain, False, errors)
        state = json.loads(native.wp('eval-file', str(root / 'harness/php/install-check.php'), 'compare',
                                     probe.reference_db, probe.target_db, 'wp_', str(started),
                                     plain['reference'], plain['wprs']))
        if not state['passed']:
            errors.append({'field': 'state', **state})
        results['installer:setup-config:install'] = errors

def cases(native, root, local, binary, config_path, selected):
    ids = ([f'installer:screen:{name}' for name, *_ in SCREENS] + ['installer:screen:already-installed',
                                                                   'installer:first-requests']
           + [f'installer:web-install:{name}' for name, _ in INSTALLS] + ['installer:screen:empty-prefix']
           + [f'installer:setup-config:{name}' for name, *_ in SETUP_SCREENS]
           + [f'installer:setup-config:{name}' for name in ('error-prefix-empty', 'error-prefix-invalid', 'error-connect',
                                                              'error-select', 'error-prefix-value', 'success', 'install')])
    wanted = [case for case in ids if selected is None or selected == case
              or (selected.endswith('*') and case.startswith(selected[:-1]))]
    if not wanted:
        return []
    results = {}
    for name in ('install-probe-php.log', 'install-probe-wprs.log'):
        (local / name).write_text('')
    for round_index, (install_name, form) in enumerate(INSTALLS):
        install_id = f'installer:web-install:{install_name}'
        screens_here = round_index == 0
        if install_id not in wanted and not (screens_here and any(
                (c.startswith('installer:screen:') and c != 'installer:screen:empty-prefix')
                or c == 'installer:first-requests' for c in wanted)):
            continue
        with Probe(native, root, local, binary, config_path, 'wp_') as probe:
            if screens_here:
                for name, method, path, fields in SCREENS:
                    case_id = f'installer:screen:{name}'
                    if case_id not in wanted:
                        continue
                    errors = []
                    reference, wprs = probe.both(method, path, fields)
                    mask_suggested(reference, wprs, fields, errors)
                    compare(reference, wprs, errors)
                    results[case_id] = errors
            errors = []
            started = int(time.time())
            plain = install_round(probe, install_name, form, errors)
            generated = not form['admin_password'].strip()
            install_mail(plain, generated, errors)
            state = json.loads(native.wp('eval-file', str(root / 'harness/php/install-check.php'), 'compare',
                                         probe.reference_db, probe.target_db, 'wp_', str(started),
                                         plain['reference'], plain['wprs']))
            if not state['passed']:
                errors.append({'field': 'state', **state})
            results[install_id] = errors
            first = {'installer:screen:already-installed', 'installer:first-requests'} & set(wanted)
            if screens_here and first:
                errors = []
                reference, wprs = probe.both('GET', '/wp-admin/install.php')
                compare(reference, wprs, errors)
                results['installer:screen:already-installed'] = errors
            if screens_here and 'installer:first-requests' in wanted:
                # That was each side's first request on the installed site:
                # wp_widgets_init() saved every missing core widget option.
                errors = []
                state = json.loads(native.wp('eval-file', str(root / 'harness/php/install-check.php'), 'compare',
                                             probe.reference_db, probe.target_db, 'wp_', str(started),
                                             plain['reference'], plain['wprs'], 'after-requests'))
                if not state['passed']:
                    errors.append({'field': 'state', **state})
                results['installer:first-requests'] = errors
    if 'installer:screen:empty-prefix' in wanted:
        # install.php refuses an empty table prefix (wprs install accepts one).
        errors = []
        with Probe(native, root, local, binary, config_path, '') as probe:
            for path in ('/wp-admin/install.php', '/'):
                reference, wprs = probe.both('GET', path)
                compare(reference, wprs, errors)
        results['installer:screen:empty-prefix'] = errors
    if any(c.startswith('installer:setup-config:') for c in wanted):
        setup_config_cases(native, root, local, binary, config_path, wanted, results)
    return [{'id': case_id, 'kind': 'installer', 'passed': not results[case_id], 'errors': results[case_id]}
            for case_id in ids if case_id in results]
