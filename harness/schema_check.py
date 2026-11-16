"""Fresh DDL parity against real wp_get_db_schema, without tracked snapshots."""
import json
import secrets
import select
import subprocess
import tomllib


def cases(native, root, local, binary, config_path, selected):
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
