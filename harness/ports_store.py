#!/usr/bin/env python3
"""The port ledger: which Rust code ports each pinned PHP symbol, and which cases verify it.

The ledger lives in one JSON file per PHP source under `harness/ports/`, at the
source's own path: entries for `wp-includes/class-wp-query.php` are in
`harness/ports/wp-includes/class-wp-query.php.json` (a directory source such as
`wp-includes/rest-api/` uses `harness/ports/wp-includes/rest-api/_directory.json`). A key is
`<kind>:<source>:<name>`, and the file is chosen by `<source>`, so two lanes
only touch the same file when they port the same PHP file.

A legacy `harness/ports.json` (one big object) is still read if present, so old
checkouts and harness tests keep working. A key may appear only once.

Usage:
  python3 harness/ports_store.py split
      Move every entry of harness/ports.json into harness/ports/ and delete it.
  python3 harness/ports_store.py migrate-merge
      During a `git merge origin/main` that conflicts on harness/ports.json
      (your branch edited it, main split it): moves only the entries your branch
      added or changed since the merge base into harness/ports/, unioning case
      lists and keeping your `rust` value and any unverified reason. It then
      removes harness/ports.json.
  python3 harness/ports_store.py check
      Check ledger placement and verification claims.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEGACY = 'harness/ports.json'
DIRECTORY = 'harness/ports'

# Reviewed modules with callers confined to harness code (possibly via each
# other). Remove a module here when wiring it into a production path.
HARNESS_ONLY_MODULES = {
    'ability_categories',
    'core_final_remaining_classes_hooks_api',
    'core_pointers_events_importer_cache_http_nav_phpass_hook_api',
    'core_snoopy_lists_viewcfg_error_health_api',
    'core_speculation_cache_http_fatal_debug_privacy_regex_interactivity_api',
    'font_collections_controller',
    'l10n_classes_api',
    'l10n_core_api',
    'list_tables_diff_atom_api',
    'ms_admin_and_list_tables_api',
    'ms_deprecated_network_hooks_api',
    'ms_functions_api',
    'ms_site_network_blogs_load_constants_api',
    'navigation_fallback_controller',
    'rest_plugins_apppass_fonts_api',
    'rest_templates_styles_comments_users_api',
    'simplepie_extras_api',
    'url_details_controller',
    'view_config_controller',
    'wp_automatic_updater',
    'wp_network',
    'wp_network_query',
    'wp_site',
    'wp_site_query',
}
RUST_PATH = re.compile(r'[\w./-]+\.rs\b')
RUST_MODULE = re.compile(r'wprs[-_]rest::ability_categories\b')

# The handler suites fabricate or reimplement the PHP path. The multisite
# suites do not compare enabled multisite. The mixed suites below have
# behavioral probes for other PHP sources.
NON_BEHAVIOR_CASES = {
    'taxonomy-api:custom-update-action',
    'taxonomy-api:generate-password-ajax',
    'taxonomy-api:ms-admin-and-list-tables',
    'taxonomy-api:ms-deprecated-network-hooks',
    'taxonomy-api:ms-functions',
    'taxonomy-api:ms-site-network-blogs-load-constants',
}
EXISTENCE_ONLY_SOURCES = {
    'taxonomy-api:list-tables-diff-atom': {
        'wp-admin/includes/class-wp-comments-list-table.php',
        'wp-admin/includes/class-wp-plugins-list-table.php',
    },
    'taxonomy-api:core-snoopy-lists-viewcfg-error-health': {
        'wp-admin/includes/class-wp-plugin-install-list-table.php',
        'wp-admin/includes/class-wp-site-health-auto-updates.php',
        'wp-admin/includes/class-wp-users-list-table.php',
    },
    'taxonomy-api:core-pointers-events-importer-cache-http-nav-phpass-hook': {
        'wp-admin/includes/class-wp-community-events.php',
        'wp-admin/includes/class-wp-internal-pointers.php',
    },
    'taxonomy-api:core-speculation-cache-http-fatal-debug-privacy-regex-interactivity': {
        'wp-admin/includes/class-wp-debug-data.php',
        'wp-admin/includes/class-wp-privacy-policy-content.php',
    },
}


def source_of(key):
    parts = key.split(':', 2)
    if len(parts) != 3 or not parts[1]:
        raise ValueError(f'Malformed port key: {key!r}')
    return parts[1]


def file_for(key, root=ROOT):
    source = source_of(key)
    # A directory source (`wp-includes/rest-api/`, for REST routes) gets
    # `_directory.json` inside that directory.
    name = f'{source}_directory.json' if source.endswith('/') else f'{source}.json'
    return Path(root) / DIRECTORY / name


def load(root=ROOT):
    """Every ledger entry: legacy ports.json plus harness/ports/**/*.json."""
    root = Path(root)
    entries, origin = {}, {}
    sources = []
    if (root / LEGACY).exists():
        sources.append(root / LEGACY)
    if (root / DIRECTORY).is_dir():
        sources.extend(sorted((root / DIRECTORY).rglob('*.json')))
    for path in sources:
        for key, value in json.loads(path.read_text()).items():
            if key in entries:
                raise RuntimeError(f'Port key {key!r} is in both {origin[key]} and {path.relative_to(root)}')
            entries[key] = value
            origin[key] = path.relative_to(root)
    return entries


def write_file(path, entries):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(dict(sorted(entries.items())), indent=2, ensure_ascii=False) + '\n')


def store(updates, root=ROOT, merge=False):
    """Write per-source entries, retaining unverified reasons. merge=True unions cases."""
    by_file = {}
    for key, value in updates.items():
        by_file.setdefault(file_for(key, root), {})[key] = value
    for path, items in by_file.items():
        current = json.loads(path.read_text()) if path.exists() else {}
        for key, value in items.items():
            if merge and key in current:
                cases = list(current[key].get('cases', []))
                cases += [c for c in value.get('cases', []) if c not in cases]
                value = {**current[key], **value, 'cases': cases}
            if key in current and 'unverified' in current[key] and 'unverified' not in value:
                value = {**value, 'unverified': current[key]['unverified']}
            current[key] = value
        write_file(path, current)


def split(root=ROOT):
    root = Path(root)
    legacy = root / LEGACY
    entries = json.loads(legacy.read_text())
    store(entries, root)
    legacy.unlink()
    print(f'split {len(entries)} entries into {DIRECTORY}/')


def git(*args):
    return subprocess.run(['git', *args], cwd=ROOT, text=True, capture_output=True, check=True).stdout


def migrate_merge():
    legacy = ROOT / LEGACY
    if not legacy.exists():
        print('nothing to migrate: harness/ports.json is absent')
        return
    ours = json.loads(git('show', f'HEAD:{LEGACY}'))
    base_sha = git('merge-base', 'HEAD', 'MERGE_HEAD').strip()
    try:
        base = json.loads(git('show', f'{base_sha}:{LEGACY}'))
    except subprocess.CalledProcessError:
        base = {}
    changed = {k: v for k, v in ours.items() if base.get(k) != v}
    store(changed, ROOT, merge=True)
    legacy.unlink()
    subprocess.run(['git', 'rm', '-q', '--cached', LEGACY], cwd=ROOT, check=False)
    subprocess.run(['git', 'add', DIRECTORY], cwd=ROOT, check=True)
    print(f'moved {len(changed)} changed entr{"y" if len(changed) == 1 else "ies"} from {LEGACY} into {DIRECTORY}/')


def verification_issue(key, port, case_ids, outside_report=()):
    if 'unverified' in port:
        reason = port['unverified']
        if not isinstance(reason, str) or not reason.strip():
            return 'unverified must be a nonempty reason'
        return None

    cases = port['cases']
    if not cases:
        return None
    if case_ids is not None:
        missing = [case for case in cases if case not in case_ids and not case.startswith(outside_report)]
        if missing:
            return f'case IDs absent from the smoke report: {", ".join(missing)}'
    kind, source, _ = key.split(':', 2)
    if all(case in NON_BEHAVIOR_CASES or source in EXISTENCE_ONLY_SOURCES.get(case, ())
           or (kind == 'hook' and case == 'taxonomy-api:core-final-remaining-classes-hooks')
           for case in cases):
        return 'cited cases do not compare behavior for this symbol'

    rust = port['rust']
    paths = RUST_PATH.findall(rust)
    if paths and all(Path(path).stem in HARNESS_ONLY_MODULES
                     or path.startswith(('src/checks/', 'src/vectors/'))
                     for path in paths):
        return 'cited Rust module is only used by the harness'
    if not paths and RUST_MODULE.match(rust):
        return 'cited Rust module is only used by the harness'
    return None


def check(root=ROOT, *, case_ids=None, outside_report=()):
    entries = load(root)
    root = Path(root)
    if (root / DIRECTORY).is_dir():
        for path in sorted((root / DIRECTORY).rglob('*.json')):
            for key in json.loads(path.read_text()):
                if file_for(key, root) != path:
                    raise RuntimeError(f'{key!r} belongs in {file_for(key, root).relative_to(root)}, '
                                       f'not {path.relative_to(root)}')
    if case_ids is not None:
        case_ids = set(case_ids)
    problems = []
    for key, port in entries.items():
        if issue := verification_issue(key, port, case_ids, outside_report):
            problems.append(f'{key}: {issue}')
    if problems:
        raise RuntimeError('Invalid ledger claims:\n' + '\n'.join(problems))
    print(f'ports ok: {len(entries)} entries')


if __name__ == '__main__':
    command = sys.argv[1] if len(sys.argv) > 1 else 'check'
    {'split': split, 'migrate-merge': migrate_merge, 'check': check}[command]()
