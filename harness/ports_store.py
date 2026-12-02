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

# Keep reviewed fallbacks for pointers the linker check cannot prove, such
# as whole modules and types. Prefer crate-qualified rules below to bare
# stems. Remove a fallback when wiring that Rust implementation into the app.
HARNESS_ONLY_MODULES = {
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
    'wp_network',
    'wp_network_query',
    'wp_site',
    'wp_site_query',
}
RUST_PATH = re.compile(r'[\w./-]+\.rs\b')
# These are separate from the older stem-based list above. Their module names
# are checked only within the reviewed crate or the server admin module.
HARNESS_ONLY_ADMIN_SCREENS = {
    'admin_bar_block_templates_api',
    'admin_deprecated_api',
    'admin_screens_remaining_hooks_api',
    'admin_template_post_hooks_api',
    'ai_client_core_api',
    'ai_client_providers_api',
    'ajax_tax_media_hooks',
    'blocks_cron_editor_hooks_api',
    'blocks_rest_revision_hooks_api',
    'blocks_view_https_speculative_api',
    'comment_hooks_api',
    'compat_cache_api',
    'core_abilities_ai_editor_recovery_token_conn_http_list_api',
    'core_adminbar_ability_recovery_deps_api',
    'custom_background',
    'customize_image',
    'customize_manager_api',
    'customize_nav_menus',
    'customize_settings_api',
    'customize_widgets_api',
    'dashboard_hooks_api',
    'dashboard_screen_api',
    'editor_hooks_api',
    'feed_connectors_api',
    'feed_formatting_hooks_api',
    'feeds_adminbar_export_hooks_api',
    'file_ops',
    'file_upload_upgrader',
    'filesystem_direct',
    'filesystem_remote',
    'final_single_hooks_api',
    'final_small_files_functions_api',
    'general_template_hooks_api',
    'getid3_modules_api',
    'http_discovery_api',
    'http_plugin_load_hooks_api',
    'includes_deprecated_part1_api',
    'includes_deprecated_part2_api',
    'list_block_upgrader_hooks_api',
    'list_table_subclasses_api',
    'load_noop_api',
    'media_hooks_widgets',
    'media_ops',
    'meta_boxes_tax_media',
    'misc_three_two_hooks_api',
    'misc_two_one_hooks_api',
    'option_meta_hooks_api',
    'pluggable_schema_misc_api',
    'pomo_api',
    'post_functions_hooks_api',
    'post_metabox_plugin_template_api',
    'psr_interfaces_api',
    'rest_ajax_plugins_hooks_api',
    'rest_posts_rss_pop3_json_api',
    'rest_remaining_controllers_api',
    'screen_post_api',
    'script_pluggable_login_hooks_api',
    'signup_ajax_rss_install_api',
    'simplepie_core_api',
    'speculative_widgets_blocks_hooks_api',
    'taxonomy_media_helpers',
    'terms_list_table',
    'text_diff_api',
    'theme_api',
    'upgrader_core_api',
    'upgrader_skins_api',
    'upgrader_skins_extra_api',
    'user_ability_template_hooks_api',
    'user_fonts_dashboard_misc_api',
    'widgets_wp_plugins_hooks_api',
}
HARNESS_ONLY_CRATE_MODULES = {
    'wprs_admin': {
        'class_ftp',
        'class_ftp_transports',
        'upgrade_legacy',
        'wp_upgrader',
    },
    'wprs_auth': {
        'sodium',
    },
    'wprs_blocks': {
        'block_objects',
    },
    'wprs_hooks': {
        'class_wp_object_cache_compat',
        'core_runtime_compat',
    },
    'wprs_html': {
        'doctype',
        'processor',
    },
    'wprs_http_client': {
        'ai_client',
        'class_wp_http_compat',
        'psr7_extra',
        'psr7_message',
        'psr7_uri',
        'simplepie',
    },
    'wprs_mail': {
        'dsn',
        'mailer_mime',
        'mailer_obj',
        'mailer_send',
        'oauth',
        'phpmailer_lib',
        'pop3',
        'smtp_state',
    },
    'wprs_media': {
        'getid3_av',
        'getid3_containers',
        'getid3_core',
        'getid3_extra',
        'getid3_flv',
        'getid3_handler',
        'getid3_lib',
        'getid3_modules',
        'pclzip',
        'pclzip_archive',
        'pclzip_ops',
    },
    'wprs_model': {
        'core_widgets',
    },
    'wprs_php': {
        'load_env',
    },
    'wprs_rest': {
        'abilities_controllers',
        'ability_categories',
        'block_patterns_controller',
        'icons_api',
        'icons_controllers',
        'meta_fields',
        'posts_tax_media',
        'taxonomy_controllers',
    },
}
# Includes the historical paths still used in ledger entries.
HARNESS_ONLY_SERVER_FILES = {
    'src/block_supports_helpers.rs',
    'src/category_template.rs',
    'src/core_block_helpers.rs',
    'src/media_widget_helpers.rs',
    'src/media_widget_templates.rs',
    'src/post_api_check.rs',
    'src/tinymce_scripts.rs',
    'wp-admin/wprs-admin/src/screens/includes/file/operations.rs',
    'crates/wprs-admin/src/screens/includes/file/operations.rs',
    'wp-admin/wprs-admin/src/screens/includes/wp_filesystem_direct.rs',
    'crates/wprs-admin/src/screens/includes/wp_filesystem_direct.rs',
    'wp-admin/wprs-admin/src/screens/includes/wp_terms_list_table.rs',
    'crates/wprs-admin/src/screens/includes/wp_terms_list_table.rs',
    'wp-includes/wprs-blocks/src/server/block_supports_helpers.rs',
    'crates/wprs-blocks/src/server/block_supports_helpers.rs',
    'wp-includes/wprs-blocks/src/server/core_block_helpers.rs',
    'crates/wprs-blocks/src/server/core_block_helpers.rs',
    'wp-includes/wprs-blocks/src/server/interactivity_api/router_assets.rs',
    'crates/wprs-blocks/src/server/interactivity_api/router_assets.rs',
    'wp-includes/wprs-blocks/src/server/interactivity_api/wp_interactivity_api.rs',
    'crates/wprs-blocks/src/server/interactivity_api/wp_interactivity_api.rs',
    'wp-includes/wprs-blocks/src/server/interactivity_api/wp_interactivity_api_directives_processor.rs',
    'crates/wprs-blocks/src/server/interactivity_api/wp_interactivity_api_directives_processor.rs',
    'wp-includes/wprs-html/src/wp_html_doctype_info.rs',
    'crates/wprs-html/src/wp_html_doctype_info.rs',
    'wp-includes/wprs-html/src/wp_html_processor/mod.rs',
    'crates/wprs-html/src/wp_html_processor/mod.rs',
    'wp-includes/wprs-model/src/server/media_widget_helpers.rs',
    'crates/wprs-model/src/server/media_widget_helpers.rs',
    'wp-includes/wprs-model/src/server/media_widget_templates.rs',
    'crates/wprs-model/src/server/media_widget_templates.rs',
    'wp-includes/wprs-scripts/src/server/tinymce_scripts.rs',
    'crates/wprs-scripts/src/server/tinymce_scripts.rs',
    'wp-includes/wprs-theme/src/server/category_template.rs',
    'crates/wprs-theme/src/server/category_template.rs',
}
RUST_MODULE = re.compile(
    r'\b(?P<crate>wprs[-_][\w-]+|(?:crate::)?admin|wp_admin::screens)::(?P<module>\w+)\b'
)
ADMIN_SCREEN_PATH = re.compile(r'(?:(?:crates/wprs/)?src/admin/|(?:crates|wp-admin)/wprs-admin/src/screens/)(?:includes/)?(\w+)\.rs')
CRATE_PATH = re.compile(r'(?:crates|wp-includes|wp-admin)/(wprs-[\w-]+)/src/(\w+)(?:/|\.rs$)')


def harness_only_module(crate, module):
    if crate in ('admin', 'crate::admin', 'wp_admin::screens'):
        return module in HARNESS_ONLY_ADMIN_SCREENS
    return module in HARNESS_ONLY_CRATE_MODULES.get(crate.replace('-', '_'), ())


def harness_only_path(path):
    if (Path(path).stem in HARNESS_ONLY_MODULES
            or path.startswith(('src/checks/', 'src/vectors/', 'crates/wprs/src/checks/', 'crates/wprs/src/vectors/'))
            or path in ('src/vectors.rs', 'crates/wprs/src/vectors.rs')
            or path in HARNESS_ONLY_SERVER_FILES):
        return True
    if match := ADMIN_SCREEN_PATH.fullmatch(path):
        return match[1] in HARNESS_ONLY_ADMIN_SCREENS
    if match := CRATE_PATH.match(path):
        return harness_only_module(*match.groups())
    return False


def harness_only_pointer(rust):
    paths = RUST_PATH.findall(rust)
    # Strip item suffixes from file pointers before looking for other modules.
    module_text = re.sub(RUST_PATH.pattern + r'(?:::[\w:]+)?', '', rust)
    modules = RUST_MODULE.findall(module_text)
    return (bool(paths or modules)
            and all(harness_only_path(path) for path in paths)
            and all(harness_only_module(*module) for module in modules))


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
    'taxonomy-api:rest-remaining-controllers',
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


# Each taxonomy suite here has a single hooks probe. The PHP fixture drives
# do_action/apply_filters with fixture arguments rather than running origin sites.
DIRECT_HOOK_CASES = {
    'taxonomy-api:admin-screens-remaining-hooks',
    'taxonomy-api:admin-template-post-hooks',
    'taxonomy-api:comment-remaining-hooks',
    'taxonomy-api:core-final-remaining-classes-hooks',
    'taxonomy-api:feed-formatting-remaining-hooks',
    'taxonomy-api:general-template-remaining-hooks',
    'taxonomy-api:option-meta-remaining-hooks',
    'taxonomy-api:post-functions-remaining-hooks',
    'taxonomy-api:script-pluggable-login-remaining-hooks',
}
# A PHP entry trace of the named corpus recorded no calls to these methods.
UNEXERCISED_HTML_METHODS = {
    'suite:WP_HTML_Processor::next_token': {
        'WP_HTML_Processor::step_after_after_frameset',
        'WP_HTML_Processor::step_after_frameset',
        'WP_HTML_Processor::step_in_frameset',
        'WP_HTML_Processor::step_in_table_text',
    },
    'suite:WP_HTML_Tag_Processor::next_token': {
        'WP_HTML_Tag_Processor::change_parsing_namespace',
        'WP_HTML_Tag_Processor::release_bookmark',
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
    kind, source, name = key.split(':', 2)
    if all(case in NON_BEHAVIOR_CASES or source in EXISTENCE_ONLY_SOURCES.get(case, ())
           or (kind == 'hook' and case in DIRECT_HOOK_CASES)
           or (kind == 'method' and source.startswith('wp-includes/html-api/')
               and name in UNEXERCISED_HTML_METHODS.get(case, ()))
           for case in cases):
        return 'cited cases do not compare behavior for this symbol'
    if harness_only_pointer(port['rust']):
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
