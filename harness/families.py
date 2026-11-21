"""Fixture families and the settings matrix (SPEC.md §11.1 and §11.2).

`smoke` is the small hand-built fixture that `./harness/run quick` uses. The
`unit` and `scale` families are larger content sets with an HTTP corpus that is
generated from the fixture itself, under each settings variant below. They run
in their own harness instance (see instance.py):

    WPRS_FAMILY=unit ./harness/run full
    WPRS_FAMILY=scale ./harness/run full
    WPRS_FAMILY=unit ./harness/run case http:postname:post:1-hello-world
"""
from live_clock import align_live_clock
import multiprocessing
from contextlib import contextmanager
import hashlib
import json
import os
import shutil
import subprocess
import time
import urllib.error
import urllib.request
import zipfile

import instance

THEME = 'twentytwentyfive'
BASE = {'permalink_structure': '', 'category_base': '', 'tag_base': '', 'timezone': 'UTC', 'locale': '', 'theme': THEME, 'front': 'posts'}
PRETTY = dict(BASE, permalink_structure='/%postname%/')
# Each permalink structure WordPress offers, a custom one with changed bases,
# non-UTC timezones on both sides of UTC, a static front page, two non-English
# locales (one right-to-left) and each bundled block theme.
VARIANTS = {
    'unit': [
        dict(BASE, name='plain'),
        dict(PRETTY, name='postname', timezone='Australia/Perth'),
        dict(BASE, name='day-name', permalink_structure='/%year%/%monthnum%/%day%/%postname%/', timezone='America/New_York'),
        dict(BASE, name='month-name', permalink_structure='/%year%/%monthnum%/%postname%/'),
        dict(BASE, name='numeric', permalink_structure='/archives/%post_id%'),
        dict(BASE, name='custom', permalink_structure='/blog/%category%/%postname%/', category_base='topics', tag_base='labels'),
        dict(PRETTY, name='static-front', front='page'),
        dict(PRETTY, name='locale-de', locale='de_DE', timezone='Europe/Berlin'),
        dict(PRETTY, name='locale-ar', locale='ar'),
        dict(PRETTY, name='theme-2024', theme='twentytwentyfour'),
        dict(PRETTY, name='theme-2023', theme='twentytwentythree'),
        # Classic-style theme (ADR 0014): Twenty Twenty-One, pinned below.
        dict(PRETTY, name='theme-2021', theme='twentytwentyone'),
    ],
    'scale': [dict(PRETTY, name='postname')],
}
# Rows per content kind (posts, pages, terms, users, dates...) requested by
# default, evenly spaced. About 700 requests per unit variant. Set
# WPRS_CORPUS_LIMIT=0 to request every row: about 1,900 per unit variant and
# 36,000 for scale, at roughly ten requests a second against the PHP server.
DEFAULT_LIMIT = {'unit': 25, 'scale': 60}
DOWNLOADS = {
    'themeunittestdata.wordpress.xml': 'https://raw.githubusercontent.com/WordPress/theme-test-data/b47acf980696897936265182cb684dca648476c7/themeunittestdata.wordpress.xml',
    'wordpress-importer.0.9.7.zip': 'https://downloads.wordpress.org/plugin/wordpress-importer.0.9.7.zip',
    # The classic theme compared against its Rust port (ADR 0014). Only the
    # test reference downloads it; the product never contacts wordpress.org.
    'twentytwentyone.2.9.zip': 'https://downloads.wordpress.org/theme/twentytwentyone.2.9.zip',
}
CLASSIC_THEMES = ('twentytwentyone.2.9.zip',)
DIFF_LIMIT = 4000
# Read-only corpus requests are independent, so both servers answer several at
# once. Results keep corpus order. WPRS_HTTP_WORKERS=1 restores serial runs.
HTTP_WORKERS = max(1, int(os.environ.get('WPRS_HTTP_WORKERS', '8')))


def download(runner, name):
    """Fetch a pinned fixture input once and verify it against the recorded hash."""
    target = instance.SHARED / 'downloads' / name
    pins = {}
    for line in (runner.ROOT / 'harness/native-downloads.sha256').read_text().splitlines():
        digest, path = line.split()
        pins[path.rsplit('/', 1)[-1]] = digest
    if not target.exists():
        target.parent.mkdir(parents=True, exist_ok=True)
        partial = target.with_suffix(target.suffix + '.part')
        with urllib.request.urlopen(DOWNLOADS[name], timeout=120) as response, partial.open('wb') as output:
            shutil.copyfileobj(response, output)
        partial.rename(target)
    if hashlib.sha256(target.read_bytes()).hexdigest() != pins[name]:
        raise RuntimeError(f'{name} does not match harness/native-downloads.sha256; delete it and retry')
    return target


def prepare(runner):
    """Build this family's content on the instance's own reference site. Idempotent."""
    native = runner.native
    runner.execute([runner.ROOT / 'harness/native', 'start'])
    runner.target_config()
    if instance.FAMILY == 'unit':
        if native.wp('option', 'get', 'wprs_unit_wxr', check_missing=True) != '1':
            # The official theme unit test data, imported by the WordPress
            # Importer. The plugin exists only for this step: the reference is
            # compared with no plugins installed, as SPEC.md §2.2 requires.
            xml = download(runner, 'themeunittestdata.wordpress.xml')
            plugin = native.SITE / 'wp-content/plugins/wordpress-importer'
            try:
                with zipfile.ZipFile(download(runner, 'wordpress-importer.0.9.7.zip')) as archive:
                    archive.extractall(native.SITE / 'wp-content/plugins')
                native.wp('plugin', 'activate', 'wordpress-importer')
                print(native.wp('import', str(xml), '--authors=create', '--skip=attachment', '--quiet') or 'theme unit test data imported')
            finally:
                subprocess.run([native.PHP, native.WP, f'--path={native.SITE}', 'plugin', 'deactivate', 'wordpress-importer'], capture_output=True)
                shutil.rmtree(plugin, ignore_errors=True)
            native.wp('option', 'update', 'wprs_unit_wxr', '1', '--autoload=no')
        locales = sorted({v['locale'] for v in VARIANTS['unit'] if v['locale']})
        # The reference blocks external hosts (ADR 0015). Listing and
        # installing language packs are the one setup step that may reach the
        # language-pack hosts: the mu-plugin stands down for WPRS_FIXTURE_SETUP
        # and WP_ACCESSIBLE_HOSTS lets WP_Http through.
        allow = '--exec=define("WP_ACCESSIBLE_HOSTS", "api.wordpress.org,downloads.wordpress.org");'
        os.environ['WPRS_FIXTURE_SETUP'] = '1'
        try:
            installed = native.wp(allow, 'language', 'core', 'list', '--status=installed', '--field=language').split()
            missing = [locale for locale in locales if locale not in installed]
            if missing:
                # Language packs come from wordpress.org. Only the test reference
                # downloads them; the product never contacts that service.
                print(native.wp(allow, 'language', 'core', 'install', *missing))
        finally:
            del os.environ['WPRS_FIXTURE_SETUP']
    if instance.FAMILY == 'unit':
        # Pinned classic themes are unpacked into the reference only; switch_theme
        # in variant.php activates them per variant.
        for name in CLASSIC_THEMES:
            with zipfile.ZipFile(download(runner, name)) as archive:
                archive.extractall(native.SITE / 'wp-content/themes')
    print(native.wp('eval-file', str(runner.ROOT / f'harness/php/fixtures-{instance.FAMILY}.php')))


@contextmanager
def rust_server(runner):
    native = runner.native
    native.available(instance.ports()[1])
    # The smoke family keeps pool_max = 1 to test connection reuse. Family
    # corpora are read-only and run in parallel, so their server gets as many
    # workers and connections as there are parallel requests.
    config = runner.LOCAL / 'wprs-family.toml'
    config.write_text(runner.target_config().read_text().replace('pool_max = 1', f'pool_max = {HTTP_WORKERS}', 1))
    with (runner.LOCAL / 'wprs.log').open('w') as log:
        server = subprocess.Popen([str(runner.BINARY), 'serve', '--config', str(config),
                                   '--root', str(native.SITE),
                                   '--listen', instance.wprs_listen(), '--workers', str(HTTP_WORKERS)],
                                  cwd=runner.ROOT, stdout=log, stderr=log)
        try:
            for _ in range(200):
                if server.poll() is not None:
                    raise RuntimeError(f'Rust server exited; inspect {runner.LOCAL / "wprs.log"}')
                try:
                    if runner.fetch(instance.wprs_base(), '/__wprs/health')['status'] == 200:
                        break
                except OSError:
                    pass
                time.sleep(.05)
            else:
                raise RuntimeError('Rust server did not become ready')
            yield
        finally:
            server.terminate()
            try:
                server.wait(timeout=10)
            except subprocess.TimeoutExpired:
                server.kill()
                server.wait()


def fetch(runner, base, path):
    """runner.fetch, but bytes that are not UTF-8 (favicon.ico, a broken
    encoding) are kept as backslash escapes instead of aborting the run."""
    request = urllib.request.Request(base + path, headers={'Host': instance.HOST, 'User-Agent': 'wprs-differential/0.1'})
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), runner.NoRedirect())
    try:
        response = opener.open(request, timeout=60)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        body = response.read()
        return {'status': response.status, 'headers': list(response.headers.items()),
                'body': body.decode(response.headers.get_content_charset() or 'utf-8', errors='backslashreplace')}


def normalize(runner, response):
    """Normalise as compare.py does. A body that does not parse as its declared
    type (an empty XML feed, truncated JSON) is compared as raw text instead.
    That is stricter than parsing, never looser, and keeps one bad response
    from aborting the whole run."""
    try:
        return runner.normalized(response)
    except (ValueError, SyntaxError):
        # Without a content type compare.py keeps the body as text.
        untyped = [(k, v) for k, v in response['headers'] if k.lower() != 'content-type']
        fallback = runner.normalized({**response, 'headers': untyped})
        content_type = [v.strip() for k, v in response['headers'] if k.lower() == 'content-type']
        if content_type:
            fallback['headers']['content-type'] = content_type
        fallback['body'] = ['unparsed', response['body']]
        return fallback


def compare(runner, case, full):
    try:
        reference = normalize(runner, fetch(runner, instance.reference_base(), case['path']))
    except OSError as error:
        # The reference must always answer; anything else is a harness problem.
        raise RuntimeError(f"Reference failed for {case['id']} ({case['path']}): {error}")
    try:
        actual = normalize(runner, fetch(runner, instance.wprs_base(), case['path']))
    except (OSError, LookupError) as error:
        return {'id': case['id'], 'kind': 'http', 'passed': False, 'path': case['path'],
                'reference_status': reference['status'], 'wprs_status': None,
                'differences': [{'field': 'transport', 'diff': f'wprs response could not be read: {error}'}]}
    actual = align_live_clock(case['path'], reference, actual)
    diffs = runner.differences(reference, actual)
    if not full:
        # Suite reports keep one bounded diff per case; `case <id>` prints it all.
        diffs = [{'field': d['field'], 'diff': d['diff'][:DIFF_LIMIT]} for d in diffs[:1]]
    return {'id': case['id'], 'kind': 'http', 'passed': not diffs, 'path': case['path'],
            'reference_status': reference['status'], 'wprs_status': actual['status'], 'differences': diffs}


_WORKER = None

# Smoke state suites with a mode for a larger family: case ID -> module.
FAMILY_STATE_SUITES = {'unit': {'admin:edit-tags': 'admin_terms_check'}}


def _compare_worker(case):
    runner, full = _WORKER
    return compare(runner, case, full=full)


def run(runner, command, selected):
    """Run this instance's family: every variant, state transfer and HTTP corpus."""
    native = runner.native
    family = instance.FAMILY
    variants = VARIANTS[family]
    if selected:
        parts = selected.split(':')
        if selected in FAMILY_STATE_SUITES.get(family, {}):
            variants = []
        elif len(parts) < 2 or parts[0] not in ('http', 'state') or parts[1] not in {v['name'] for v in variants}:
            raise RuntimeError(f'Unknown case ID for the {family} family: {selected}')
        else:
            variants = [v for v in variants if v['name'] == parts[1]]
    if command in ('prepare', 'full') or native.wp('option', 'get', f'wprs_{family}_fixture', check_missing=True) is None:
        prepare(runner)
    else:
        runner.execute([runner.ROOT / 'harness/native', 'start'])
        runner.target_config()
    if command == 'prepare':
        return 0
    if command != 'case':
        runner.execute(['cargo', 'build'])
    limit = int(os.environ.get('WPRS_CORPUS_LIMIT', DEFAULT_LIMIT[family]))
    report = {'reference_version': runner.PIN['version'], 'fixture_family': family, 'corpus_limit': limit, 'cases': []}
    try:
        for variant in variants:
            name = variant['name']
            print(native.wp('eval-file', str(runner.ROOT / 'harness/php/variant.php'), json.dumps(variant)), flush=True)
            corpus_path = runner.LOCAL / f'corpus-{name}.json'
            print(native.wp('eval-file', str(runner.ROOT / 'harness/php/url-corpus.php'), str(corpus_path), name, str(limit)), flush=True)
            runner.transfer()
            if not selected or selected == f'state:{name}:fixture-transfer':
                snapshot = json.loads((runner.LOCAL / 'snapshot.json').read_text())
                report['cases'].append({'id': f'state:{name}:fixture-transfer', 'kind': 'state', **snapshot})
            # A selection ending in ':' is an ID prefix (http:custom:feed:).
            cases = [c for c in json.loads(corpus_path.read_text())['cases']
                     if not selected or c['id'] == selected or (selected.endswith(':') and c['id'].startswith(selected))]
            if not cases:
                continue
            with rust_server(runner):
                # wp-login.php responses carry time()-based cookie expiries, so
                # they run alone, after the parallel requests. Normalising and
                # diffing pages is CPU-bound Python, so the parallel part uses
                # forked worker processes rather than threads.
                serial = [i for i, c in enumerate(cases) if c['path'].startswith('/wp-login.php')]
                results = [None] * len(cases)
                parallel = [i for i in range(len(cases)) if i not in serial]
                global _WORKER
                _WORKER = (runner, bool(selected))
                with multiprocessing.get_context('fork').Pool(HTTP_WORKERS) as pool:
                    for i, result in zip(parallel, pool.map(_compare_worker, [cases[i] for i in parallel], chunksize=4)):
                        results[i] = result
                for i in serial:
                    results[i] = compare(runner, cases[i], full=bool(selected))
                for index, result in enumerate(results, 1):
                    report['cases'].append(result)
                    if index % 250 == 0:
                        print(f'  {name}: {index}/{len(cases)} requests compared', flush=True)
    finally:
        # Leave the reference in its first variant, whatever happened above.
        native.wp('eval-file', str(runner.ROOT / 'harness/php/variant.php'), json.dumps(VARIANTS[family][0]))
    # State suites that also run against this family's fixture, in the first
    # variant; each transfers and restores its own state.
    suites = [(suite, module) for suite, module in FAMILY_STATE_SUITES.get(family, {}).items()
              if not selected or selected == suite]
    if suites:
        # The target starts from the first variant, like a fresh server.
        runner.transfer()
    for suite, module in suites:
        report['cases'].extend(runner.state_suite(module, suite))
    if not report['cases']:
        raise RuntimeError('Unknown case ID: ' + str(selected))
    report['summary'] = {}
    for case in report['cases']:
        variant = case['id'].split(':')[1]
        count = report['summary'].setdefault(f"{case['kind']}:{variant}", {'passed': 0, 'failed': 0})
        count['passed' if case['passed'] else 'failed'] += 1
    path = runner.LOCAL / ('case-report.json' if selected else 'report.json')
    runner.json_write(path, report, compact=True)
    for kind, count in report['summary'].items():
        print(f"{kind}: {count['passed']} passed, {count['failed']} failed")
    failures = [c for c in report['cases'] if not c['passed']]
    if selected:
        for failure in failures[:3]:
            print(json.dumps(failure, ensure_ascii=False, indent=2))
        print('Full report:', path)
        return int(bool(failures))
    return runner.finish(report, path, complete=True)


def propose(runner):
    """Write a candidate baseline from the last report, outside the repository.

    The tracked baseline is never written by a tool: the project owner reviews
    the proposal and copies in what they accept."""
    report = json.loads((runner.LOCAL / 'report.json').read_text())
    groups = {}
    for case in report['cases']:
        if case['passed']:
            continue
        parts = case['id'].split(':')
        scope = f'{parts[1]} variant, {parts[2]} URLs' if case['kind'] == 'http' and len(parts) > 3 else case['kind']
        if case.get('wprs_status') == 501:
            reason = f'{scope}: wprs answers with an explicit HTTP 501 (not ported yet).'
        elif case['kind'] == 'http':
            reason = f'{scope}: wprs response differs from the reference.'
        else:
            reason = f'{scope}: fails.'
        groups.setdefault(reason, []).append(case['id'])
    path = runner.LOCAL / f'known-failures-proposed-{instance.FAMILY}.json'
    runner.json_write(path, {'family': instance.FAMILY,
                             'note': 'Owner-approved failing cases. The gate passes only when the failing set equals this list. '
                                     'Remove a case when it passes; adding one needs owner approval (harness/oracle_guard.py).',
                             'groups': [{'reason': reason, 'ids': sorted(ids)} for reason, ids in sorted(groups.items())]})
    print(f'{sum(len(ids) for ids in groups.values())} failing case(s) in {len(groups)} group(s) written to {path}')
    print(f'Review it, then the project owner copies it to harness/known-failures/{instance.FAMILY}.json.')
    return 0
