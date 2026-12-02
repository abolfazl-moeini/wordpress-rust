//! Development-only JSON transport for the Font Library ports in `fonts.rs`.

use crate::block_objects_vectors::{bo_in, bo_out};
use crate::comment_api_vectors::CommentVecCtx;
use crate::fonts::{
    CollectionData, CollectionEnv, FontCollection, FontFace, FontFaceResolver, FontLibrary,
    FontUtils, Sanitizer, Schema,
};
use serde_json::{Value as Json, json};
use wprs_blocks::registries::DoingItWrong;
use wprs_php::{Key, PhpArray, Value};

fn key(s: &str) -> Key {
    Key::from_bytes(s.as_bytes().to_vec())
}

fn hex_out(bytes: &[u8]) -> Json {
    bo_out(&Value::String(bytes.to_vec()))
}

fn notices_out(notices: &[DoingItWrong]) -> Json {
    Json::Array(
        notices
            .iter()
            .map(|n| {
                json!([
                    hex_out(n.function.as_bytes()),
                    hex_out(n.message.as_bytes()),
                    hex_out(n.version.as_bytes())
                ])
            })
            .collect(),
    )
}

fn schema_in(node: &Json) -> Schema {
    if node.is_null() {
        return Schema::Null;
    }
    if let Some(name) = node.get("fn").and_then(Json::as_str) {
        return Schema::Func(match name {
            "sanitize_text_field" => Sanitizer::SanitizeTextField,
            "sanitize_title" => Sanitizer::SanitizeTitle,
            "sanitize_url" => Sanitizer::SanitizeUrl,
            "strtoupper" => Sanitizer::Strtoupper,
            "font_family" => Sanitizer::FontFamily,
            "kebab" => Sanitizer::KebabSlug,
            "src" => Sanitizer::Src,
            other => panic!("unknown sanitizer {other}"),
        });
    }
    let mut entries = Vec::new();
    for pair in node
        .get("array")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let k = match bo_in(&pair[0]) {
            Value::Int(i) => Key::Int(i),
            other => Key::from_bytes(other.to_string_bytes()),
        };
        entries.push((k, schema_in(&pair[1])));
    }
    Schema::Arr(entries)
}

fn data_out(data: &CollectionData, scrub: &str) -> Json {
    match data {
        CollectionData::Data(d) => scrubbed(&Value::Array(d.clone()), scrub),
        CollectionData::Error(e) => json!({
            "wp_error": [hex_out(e.code.as_bytes()), hex_out(e.message.as_bytes())]
        }),
    }
}

fn scrubbed(value: &Value, tmp: &str) -> Json {
    match value {
        Value::String(s) => hex_out(
            String::from_utf8_lossy(s)
                .replace(tmp, "__TMP__")
                .as_bytes(),
        ),
        Value::Array(a) => {
            let pairs: Vec<Json> = a
                .iter()
                .map(|(k, v)| {
                    let kj = match k {
                        Key::Int(i) => json!(i),
                        Key::String(s) => hex_out(s),
                    };
                    json!([kj, scrubbed(v, tmp)])
                })
                .collect();
            json!({ "array": pairs })
        }
        other => bo_out(other),
    }
}

struct Env {
    scenario: Json,
    sets: Vec<(Value, i64)>,
    stored: Option<Value>,
}

impl CollectionEnv for Env {
    fn validate_url(&mut self, url: &[u8]) -> Option<Vec<u8>> {
        let text = String::from_utf8_lossy(url);
        (text.starts_with("https://93.184.216.34/") || text.starts_with("http://93.184.216.34/"))
            .then(|| url.to_vec())
    }

    fn safe_remote_get(&mut self, _url: &[u8]) -> Option<(i64, Vec<u8>)> {
        match self.scenario["kind"].as_str() {
            Some("http") => Some((
                self.scenario["code"].as_i64().unwrap_or(0),
                bo_in(&self.scenario["body"]).to_string_bytes(),
            )),
            _ => None,
        }
    }

    fn get_site_transient(&mut self, _key: &[u8]) -> Option<Value> {
        if self.scenario["kind"].as_str() == Some("cached") {
            return Some(bo_in(&self.scenario["data"]));
        }
        self.stored.clone()
    }

    fn set_site_transient(&mut self, _key: &[u8], value: &Value, expiration: i64) {
        self.sets.push((value.clone(), expiration));
        self.stored = Some(value.clone());
    }
}

fn collection(input: &Json) -> Json {
    let tmp = std::env::temp_dir().join(format!("wprs-fonts-rust-{}", std::process::id()));
    let tmp_str = tmp.to_string_lossy().into_owned();
    let _ = std::fs::create_dir_all(&tmp);
    let mut args = match bo_in(&input["args"]) {
        Value::Array(a) => a,
        _ => PhpArray::new(),
    };
    if let Some(content) = input.get("file_content") {
        let _ = std::fs::write(
            tmp.join("collection.json"),
            bo_in(content).to_string_bytes(),
        );
    }
    if let Some(Value::String(path)) = args.get(&key("font_families")).cloned() {
        args.insert(
            key("font_families"),
            Value::String(
                String::from_utf8_lossy(&path)
                    .replace("__TMP__", &tmp_str)
                    .into_bytes(),
            ),
        );
    }
    let mut env = Env {
        scenario: input.get("scenario").cloned().unwrap_or(Json::Null),
        sets: Vec::new(),
        stored: None,
    };
    let mut ctx = CommentVecCtx::default();
    let mut notices = Vec::new();
    let slug = bo_in(&input["slug"]).to_string_bytes();
    let mut collection = FontCollection::new(&mut ctx, &slug, &args, &mut notices);
    let first = collection.get_data(&mut ctx, &mut env, &mut notices);
    let second = input["twice"]
        .as_bool()
        .unwrap_or(false)
        .then(|| collection.get_data(&mut ctx, &mut env, &mut notices));
    let _ = std::fs::remove_dir_all(&tmp);
    json!({
        "slug": hex_out(&collection.slug),
        "first": data_out(&first, &tmp_str),
        "second": second.map_or(Json::Null, |d| data_out(&d, &tmp_str)),
        "sets": env.sets.iter().map(|(v, ttl)| json!([bo_out(v), ttl])).collect::<Vec<_>>(),
        "notices": notices_out(&notices),
    })
}

fn library(input: &Json) -> Json {
    let mut ctx = CommentVecCtx::default();
    let mut notices = Vec::new();
    let mut lib = FontLibrary::default();
    let mut results = Vec::new();
    for op in input["ops"].as_array().cloned().unwrap_or_default() {
        let slug = bo_in(&op["slug"]).to_string_bytes();
        match op["op"].as_str().unwrap_or_default() {
            "register" => {
                let args = match bo_in(&op["args"]) {
                    Value::Array(a) => a,
                    _ => PhpArray::new(),
                };
                results.push(
                    match lib.register_font_collection(&mut ctx, &slug, &args, &mut notices) {
                        Ok(c) => json!(["ok", hex_out(&c.slug)]),
                        Err(e) => json!([
                            "err",
                            hex_out(e.code.as_bytes()),
                            hex_out(e.message.as_bytes())
                        ]),
                    },
                );
            }
            "unregister" => {
                results.push(json!(lib.unregister_font_collection(&slug, &mut notices)))
            }
            "get" => results.push(
                lib.get_font_collection(&slug)
                    .map_or(Json::Null, |c| hex_out(&c.slug)),
            ),
            "instance" => {
                let mut slot = None;
                let first: *const FontLibrary = FontLibrary::get_instance(&mut slot);
                let second: *const FontLibrary = FontLibrary::get_instance(&mut slot);
                results.push(json!(std::ptr::eq(first, second)));
            }
            "all" => {
                let mut keys = PhpArray::new();
                for (i, (slug, _)) in lib.get_font_collections().iter().enumerate() {
                    keys.insert(Key::Int(i as i64), Value::String(slug.clone()));
                }
                results.push(bo_out(&Value::Array(keys)));
            }
            _ => {}
        }
    }
    json!({ "results": results, "notices": notices_out(&notices) })
}

pub(crate) fn evaluate(function: &str, input: &Json) -> Result<Json, Box<dyn std::error::Error>> {
    let mut ctx = CommentVecCtx::default();
    Ok(match function {
        "WP_Font_Utils::maybe_add_quotes" => hex_out(&FontUtils::maybe_add_quotes(
            &bo_in(&input["item"]).to_string_bytes(),
        )),
        "WP_Font_Utils::sanitize_font_family" => hex_out(&FontUtils::sanitize_font_family(
            &mut ctx,
            &bo_in(&input["value"]),
        )),
        "WP_Font_Utils::get_font_face_slug" => hex_out(&FontUtils::get_font_face_slug(
            &mut ctx,
            &bo_in(&input["settings"]),
        )),
        "WP_Font_Utils::sanitize_from_schema" => bo_out(&FontUtils::sanitize_from_schema(
            &mut ctx,
            &bo_in(&input["tree"]),
            &schema_in(&input["schema"]),
        )),
        "WP_Font_Utils::get_allowed_font_mime_types" => {
            bo_out(&Value::Array(FontUtils::get_allowed_font_mime_types()))
        }
        "WP_Font_Face::generate_and_print" => {
            let fonts = match bo_in(&input["fonts"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let mut notices = Vec::new();
            let out = FontFace::generate_and_print(&mut ctx, &fonts, &mut notices);
            json!({ "output": hex_out(&out), "notices": notices_out(&notices) })
        }
        "WP_Font_Collection::__construct" => collection(input),
        "WP_Font_Library::register_font_collection" => library(input),
        "WP_Font_Face_Resolver::parse_settings" => {
            let settings = match bo_in(&input["settings"]) {
                Value::Array(a) => a,
                _ => PhpArray::new(),
            };
            let parsed = FontFaceResolver::parse_settings(&settings, |file| {
                let mut uri = b"https://example.test/theme/".to_vec();
                let start = file.iter().position(|b| *b != b'/').unwrap_or(file.len());
                uri.extend_from_slice(&file[start..]);
                uri
            });
            bo_out(&Value::Array(parsed))
        }
        other => return Err(format!("unknown fonts vector {other}").into()),
    })
}
