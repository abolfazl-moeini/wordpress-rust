"""WP-CLI-compatible commands (`wprs wp`, docs/adr/0016) against the pinned
WP-CLI 2.11.0 phar.

Each case is a list of invocations run in order on the reference
(`wp --path=<reference site> ...`) and on the target
(`wprs wp --config=<target config> --path=<checkout> ...`). A case passes
when every invocation's stdout, stderr and exit code are identical and the
whole-database snapshot comparison passes afterwards. Nothing is
normalised. The reference is saved before the suite and restored after it;
a case whose databases differ re-transfers the reference before the next.
All mutation is restricted to the named disposable fixture databases.
"""

import json
import subprocess

# (case name, [invocation]); an invocation is an argv list or
# {'argv': [...], 'stdin': text}.
CASES = [
    ('option:usage', [['option'], ['option', 'get'], ['option', 'update'], ['option', 'delete'],
                      ['option', 'add'], ['option', 'set-autoload', 'blogname'], ['option', 'gte', 'x'],
                      ['option', 'foo']]),
    ('option:get', [['option', 'get', 'blogname'], ['option', 'get', 'blogname', '--format=json'],
                    ['option', 'get', 'wprs_fixture_ids'], ['option', 'get', 'wprs_fixture_ids', '--format=json'],
                    ['option', 'get', 'wprs_fixture_ids', '--format=var_export'],
                    ['option', 'get', 'posts_per_page'], ['option', 'get', 'posts_per_page', '--format=json'],
                    ['option', 'get', 'home'], ['option', 'get', 'home', '--format=json'],
                    ['option', 'get', 'sticky_posts'], ['option', 'get', 'wprs_missing_option'],
                    ['option', 'get', 'blogname', '--format'], ['option', 'get', 'blogname', '--format=xml'],
                    ['option', 'get', 'blogname', '--formt=json'], ['option', 'get', 'blogname', 'extra'],
                    ['option', 'get', 'blogname', '--quiet'], ['option', 'get', 'wprs_missing_option', '--quiet']]),
    ('option:add', [['option', 'add', 'harness_cli_plain', 'plain <b>value</b> & "quotes"'],
                    ['option', 'add', 'harness_cli_plain', 'again'],
                    ['option', 'get', 'harness_cli_plain'],
                    ['option', 'add', 'harness_cli_json', '{"a":[1,2,{"b":null}],"c":"it\'s \\\\ here","d":true}',
                     '--format=json', '--autoload=no'],
                    ['option', 'get', 'harness_cli_json'], ['option', 'get', 'harness_cli_json', '--format=json'],
                    ['option', 'get-autoload', 'harness_cli_json'],
                    ['option', 'add', 'harness_cli_list', '[3,"x",false]', '--format=json', '--autoload=off'],
                    ['option', 'get', 'harness_cli_list'],
                    ['option', 'add', 'harness_cli_bad', '{nope', '--format=json'],
                    ['option', 'add', 'harness_cli_null', 'null', '--format=json'],
                    {'argv': ['option', 'add', 'harness_cli_stdin'], 'stdin': 'from\nstdin\n'},
                    ['option', 'get', 'harness_cli_stdin'],
                    ['option', 'add', 'harness_cli_quiet', 'q', '--quiet'],
                    ['option', 'add', 'harness_cli_bad_autoload', 'x', '--autoload=maybe']]),
    ('option:update', [['option', 'update', 'blogdescription', 'A new tagline'],
                       ['option', 'update', 'blogdescription', 'A new tagline'],
                       ['option', 'set', 'blogdescription', 'Through the alias'],
                       ['option', 'update', 'blogdescription', 'Through the alias', '--autoload=on'],
                       ['option', 'update', 'posts_per_page', '7'],
                       ['option', 'update', 'posts_per_page', 'seven'],
                       ['option', 'update', 'harness_cli_new', 'created by update'],
                       ['option', 'get-autoload', 'harness_cli_new'],
                       ['option', 'update', 'harness_cli_new', '{"k":"v"}', '--format=json', '--autoload=off'],
                       ['option', 'get', 'harness_cli_new'],
                       ['option', 'get-autoload', 'harness_cli_new'],
                       {'argv': ['option', 'update', 'harness_cli_stdin'], 'stdin': 'piped'},
                       ['option', 'update', 'harness_cli_x', 'y', '--format=xml'],
                       ['option', 'update', 'harness_cli_x', 'y', '--autoload=maybe']]),
    ('option:autoload', [['option', 'get-autoload', 'blogname'], ['option', 'get-autoload', 'wprs_missing_option'],
                         ['option', 'set-autoload', 'blogname', 'on'],
                         ['option', 'set-autoload', 'blogname', 'off'],
                         ['option', 'get-autoload', 'blogname'],
                         ['option', 'set-autoload', 'blogname', 'yes'],
                         ['option', 'get-autoload', 'blogname'],
                         ['option', 'set-autoload', 'wprs_missing_option', 'on'],
                         ['option', 'set-autoload', 'blogname', 'maybe']]),
    ('option:delete', [['option', 'add', 'harness_cli_gone', 'x'],
                       ['option', 'delete', 'harness_cli_gone', 'wprs_missing_option', 'harness_cli_gone'],
                       ['option', 'get', 'harness_cli_gone'],
                       ['option', 'delete', 'wprs_missing_option', '--quiet']]),
]


def cases(native, root, local, binary, config, selected, fetch):
    prefix = 'cli:'
    wanted = [(name, steps) for name, steps in CASES
              if selected is None or selected in ('cli', prefix + name)]
    if not wanted:
        return []
    pristine = local / 'cli-fixture-checkpoint.json'
    state = local / 'cli-state-check.json'
    checkpoint_php = str(root / 'harness/php/rest-write-state.php')
    snapshot_php = str(root / 'harness/php/snapshot.php')
    cache = local / 'opcache'
    cache.mkdir(exist_ok=True)

    def snapshot(mode):
        native.wp('eval-file', snapshot_php, mode, str(state))
        result = json.loads(state.read_text())
        if mode == 'transfer' and not result['passed']:
            raise RuntimeError('CLI fixture transfer differs')
        return result

    def invoke(command, step):
        argv, stdin = (step['argv'], step['stdin']) if isinstance(step, dict) else (step, '')
        result = subprocess.run([str(x) for x in command + argv], input=stdin, text=True,
                                capture_output=True, timeout=120, cwd=root)
        return {'stdout': result.stdout, 'stderr': result.stderr, 'exit': result.returncode}

    reference = [native.PHP, '-d', 'opcache.enable_cli=1', '-d', f'opcache.file_cache={cache}',
                 '-d', 'opcache.file_cache_only=1', native.WP, f'--path={native.SITE}']
    target = [binary, 'wp', f'--config={config}', f'--path={root}']
    rows = []
    native.wp('eval-file', checkpoint_php, 'save', str(pristine))
    try:
        snapshot('transfer')
        for name, steps in wanted:
            differences = []
            for step in steps:
                want, got = invoke(reference, step), invoke(target, step)
                if want != got:
                    differences.append({'invocation': step, 'reference': want, 'wprs': got})
            database = snapshot('compare')
            if not database['passed']:
                differences.append({'database': database})
                snapshot('transfer')
            rows.append({'id': prefix + name, 'kind': 'cli', 'passed': not differences,
                         'programs': len(steps), 'differences': differences})
    finally:
        native.wp('eval-file', checkpoint_php, 'restore', str(pristine))
        snapshot('transfer')
        state.unlink(missing_ok=True)
    return rows
