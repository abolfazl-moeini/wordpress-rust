#!/usr/bin/env python3
"""Compare ledger Rust pointers with the linked app and harness binaries."""
import argparse
from collections import Counter, defaultdict
from dataclasses import asdict, dataclass
from functools import cache
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib

import ports_store

ROOT = ports_store.ROOT
IDENT = r'[A-Za-z_]\w*'
PATH = rf'{IDENT}(?:::{IDENT})*'
FILE_POINTER = re.compile(rf'([\w./-]+\.rs)(?:::(?P<item>{PATH}))?')
RUST_POINTER = re.compile(rf'([\w-]+)(?:::{PATH})?')
MODULE_DECL = re.compile(
    rf'(?m)^[ \t]*(?P<attrs>(?:#\[[^\]]*\]\s*)*)'
    rf'(?:pub(?:\([^)]*\))?\s+)?mod\s+(?P<name>{IDENT})\s*;'
)
PATH_ATTR = re.compile(r'#\[\s*path\s*=\s*"([^"]+)"\s*\]')
FN_DECL = re.compile(
    rf'(?m)^[ \t]*(?P<attrs>(?:#\[[^\]]*\]\s*)*)'
    rf'(?:pub(?:\([^)]*\))?\s+)?(?P<qualifiers>(?:(?:const|async|unsafe)\s+)*)'
    rf'fn\s+(?P<name>{IDENT})\s*(?P<suffix>[<(])'
)
NAMED_DECL = re.compile(rf'(?m)^[ \t]*(?:pub(?:\([^)]*\))?\s+)?'
                        rf'(?:const|static|struct|enum|union|type|trait)\s+(?:mut\s+)?({IDENT})\b')
# Anchor at the *owner*. A name in another item's generic arguments is not
# that item's text symbol. Inherent impls demangle as <Type>::method.
FREE_SYMBOL = re.compile(rf'^({PATH})(?=$|::<|::\{{|\.)')
METHOD_OWNER = re.compile(rf'^<({PATH})(?=[<>])')
METHOD_NAME = re.compile(rf'::({IDENT})(?=$|::<|::\{{|\.)')


def cargo_metadata(root):
    return json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--locked', '--no-deps', '--format-version', '1'],
        cwd=root, text=True,
    ))


class Sources:
    """Map source files to the modules that declare them, including #[path]."""

    def __init__(self, root, metadata):
        self.root = root.resolve()
        self.modules = defaultdict(set)
        self.files = defaultdict(set)
        self.aliases = defaultdict(set)
        self.text = {}
        for package in metadata['packages']:
            for target in package['targets']:
                if not set(target['kind']) & {'bin', 'lib', 'proc-macro'}:
                    continue
                path = Path(target['src_path']).resolve()
                if path.is_relative_to(self.root):
                    self.add(target['name'].replace('-', '_'), path, path.parent, path.parent)
        profile = tomllib.loads((root / 'Cargo.toml').read_text()).get('profile', {}).get('dev', {})
        self.optimized = {name.replace('-', '_') for name, config in profile.get('package', {}).items()
                          if config.get('opt-level', 0) != 0}
        if profile.get('opt-level', 0) != 0:
            self.optimized.add('*')

    def add(self, module, path, children, source_root):
        path = path.resolve()
        if path in self.modules[module] or not path.is_file() or not path.is_relative_to(self.root):
            return
        self.modules[module].add(path)
        self.files[path].add(module)
        # Resolve the pre-relocation Rust source layout by the declared module
        # path. An existing physical file always takes precedence.
        parts = module.split('::')[1:]
        if parts:
            conventional = source_root.joinpath(*parts)
            if path.name == 'mod.rs':
                conventional /= 'mod.rs'
            else:
                conventional = conventional.with_suffix('.rs')
            self.aliases[conventional].add(module)
        if path not in self.text:
            self.text[path] = path.read_text()
        for decl in MODULE_DECL.finditer(self.text[path]):
            name = decl['name']
            if attr := PATH_ATTR.search(decl['attrs']):
                child = path.parent / attr[1]
                child_dir = child.parent
            else:
                child = children / f'{name}.rs'
                child_dir = children / name
                if not child.is_file():
                    child = child_dir / 'mod.rs'
            self.add(f'{module}::{name}', child, child_dir, source_root)

    def pointer(self, rust):
        """Return (candidate item paths, module-only paths) for strict pointers."""
        if match := FILE_POINTER.fullmatch(rust):
            path = (self.root / match[1]).resolve()
            modules = self.files.get(path) if path.is_file() else self.aliases.get(path)
            if not modules:
                return (), ()
            if match['item']:
                return tuple(f'{module}::{match["item"]}' for module in modules), ()
            return (), tuple(modules)
        if not RUST_POINTER.fullmatch(rust):
            return (), ()
        first, sep, rest = rust.partition('::')
        path = first.replace('-', '_') + sep + rest
        if first == 'crate' or f'wprs::{first}' in self.modules:
            path = f'wprs::{rest}' if first == 'crate' else f'wprs::{path}'
        if path.startswith('wp_admin::screens::'):
            path = 'wprs::admin::' + path.removeprefix('wp_admin::screens::')
        if path in self.modules:
            return (), (path,)
        return (path,), ()

    def declaring_module(self, item):
        # For Foo::method, find the module that owns Foo. The linker name
        # identifies the item, while the module graph identifies its source.
        owner, _, _ = item.rpartition('::')
        while owner:
            if owner in self.modules:
                return owner
            owner, _, _ = owner.rpartition('::')
        return None

    @cache
    def declarations(self, path):
        functions = defaultdict(list)
        for decl in FN_DECL.finditer(self.text[path]):
            functions[decl['name']].append(decl)
        return functions, set(NAMED_DECL.findall(self.text[path]))

    def knows_item(self, paths, name):
        return any(any(name in group for group in self.declarations(path)) for path in paths)

    def can_reject(self, item, paths, name):
        crate, _, _ = item.partition('::')
        if crate in self.optimized or '*' in self.optimized or len(paths) != 1:
            return False
        path, = paths
        functions, _ = self.declarations(path)
        declarations = functions.get(name, ())
        if len(declarations) != 1:
            return False
        decl = declarations[0]
        return (decl['suffix'] == '(' and 'async' not in decl['qualifiers']
                and not re.search(r'\b(?:inline|cfg_attr)\b', decl['attrs']))


def lexical_symbol(symbol):
    """Return (item path, exact non-generic text symbol), skipping trait impls."""
    # nm/c++filt on Mach-O may preserve the platform's leading underscore.
    if symbol.startswith('_wprs') or symbol.startswith('_<'):
        symbol = symbol[1:]
    if match := FREE_SYMBOL.match(symbol):
        return match[1], match.end() == len(symbol)
    if owner := METHOD_OWNER.match(symbol):
        end = owner.end()
        if symbol[end] == '<':
            depth = 0
            for index in range(end, len(symbol)):
                if symbol[index] == '<':
                    depth += 1
                elif symbol[index] == '>' and symbol[index - 1] != '-':
                    depth -= 1
                    if depth == 0:
                        end = index + 1
                        break
        if symbol[end:end + 1] == '>' and (method := METHOD_NAME.match(symbol, end + 1)):
            plain = end == owner.end() and method.end() == len(symbol)
            return f'{owner[1]}::{method[1]}', plain
    return None


class Symbols:
    def __init__(self, demangled, workspace_crates):
        self.items = set()
        self.plain = set()
        self.modules = set()
        for symbol in demangled:
            if not (item := lexical_symbol(symbol)):
                continue
            name, plain = item
            if name.partition('::')[0] not in workspace_crates:
                continue
            self.items.add(name)
            if plain:
                self.plain.add(name)
            while '::' in name:
                name = name.rsplit('::', 1)[0]
                self.modules.add(name)

    @classmethod
    def read(cls, binary, workspace_crates):
        raw = subprocess.check_output(['nm', '-P', str(binary)], text=True)
        names = [fields[0] for line in raw.splitlines()
                 if len(fields := line.split()) >= 3 and fields[1] in ('T', 't', 'W')
                 and fields[0].startswith(('_R', '__R'))]
        output = subprocess.run(['c++filt'], input='\n'.join(names), text=True,
                                capture_output=True, check=True).stdout
        return cls(output.splitlines(), workspace_crates)


@dataclass(frozen=True)
class Finding:
    status: str
    detail: str
    reject: bool = False


def classify(rust, sources, full, app):
    items, modules = sources.pointer(rust.strip())
    if modules:
        if len(modules) > 1:
            return Finding('unresolvable', 'file is declared in multiple Rust modules')
        module, = modules
        if module not in full.modules:
            return Finding('not-checked', f'{module} has no identifiable text symbols in the full build')
        if module not in app.modules:
            return Finding('module-absent', f'{module} has no app text symbols; pointer names no item')
        return Finding('not-checked', f'{module} has app text symbols; pointer names no item')
    if len(items) != 1:
        return Finding('unresolvable', 'expected one unambiguous Rust path or file pointer')
    item, = items
    if item in app.items:
        return Finding('item-present', item)
    module = sources.declaring_module(item)
    paths = sources.modules.get(module, ())
    name = item.rsplit('::', 1)[-1]
    if item in full.plain and sources.can_reject(item, paths, name):
        status = 'item-absent' if module in app.modules else 'module-absent'
        return Finding(status, item, reject=True)
    if item in full.items or sources.knows_item(paths, name):
        return Finding('not-checked', f'no conclusive app text symbol for {item}')
    return Finding('unresolvable', f'no matching item declaration or text symbol for {item}')


def build_binaries(root, metadata, full_binary=None):
    target = Path(metadata['target_directory'])
    # Separate final artifacts while sharing Cargo's intermediate cache.
    if 'build_directory' not in metadata:
        raise RuntimeError('the reachability build needs Cargo metadata with a shared build directory')
    env = {**os.environ, 'CARGO_BUILD_BUILD_DIR': metadata['build_directory']}
    command = ['cargo', 'build', '--locked', '--bin', 'wprs']
    if full_binary is None:
        subprocess.run(command, cwd=root, env=env, check=True)
        full_binary = target / 'debug/wprs'
    app_target = target / 'reachability'
    subprocess.run(command + ['--no-default-features', '--target-dir', str(app_target)],
                   cwd=root, env=env, check=True)
    return full_binary, app_target / 'debug/wprs'


def active_claim(port):
    return bool(port['cases']) and 'unverified' not in port


def audit(root=ROOT, *, full_binary=None):
    metadata = cargo_metadata(root)
    full_binary, app_binary = build_binaries(root, metadata, full_binary)
    sources = Sources(root, metadata)
    crates = {path.partition('::')[0] for path in sources.modules}
    full = Symbols.read(full_binary, crates)
    app = Symbols.read(app_binary, crates)
    if ('wprs::vectors::run' not in full.items or 'wprs::vectors::run' in app.items
            or 'wprs::serve' not in app.items or 'wprs::serve' not in full.items):
        raise RuntimeError('expected app and harness symbols missing or mixed; check nm, c++filt and the builds')
    entries = ports_store.load(root)
    findings = {key: classify(port['rust'], sources, full, app) for key, port in entries.items()
                if not key.startswith('cli-command:')}
    return entries, findings


def summarize(entries, findings, *, enforce):
    for label, group in (
        ('Claims with cited cases', [f for key, f in findings.items() if active_claim(entries[key])]),
        ('Other non-WP-CLI entries', [f for key, f in findings.items() if not active_claim(entries[key])]),
    ):
        summary = ', '.join(f'{status} {n}' for status, n in sorted(Counter(f.status for f in group).items()))
        print(f'{label}: {summary}; proven absent {sum(f.reject for f in group)}')
    if enforce:
        invalid = [f'{key}: {finding.detail}' for key, finding in findings.items()
                   if finding.reject and active_claim(entries[key])]
        if invalid:
            print('Named Rust symbols present only in the harness build:', file=sys.stderr)
            print('\n'.join(invalid), file=sys.stderr)
            return 1
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='reject claims with a proven missing item')
    parser.add_argument('--output', type=Path, help='write per-entry findings as JSON')
    args = parser.parse_args()
    entries, findings = audit()
    if args.output:
        args.output.write_text(json.dumps({key: asdict(f) for key, f in findings.items()}, indent=2) + '\n')
    return summarize(entries, findings, enforce=args.check)


if __name__ == '__main__':
    sys.exit(main())
