"""Fresh DDL parity against real wp_get_db_schema, without tracked snapshots."""
import json
import secrets
import select
import subprocess
import tomllib
import time
import re


def schema_cases(native, root, local, binary, config_path, selected):
    case_id = 'schema:single-site'
    if selected is not None and selected != case_id:
        return []
    source = tomllib.loads(config_path.read_text())
    matrix = [('wp_', 'utf8mb4', ''), ('custom_', 'utf8', 'utf8_general_ci'),
              ('', 'utf8mb4', 'utf8mb4_bin'), ('123_', 'utf8mb4', 'utf8mb4_unicode_ci')]
    observations = []
    for prefix, charset, collate in matrix:
        database = 'wprs_schema_probe_' + secrets.token_hex(8)
        private = local / (database + '.toml')
        created = granted = False
        try:
            native.sql(f'CREATE DATABASE `{database}` CHARACTER SET utf8mb4 COLLATE utf8mb4_bin')
            created = True
            native.sql(f"GRANT ALL ON `{database}`.* TO 'wprs_test'@'127.0.0.1'")
            granted = True
            settings = dict(source['database'], name=database, prefix=prefix, charset=charset, collate=collate)
            lines = ['[database]'] + [f'{name} = {json.dumps(value)}' for name, value in settings.items()]
            lines += ['[wordpress]'] + [f'{name} = {json.dumps(value)}' for name, value in source['wordpress'].items()]
            native.private_file(private, '\n'.join(lines) + '\n')

            def command(subcommand):
                return subprocess.run([str(binary), subcommand, '--config', str(private)],
                                      text=True, capture_output=True, timeout=30)

            def inspect():
                return json.loads(native.wp('eval-file', str(root / 'harness/php/schema-check.php'),
                                             'inspect', database, prefix))

            # A populated unrelated table and view must also prevent creation.
            native.sql(f"CREATE TABLE `{database}`.sentinel (id INT PRIMARY KEY, value TEXT NULL); "
                       f"INSERT INTO `{database}`.sentinel VALUES (1,NULL),(2,'preserve'); "
                       f"CREATE VIEW `{database}`.sentinel_view AS SELECT * FROM `{database}`.sentinel")
            guarded_before = inspect()
            guarded = command('install-schema')
            unrelated_refused = (guarded.returncode == 1 and 'requires an empty database' in guarded.stderr
                                 and guarded_before == inspect() and len(guarded_before) == 2)
            native.sql(f'DROP VIEW `{database}`.sentinel_view; DROP TABLE `{database}`.sentinel')
            lock = subprocess.Popen([str(native.PHP), str(native.WP), f'--path={native.SITE}',
                'eval-file', str(root / 'harness/php/schema-check.php'), 'lock', database, prefix],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            try:
                if not select.select([lock.stdout], [], [], 10)[0] or lock.stdout.readline().strip() != 'locked':
                    raise RuntimeError('Could not observe the live installer lock')
                contender = command('install-schema')
                lock_refused = (contender.returncode == 1 and 'holds the database lock' in contender.stderr
                                and len(inspect()) == 0)
            finally:
                try:
                    lock.communicate(input='\n', timeout=10)
                except subprocess.TimeoutExpired:
                    lock.kill()
                    lock.communicate()
            install = command('install-schema')
            if install.returncode:
                raise RuntimeError('Fresh schema initializer failed: ' + install.stderr)
            output = json.loads(install.stdout)
            before = inspect()
            repeat = command('install-schema')
            after = inspect()
            serve = command('db-check')
            parity = json.loads(native.wp('eval-file', str(root / 'harness/php/schema-check.php'),
                                          'oracle', database, prefix, charset, collate))
            observations.append({'prefix': prefix, 'charset': charset, 'collate': collate,
                'created_twelve': output['tables_created'] == 12 and len(before) == 12,
                'unrelated_table_and_view_preserved': unrelated_refused,
                'live_lock_refused_without_tables': lock_refused,
                'unmarked': output['ready_to_serve'] is False and serve.returncode == 1
                            and 'no wprs_db_version marker' in serve.stderr,
                'repeat_refused_unchanged': repeat.returncode == 1 and 'requires an empty database' in repeat.stderr
                                            and before == after,
                'oracle': parity})
        finally:
            private.unlink(missing_ok=True)
            try:
                if granted:
                    native.sql(f"REVOKE ALL PRIVILEGES ON `{database}`.* FROM 'wprs_test'@'127.0.0.1'")
            finally:
                if created:
                    native.sql(f'DROP DATABASE `{database}`')
    return [{'id': case_id, 'kind': 'schema',
             'passed': all(row['created_twelve'] and row['unmarked'] and row['repeat_refused_unchanged']
                           and row['unrelated_table_and_view_preserved'] and row['live_lock_refused_without_tables']
                           and row['oracle']['passed']
                           and row['oracle']['tables'] == 12 for row in observations),
             'matrix': observations}]


def installer_cases(native, root, local, binary, config_path, selected):
    case_id = 'installer:default-options-roles'
    if selected is not None and selected != case_id:
        return []
    source = tomllib.loads(config_path.read_text())
    observations = []
    for prefix in ['wp_', 'custom_', '', '123_']:
        database = 'wprs_schema_probe_' + secrets.token_hex(8)
        private = local / (database + '.toml')
        created = granted = False
        try:
            native.sql(f'CREATE DATABASE `{database}` CHARACTER SET utf8mb4 COLLATE utf8mb4_bin')
            created = True
            native.sql(f"GRANT ALL ON `{database}`.* TO 'wprs_test'@'127.0.0.1'")
            granted = True
            settings = dict(source['database'], name=database, prefix=prefix)
            lines = ['[database]'] + [f'{name} = {json.dumps(value)}' for name, value in settings.items()]
            lines += ['[wordpress]'] + [f'{name} = {json.dumps(value)}' for name, value in source['wordpress'].items()]
            native.private_file(private, '\n'.join(lines) + '\n')
            url = 'https://example.test/site'
            rollback = None
            if prefix == 'wp_':
                failure_user = 'wprs_init_fail_' + secrets.token_hex(4)
                failure_password = secrets.token_hex(24)
                failure_private = local / (database + '-failure.toml')
                user_created = False
                try:
                    native.sql(f"CREATE USER '{failure_user}'@'127.0.0.1' IDENTIFIED BY '{failure_password}'")
                    user_created = True
                    # Bulk defaults need INSERT; the final role upsert also
                    # requires UPDATE. Deny that so failure follows real writes.
                    native.sql(f"GRANT SELECT, INSERT, DELETE, CREATE ON `{database}`.* TO '{failure_user}'@'127.0.0.1'")
                    failure_settings = dict(settings, user=failure_user, password=failure_password)
                    failure_lines = ['[database]'] + [f'{name} = {json.dumps(value)}' for name, value in failure_settings.items()]
                    failure_lines += ['[wordpress]'] + [f'{name} = {json.dumps(value)}' for name, value in source['wordpress'].items()]
                    native.private_file(failure_private, '\n'.join(failure_lines) + '\n')
                    failed = subprocess.run([str(binary), 'install', '--config', str(failure_private), '--url', url], text=True, capture_output=True, timeout=30)
                    empty = json.loads(native.wp('eval-file', str(root / 'harness/php/schema-check.php'), 'inspect', database, prefix))
                    auto_id = re.search(r'AUTO_INCREMENT=(\d+)', empty[prefix + 'options']['ddl'])
                    rollback = {'failed': failed.returncode == 1 and 'data rolled back' in failed.stderr,
                        'bulk_insert_attempted': bool(auto_id and int(auto_id.group(1)) >= 102),
                        'data_empty': len(empty) == 12 and all(not table['rows'] for table in empty.values()),
                        'lock_released': native.sql(f"SELECT IS_FREE_LOCK(SHA2(CONCAT('wprs-install:', '{database}'), 256))") == '1'}
                finally:
                    failure_private.unlink(missing_ok=True)
                    if user_created:
                        native.sql(f"DROP USER '{failure_user}'@'127.0.0.1'")
                # Reset only this driver-created disposable database, since
                # MySQL's rolled-back AUTO_INCREMENT counters still advance.
                native.sql(f'DROP DATABASE `{database}`')
                created = False
                native.sql(f'CREATE DATABASE `{database}` CHARACTER SET utf8mb4 COLLATE utf8mb4_bin')
                created = True
            started = int(time.time())
            command = [str(binary), 'install', '--config', str(private), '--url', url]
            install = subprocess.run(command, text=True, capture_output=True, timeout=30)
            if install.returncode:
                raise RuntimeError('Default options/roles initialization failed: ' + install.stderr)
            output = json.loads(install.stdout)
            before = json.loads(native.wp('eval-file', str(root / 'harness/php/schema-check.php'), 'inspect', database, prefix))
            repeat = subprocess.run(command, text=True, capture_output=True, timeout=30)
            after = json.loads(native.wp('eval-file', str(root / 'harness/php/schema-check.php'), 'inspect', database, prefix))
            serve = subprocess.run([str(binary), 'db-check', '--config', str(private)], text=True, capture_output=True, timeout=30)
            parity = json.loads(native.wp('eval-file', str(root / 'harness/php/schema-check.php'), 'installer-oracle', database, prefix, url, str(started)))
            observations.append({'prefix': prefix, 'output': output, 'rollback': rollback,
                'twelve_tables': len(before) == 12 and output['tables_created'] == 12,
                'defaults_and_roles': output['default_options_created'] == 101 and output['roles_created'] == 5 and parity['rows'] == 102,
                'other_tables_empty': all(not table['rows'] for name, table in before.items() if name != prefix + 'options'),
                'repeat_refused_unchanged': repeat.returncode == 1 and 'requires an empty database' in repeat.stderr and before == after,
                'unmarked': output['ready_to_serve'] is False and serve.returncode == 1 and 'no wprs_db_version marker' in serve.stderr,
                'oracle': parity})
        finally:
            private.unlink(missing_ok=True)
            try:
                if granted:
                    native.sql(f"REVOKE ALL PRIVILEGES ON `{database}`.* FROM 'wprs_test'@'127.0.0.1'")
            finally:
                if created:
                    native.sql(f'DROP DATABASE `{database}`')
    return [{'id': case_id, 'kind': 'installer', 'passed': all(
        row['twelve_tables'] and row['defaults_and_roles'] and row['other_tables_empty']
        and row['repeat_refused_unchanged'] and row['unmarked'] and row['oracle']['passed']
        and (row['rollback'] is None or all(row['rollback'].values()))
        for row in observations), 'matrix': observations}]


def cases(native, root, local, binary, config_path, selected):
    return (schema_cases(native, root, local, binary, config_path, selected)
            + installer_cases(native, root, local, binary, config_path, selected))
