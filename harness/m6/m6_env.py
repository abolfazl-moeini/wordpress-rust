#!/usr/bin/env python3
"""M6 block-editor readiness measurement: environments for the Gutenberg e2e
suite (the specs of the Gutenberg commit WordPress 7.1.4 ships).

Not part of the gate. One PHP site and one wprs site, each on its own
database and port, both offline: the PHP site blocks every outbound HTTP
request (SPEC §6.21) and the browser maps wordpress.org hosts to nowhere.

  m6_env.py setup   build both sites from scratch (drops earlier M6 DBs)
  m6_env.py start   start both servers (reuses the sites)
  m6_env.py stop    stop both servers
  m6_env.py restart-wprs   restart the wprs server only (after a rebuild)
  m6_env.py reset   reinstall both databases (fresh sites), keep files

The working directory is <instance>/m6 (downloads, sites, runner, results).
Inputs there: src/gutenberg-<sha>/ (the Gutenberg source) and
wpdev/wordpress-develop-7.1.4/src/wp-content/themes/twentytwentyone.
"""
import json
import os
import re
import shutil
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT / 'harness'))
import instance  # noqa: E402

GUTENBERG_SHA = '8daba429215ef3dce75da4360156b1a2f39897c6'
M6 = instance.DIR / 'm6'
GUTENBERG = M6 / 'src' / f'gutenberg-{GUTENBERG_SHA}'
TWENTYONE = M6 / 'wpdev' / 'wordpress-develop-7.1.4' / 'src' / 'wp-content' / 'themes' / 'twentytwentyone'
SITE = M6 / 'php-site'
ENV = M6 / 'env.json'
TAG = re.sub('[^a-z0-9]', '', instance.NAME.lower())
PHP_DB = f'wprs_m6_{TAG}_php'
WPRS_DB = f'wprs_m6_{TAG}_wprs'
ADMIN = ('admin', 'password', 'admin@example.com')

native = {}


def load_native():
    if not native:
        import runpy
        native.update(runpy.run_path(str(ROOT / 'harness' / 'native')))
    return native


def free_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def env():
    if ENV.exists():
        return json.loads(ENV.read_text())
    data = {'php_port': free_port(), 'wprs_port': free_port()}
    ENV.write_text(json.dumps(data))
    return data


def credentials():
    return json.loads((instance.SHARED / 'credentials.json').read_text())


def wp(*args, input=None):
    n = load_native()
    command = [n['PHP'], n['WP'], f'--path={SITE}', *args]
    result = subprocess.run(command, text=True, capture_output=True, input=input)
    if result.returncode:
        raise RuntimeError(f'wp {args[0]} failed: {result.stderr.strip()[:500]}')
    return result.stdout.strip()


def build_php_site(e):
    if SITE.exists():
        shutil.rmtree(SITE)
    source = instance.SITE
    for directory, _, files in os.walk(source):
        relative = os.path.relpath(directory, source)
        (SITE / relative).mkdir(parents=True, exist_ok=True)
        for name in files:
            if relative == '.' and name in ('wp-config.php', 'wprs-native-health.txt'):
                continue
            if relative == os.path.join('wp-content', 'mu-plugins') and name == 'wprs-mail-capture.php':
                continue
            os.link(os.path.join(directory, name), SITE / relative / name)
    content = SITE / 'wp-content'
    # .wp-env.test.json mappings.
    shutil.copytree(GUTENBERG / 'packages/e2e-tests/mu-plugins', content / 'mu-plugins', dirs_exist_ok=True)
    shutil.copytree(GUTENBERG / 'packages/e2e-tests/plugins', content / 'plugins/gutenberg-test-plugins')
    shutil.copytree(GUTENBERG / 'test/gutenberg-test-themes', content / 'themes/gutenberg-test-themes')
    shutil.copytree(GUTENBERG / 'test/emptytheme', content / 'themes/emptytheme')
    shutil.copytree(TWENTYONE, content / 'themes/gutenberg-test-themes/twentytwentyone')
    for theme in ('twentytwentythree', 'twentytwentyfour'):
        if (content / 'themes' / theme).exists():
            shutil.copytree(content / 'themes' / theme, content / f'themes/gutenberg-test-themes/{theme}',
                            dirs_exist_ok=True)
    (content / 'mu-plugins/wprs-m6-offline.php').write_text(
        "<?php\n// M6 measurement only: no outbound HTTP (SPEC 6.21).\n"
        "add_filter( 'pre_http_request', static fn() => new WP_Error( 'wprs_blocked', 'External HTTP blocked' ) );\n")
    c = credentials()
    url = f"http://127.0.0.1:{e['php_port']}"
    defines = {'DB_NAME': PHP_DB, 'DB_USER': 'wprs_reference', 'DB_PASSWORD': c['reference_password'],
               'DB_HOST': f'127.0.0.1:{instance.MYSQL_PORT}', 'DB_CHARSET': 'utf8mb4', 'DB_COLLATE': '',
               'WP_HOME': url, 'WP_SITEURL': url, 'WP_DEBUG': False, 'SCRIPT_DEBUG': False,
               'AUTOMATIC_UPDATER_DISABLED': True, 'WP_AUTO_UPDATE_CORE': False, **c['salts']}

    def literal(value):
        return ('true' if value else 'false') if isinstance(value, bool) else "'" + value.replace("'", "\\'") + "'"
    text = '<?php\n' + '\n'.join(f"define('{k}', {literal(v)});" for k, v in defines.items())
    text += "\n$table_prefix = 'wp_';\nif (!defined('ABSPATH')) { define('ABSPATH', __DIR__ . '/'); }\n"
    text += "require_once ABSPATH . 'wp-settings.php';\n"
    load_native()['private_file'](SITE / 'wp-config.php', text)


def install_php(e):
    n = load_native()
    n['sql'](f'DROP DATABASE IF EXISTS `{PHP_DB}`; CREATE DATABASE `{PHP_DB}` CHARACTER SET utf8mb4 '
             f"COLLATE utf8mb4_unicode_ci; GRANT ALL ON `{PHP_DB}`.* TO 'wprs_reference'@'127.0.0.1';")
    user, password, email = ADMIN
    wp('core', 'install', f"--url=http://127.0.0.1:{e['php_port']}", '--title=M6 PHP', f'--admin_user={user}',
       f'--admin_email={email}', '--skip-email', '--prompt=admin_password', input=password + '\n')
    wp('rewrite', 'structure', '/%postname%/')


def wprs_config(e):
    c = credentials()
    path = M6 / 'wprs.toml'
    lines = ['[database]', 'host = "127.0.0.1"', f'port = {instance.MYSQL_PORT}', f'name = "{WPRS_DB}"',
             'user = "wprs_test"', 'password = ' + json.dumps(c['wprs_password']), 'charset = "utf8mb4"',
             'prefix = "wp_"', '[mail]', 'transport = "log"', 'log_path = ' + json.dumps(str(M6 / 'wprs-mail.jsonl')),
             '[wordpress]']
    lines += [f'{k} = {json.dumps(v)}' for k, v in c['salts'].items()]
    load_native()['private_file'](path, '\n'.join(lines) + '\n')
    return path


def install_wprs(e):
    n = load_native()
    n['sql'](f'DROP DATABASE IF EXISTS `{WPRS_DB}`; CREATE DATABASE `{WPRS_DB}` CHARACTER SET utf8mb4 '
             f"COLLATE utf8mb4_unicode_ci; GRANT ALL ON `{WPRS_DB}`.* TO 'wprs_test'@'127.0.0.1';")
    user, password, email = ADMIN
    config = wprs_config(e)
    result = subprocess.run([str(ROOT / 'target/debug/wprs'), 'install', '--config', str(config),
                             '--url', f"http://127.0.0.1:{e['wprs_port']}", '--title', 'M6 wprs',
                             '--admin-user', user, '--admin-email', email, '--admin-password-stdin'],
                            input=password + '\n', text=True, capture_output=True)
    if result.returncode:
        raise RuntimeError('wprs install failed: ' + result.stderr[:500])
    # Pretty permalinks, as wp-env sets them (the REST root is /wp-json/).
    n['sql'](f"UPDATE `{WPRS_DB}`.wp_options SET option_value = '/%postname%/' "
             f"WHERE option_name = 'permalink_structure'")


def pidfile(name):
    return M6 / f'{name}.pid'


def start_wprs(e):
    stop(('wprs',))
    log = (M6 / 'wprs.log').open('a')
    server = subprocess.Popen([str(ROOT / 'target/debug/wprs'), 'serve', '--config', str(M6 / 'wprs.toml'),
                               '--listen', f"127.0.0.1:{e['wprs_port']}", '--root', str(ROOT)],
                              cwd=ROOT, stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
    pidfile('wprs').write_text(str(server.pid))
    wait_port(e['wprs_port'])


def wait_port(port):
    for _ in range(100):
        try:
            with socket.create_connection(('127.0.0.1', port), timeout=0.2):
                return
        except OSError:
            time.sleep(0.1)
    raise RuntimeError(f'server on {port} did not start')


def start(e):
    n = load_native()
    stop()
    log = (M6 / 'php.log').open('a')
    php = subprocess.Popen([n['PHP'], '-d', 'opcache.enable_cli=1', '-S', f"127.0.0.1:{e['php_port']}",
                            '-t', str(SITE), str(ROOT / 'harness/native-router.php')],
                           stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True,
                           env={**os.environ, 'PHP_CLI_SERVER_WORKERS': '4'})
    pidfile('php').write_text(str(php.pid))
    log = (M6 / 'wprs.log').open('a')
    server = subprocess.Popen([str(ROOT / 'target/debug/wprs'), 'serve', '--config', str(M6 / 'wprs.toml'),
                               '--listen', f"127.0.0.1:{e['wprs_port']}", '--root', str(ROOT)],
                              cwd=ROOT, stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)
    pidfile('wprs').write_text(str(server.pid))
    for port in (e['php_port'], e['wprs_port']):
        for _ in range(100):
            try:
                with socket.create_connection(('127.0.0.1', port), timeout=0.2):
                    break
            except OSError:
                time.sleep(0.1)
        else:
            raise RuntimeError(f'server on {port} did not start')
    print(json.dumps({'php': f"http://127.0.0.1:{e['php_port']}", 'wprs': f"http://127.0.0.1:{e['wprs_port']}"}))


def stop(names=('php', 'wprs')):
    for name in names:
        path = pidfile(name)
        if path.exists():
            try:
                os.killpg(int(path.read_text()), signal.SIGTERM)
            except (ProcessLookupError, PermissionError):
                pass
            path.unlink()


def main():
    command = sys.argv[1]
    e = env()
    if command == 'setup':
        build_php_site(e)
        install_php(e)
        install_wprs(e)
        start(e)
    elif command == 'reset':
        stop()
        install_php(e)
        install_wprs(e)
        start(e)
    elif command == 'start':
        start(e)
    elif command == 'restart-wprs':
        start_wprs(e)
    elif command == 'stop':
        stop()
    else:
        raise SystemExit(__doc__)


if __name__ == '__main__':
    main()
