//! WP_REST_Edit_Site_Export_Controller (`/wp-block-editor/v1/export`).
//!
//! Exports the active theme's files, templates/, parts/, and theme.json as a
//! ZIP archive (`Content-Type: application/zip`,
//! `Content-Disposition: attachment; filename=<theme>.zip`).
use crate::{Outcome, RestContext, RestResponse};
use indexmap::IndexMap;
use std::path::Path;
use wprs_php::Value;

pub(crate) const ROUTE: &str = "/wp-block-editor/v1/export";

const IGNORED_PREFIXES: &[&str] = &[
    ".DS_Store",
    ".svn",
    ".git",
    ".hg",
    ".bzr",
    "node_modules",
    "vendor",
];

fn is_ignored(rel: &str) -> bool {
    IGNORED_PREFIXES.iter().any(|p| rel.starts_with(p))
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Build an uncompressed (Store, method 0) ZIP archive from ordered `(name, bytes)` entries.
fn build_zip(entries: &IndexMap<String, Vec<u8>>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    let mut count = 0u16;

    for (name, data) in entries {
        let name_bytes = name.as_bytes();
        let offset = out.len() as u32;
        let crc = crc32_ieee(data);
        let size = data.len() as u32;

        // Local file header
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method: store
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method: store
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);

        count = count.saturating_add(1);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);

    // End of central directory record
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk number
    out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len

    out
}

fn collect_theme_files(
    root: &Path,
    dir: &Path,
    entries: &mut IndexMap<String, Vec<u8>>,
) -> std::io::Result<()> {
    let mut children: Vec<_> = std::fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
    children.sort_by_key(|e| e.file_name());
    for entry in children {
        let path = entry.path();
        if path.is_dir() {
            collect_theme_files(root, &path, entries)?;
        } else if path.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            if !is_ignored(&rel_str) {
                let bytes = std::fs::read(&path)?;
                entries.insert(rel_str, bytes);
            }
        }
    }
    Ok(())
}

/// Build the active theme's export ZIP bytes and theme basename.
pub fn export_theme_zip<C: RestContext>(
    ctx: &mut C,
) -> Result<(String, Vec<u8>), crate::RestError> {
    let (stylesheet, _) = crate::global_styles::current_theme(ctx)?;
    let theme_name = Path::new(stylesheet)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(stylesheet)
        .to_string();
    let Some(wp_content) = ctx
        .uploads_basedir()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    else {
        return Err(crate::RestError::Unsupported(
            "site export without wp-content directory".into(),
        ));
    };
    let theme_dir = wp_content.join("themes").join(stylesheet);
    if !theme_dir.is_dir() {
        return Err(crate::RestError::Unsupported(
            "site export for missing theme directory".into(),
        ));
    }

    let mut entries = IndexMap::new();
    entries.insert("templates/".to_string(), Vec::new());
    entries.insert("parts/".to_string(), Vec::new());
    collect_theme_files(&theme_dir, &theme_dir, &mut entries)
        .map_err(|e| crate::RestError::Unsupported(format!("site export read error: {e}")))?;

    // Ensure theme.json exists (matching wp_generate_block_templates_export_file).
    if !entries.contains_key("theme.json") {
        entries.insert("theme.json".to_string(), b"{\n\t\"version\": 3\n}".to_vec());
    }

    Ok((theme_name, build_zip(&entries)))
}

/// WP_REST_Edit_Site_Export_Controller::export().
fn export<C: RestContext>(ctx: &mut C) -> Outcome {
    let (theme_name, zip) = export_theme_zip(ctx)?;
    let mut response = RestResponse::new(Value::Null);
    response.status = 200;
    response.header("Content-Type", "application/zip".into(), true);
    response.header(
        "Content-Disposition",
        format!("attachment; filename={theme_name}.zip"),
        true,
    );
    response.header("Content-Length", zip.len().to_string(), true);
    response.raw_body = Some(zip);
    Ok(Ok(response))
}

/// This module's REST handlers (see `crate::handlers`).
pub(crate) fn handlers<C: RestContext + 'static>() -> Vec<crate::handlers::Handler<C>> {
    use crate::handlers::{Handler, READABLE};
    vec![Handler::new(ROUTE, READABLE, |ctx, _| export(ctx))]
}
