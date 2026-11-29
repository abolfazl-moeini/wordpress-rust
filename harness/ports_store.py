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
      lists and keeping your `rust` value, then removes harness/ports.json.
  python3 harness/ports_store.py check
      Load the whole ledger and fail on duplicate keys or misplaced entries.
"""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEGACY = 'harness/ports.json'
DIRECTORY = 'harness/ports'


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
    """Write entries into their per-source files. merge=True unions case lists."""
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


def check(root=ROOT):
    entries = load(root)
    root = Path(root)
    if (root / DIRECTORY).is_dir():
        for path in sorted((root / DIRECTORY).rglob('*.json')):
            for key in json.loads(path.read_text()):
                if file_for(key, root) != path:
                    raise RuntimeError(f'{key!r} belongs in {file_for(key, root).relative_to(root)}, '
                                       f'not {path.relative_to(root)}')
    print(f'ports ok: {len(entries)} entries')


if __name__ == '__main__':
    command = sys.argv[1] if len(sys.argv) > 1 else 'check'
    {'split': split, 'migrate-merge': migrate_merge, 'check': check}[command]()
