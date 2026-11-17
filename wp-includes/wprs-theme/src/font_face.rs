//! fonts/class-wp-font-face-resolver.php (theme.json font families) and
//! fonts/class-wp-font-face.php::generate_and_print, as wp_print_font_faces
//! prints them. Inputs that would reach `_doing_it_wrong`, a PHP TypeError or
//! lodash kebab-case rules beyond plain camelCase fail explicitly.
use crate::ThemeError;
use serde_json::Value as Json;

fn unsupported<T>(part: &str) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

/// A PHP array with string keys: insertion order, in-place overwrite.
type Face = Vec<(String, Json)>;

fn set(face: &mut Face, key: &str, value: Json) {
    match face.iter_mut().find(|(k, _)| k == key) {
        Some((_, v)) => *v = value,
        None => face.push((key.to_string(), value)),
    }
}
fn unset(face: &mut Face, key: &str) {
    face.retain(|(k, _)| k != key);
}
fn get<'a>(face: &'a Face, key: &str) -> Option<&'a Json> {
    face.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// PHP empty() of a json_decode( ..., true ) value.
fn empty(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) => true,
        Some(Json::Bool(b)) => !b,
        Some(Json::String(s)) => s.is_empty() || s == "0",
        Some(Json::Array(a)) => a.is_empty(),
        Some(Json::Object(o)) => o.is_empty(),
        Some(Json::Number(n)) => n.as_f64() == Some(0.0),
    }
}

/// PHP string conversion of a non-empty scalar; arrays and floats refuse.
fn text(value: &Json) -> Result<String, ThemeError> {
    match value {
        Json::String(s) => Ok(s.clone()),
        Json::Bool(true) => Ok("1".into()),
        Json::Bool(false) | Json::Null => Ok(String::new()),
        Json::Number(n) if n.as_i64().is_some() => Ok(n.to_string()),
        Json::Number(_) => unsupported("font face float-to-string conversion"),
        Json::Array(_) | Json::Object(_) => unsupported("font face array-to-string conversion"),
    }
}

/// _wp_to_kebab_case for plain lowerCamelCase or already kebab-case ASCII keys.
fn kebab(key: &str) -> Result<String, ThemeError> {
    let bytes = key.as_bytes();
    let lower_word = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase());
    if key.split('-').all(lower_word) {
        return Ok(key.to_string());
    }
    if !bytes.first().is_some_and(u8::is_ascii_lowercase)
        || !bytes.iter().all(u8::is_ascii_alphabetic)
    {
        return unsupported("font face property kebab-case conversion");
    }
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (i, b) in bytes.iter().enumerate() {
        if b.is_ascii_uppercase() {
            // Each capital must start a word of one or more lowercase letters.
            if !bytes.get(i + 1).is_some_and(u8::is_ascii_lowercase) {
                return unsupported("font face property kebab-case conversion");
            }
            words.push(std::mem::take(&mut word));
        }
        word.push(b.to_ascii_lowercase() as char);
    }
    words.push(word);
    Ok(words.join("-"))
}

/// WP_Font_Face_Resolver::maybe_parse_name_from_comma_separated_list.
fn family_name(family: &str) -> String {
    let first = family.split(',').next().unwrap_or_default();
    first.trim_matches(['"', '\'']).to_string()
}

/// get_theme_file_uri() for a parent (non-child) theme.
fn theme_file_uri(theme_uri: &str, file: &str) -> String {
    let file = file.trim_start_matches('/');
    if file.is_empty() {
        theme_uri.to_string()
    } else {
        format!("{theme_uri}/{file}")
    }
}

/// WP_Font_Face_Resolver::convert_font_face_properties for one face.
fn convert(face: &Json, family: &str, theme_uri: &str) -> Result<Face, ThemeError> {
    let Json::Object(map) = face else {
        return unsupported("non-array font face definition");
    };
    let mut face: Face = map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    set(&mut face, "font-family", Json::String(family.to_string()));
    if !empty(get(&face, "src")) {
        let src = get(&face, "src").expect("non-empty");
        let list: Vec<Json> = match src {
            Json::Array(items) => items.clone(),
            Json::Object(items) => items.values().cloned().collect(),
            scalar => vec![scalar.clone()],
        };
        let mut out = Vec::new();
        for url in list {
            let Json::String(url) = url else {
                return unsupported("non-string font face src");
            };
            if url.starts_with("file:./") {
                out.push(Json::String(theme_file_uri(
                    theme_uri,
                    &url.replace("file:./", ""),
                )));
            } else {
                out.push(Json::String(url));
            }
        }
        set(&mut face, "src", Json::Array(out));
    }
    let snapshot = face.clone();
    for (key, value) in snapshot {
        let kebab = kebab(&key)?;
        set(&mut face, &kebab, value);
        if kebab != key {
            unset(&mut face, &key);
        }
    }
    Ok(face)
}

const VALID_PROPERTIES: &[&str] = &[
    "ascent-override",
    "descent-override",
    "font-display",
    "font-family",
    "font-stretch",
    "font-style",
    "font-weight",
    "font-variant",
    "font-feature-settings",
    "font-variation-settings",
    "line-gap-override",
    "size-adjust",
    "src",
    "unicode-range",
];
const VALID_DISPLAY: &[&str] = &["auto", "block", "fallback", "swap", "optional"];

/// WP_Font_Face::validate_font_face_declarations.
fn validate(face: Face) -> Result<Face, ThemeError> {
    let mut parsed: Face = vec![
        ("font-family".into(), Json::String(String::new())),
        ("font-style".into(), Json::String("normal".into())),
        ("font-weight".into(), Json::String("400".into())),
        ("font-display".into(), Json::String("fallback".into())),
    ];
    for (key, value) in face {
        set(&mut parsed, &key, value);
    }
    let face = parsed;
    if empty(get(&face, "font-family")) || !get(&face, "font-family").is_some_and(Json::is_string) {
        return unsupported("font face font-family _doing_it_wrong");
    }
    let src = get(&face, "src");
    if empty(src)
        || !matches!(
            src,
            Some(Json::String(_) | Json::Array(_) | Json::Object(_))
        )
    {
        return unsupported("font face src _doing_it_wrong");
    }
    let items: Vec<&Json> = match src.expect("non-empty") {
        Json::Array(items) => items.iter().collect(),
        Json::Object(items) => items.values().collect(),
        single => vec![single],
    };
    if items
        .iter()
        .any(|src| empty(Some(*src)) || !src.is_string())
    {
        return unsupported("font face src item _doing_it_wrong");
    }
    match get(&face, "font-weight") {
        Some(Json::String(_)) => {}
        Some(Json::Number(n)) if n.as_i64().is_some() => {}
        _ => return unsupported("font face font-weight _doing_it_wrong"),
    }
    let mut face = face;
    if !matches!(get(&face, "font-display"), Some(Json::String(s)) if VALID_DISPLAY.contains(&s.as_str()))
    {
        set(&mut face, "font-display", Json::String("fallback".into()));
    }
    face.retain(|(key, _)| VALID_PROPERTIES.contains(&key.as_str()));
    Ok(face)
}

/// pathinfo( $url, PATHINFO_EXTENSION ).
fn extension(url: &str) -> &str {
    let path = url.trim_end_matches('/');
    let base = path.rsplit('/').next().unwrap_or_default();
    base.rfind('.').map_or("", |at| &base[at + 1..])
}

/// WP_Font_Face::order_src followed by compile_src.
fn compile_src(src: &Json) -> String {
    let urls: Vec<&str> = match src {
        Json::Array(items) => items.iter().filter_map(Json::as_str).collect(),
        Json::Object(items) => items.values().filter_map(Json::as_str).collect(),
        Json::String(s) => vec![s.as_str()],
        _ => Vec::new(),
    };
    let mut ordered: Vec<(String, &str)> = Vec::new();
    let mut by_format: Vec<(&str, &str)> = Vec::new();
    for url in urls {
        if url
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
            .starts_with("data:")
        {
            ordered.push((url.to_string(), "data"));
            continue;
        }
        let format = extension(url);
        match by_format.iter_mut().find(|(f, _)| *f == format) {
            Some((_, u)) => *u = url,
            None => by_format.push((format, url)),
        }
    }
    for (ext, format) in [
        ("woff2", "woff2"),
        ("woff", "woff"),
        ("ttf", "truetype"),
        ("eot", "embedded-opentype"),
        ("otf", "opentype"),
    ] {
        if let Some((_, url)) = by_format.iter().find(|(f, _)| *f == ext)
            && !url.is_empty()
            && *url != "0"
        {
            ordered.push((url.to_string(), format));
        }
    }
    let mut out = String::new();
    for (url, format) in ordered {
        if format == "data" {
            out.push_str(&format!(", url({url})"));
        } else {
            out.push_str(&format!(", url('{url}') format('{format}')"));
        }
    }
    out.trim_start_matches([',', ' ']).to_string()
}

/// WP_Font_Face::build_font_face_css.
fn build(face: Face) -> Result<String, ThemeError> {
    let mut css = String::new();
    let mut face = face;
    if let Some((_, Json::String(family))) = face.iter_mut().find(|(k, _)| k == "font-family")
        && family.contains(' ')
        && !family.contains('"')
        && !family.contains('\'')
    {
        *family = format!("\"{family}\"");
    }
    for (key, value) in face {
        let value = if key == "src" {
            Json::String(compile_src(&value))
        } else if key == "font-variation-settings"
            && let Json::Array(_) | Json::Object(_) = &value
        {
            let pairs: Vec<(String, Json)> = match value {
                Json::Array(items) => items
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v))
                    .collect(),
                Json::Object(items) => items.into_iter().collect(),
                _ => unreachable!(),
            };
            let mut variations = String::new();
            for (k, v) in pairs {
                variations.push_str(&format!("{k} {}", text(&v)?));
            }
            Json::String(variations)
        } else {
            value
        };
        if !empty(Some(&value)) {
            css.push_str(&format!("{key}:{};", text(&value)?));
        }
    }
    Ok(css)
}

/// wp_print_font_faces() with fonts from WP_Font_Face_Resolver::get_fonts_from_theme_json.
/// `origins` are the merged settings.typography.fontFamilies origin lists in order.
pub(crate) fn print_font_faces(origins: &[&Json], theme_uri: &str) -> Result<Vec<u8>, ThemeError> {
    let mut faces = Vec::new();
    for families in origins {
        let list: Vec<&Json> = match families {
            Json::Array(items) => items.iter().collect(),
            Json::Object(items) => items.values().collect(),
            Json::Null => continue,
            _ => return unsupported("non-array font family origin"),
        };
        for definition in list {
            let Json::Object(definition) = definition else {
                return unsupported("non-array font family definition");
            };
            if empty(definition.get("fontFace")) || empty(definition.get("fontFamily")) {
                continue;
            }
            let Some(Json::String(family)) = definition.get("fontFamily") else {
                return unsupported("non-string fontFamily");
            };
            let name = family_name(family);
            if name.is_empty() || name == "0" {
                continue;
            }
            let font_faces: Vec<&Json> = match &definition["fontFace"] {
                Json::Array(items) => items.iter().collect(),
                Json::Object(items) => items.values().collect(),
                _ => return unsupported("non-array fontFace"),
            };
            for face in font_faces {
                faces.push(convert(face, &name, theme_uri)?);
            }
        }
    }
    let mut rules = Vec::new();
    for face in faces {
        rules.push(format!("@font-face{{{}}}", build(validate(face)?)?));
    }
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let css = rules.join("\n");
    // wp_strip_all_tags and set_modifiable_text would rewrite or reject these.
    if css.contains(['<', '\0']) {
        return unsupported("font face CSS with tag-like text");
    }
    Ok(format!("<style class=\"wp-fonts-local\">\n{css}\n</style>\n").into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const URI: &str = "http://example.org/wp-content/themes/twentytwentythree";

    #[test]
    fn kebab_case_keys() {
        assert_eq!(kebab("fontDisplay").unwrap(), "font-display");
        assert_eq!(kebab("unicode-range").unwrap(), "unicode-range");
        assert_eq!(kebab("lineGapOverride").unwrap(), "line-gap-override");
        assert!(kebab("fontXY").is_err());
    }

    /// Expected output produced by the pinned WP_Font_Face_Resolver and
    /// WP_Font_Face (PHP 8.3) for these inputs with get_theme_file_uri
    /// returning URI . '/' . $file.
    #[test]
    fn matches_pinned_php() {
        let theme: Json =
            serde_json::from_str(include_str!("testdata/font_face_fixture.json")).unwrap();
        let got = print_font_faces(&[&theme], URI).unwrap();
        assert_eq!(
            String::from_utf8(got).unwrap(),
            include_str!("testdata/font_face_expected.html")
        );
    }
}
