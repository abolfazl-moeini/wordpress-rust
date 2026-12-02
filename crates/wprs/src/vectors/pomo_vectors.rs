//! wprs: auto-vector
//! Differential vector replay for `wp-includes/pomo/`:
//! - `entry.php` (`Translation_Entry`)
//! - `plural-forms.php` (`Plural_Forms`)
//! - `streams.php` (`POMO_Reader`, `POMO_FileReader`, `POMO_StringReader`, `POMO_CachedFileReader`, `POMO_CachedIntFileReader`)
//! - `translations.php` (`Translations`, `Gettext_Translations`, `NOOP_Translations`)
//! - `po.php` (`PO`)
//! - `mo.php` (`MO`)

use serde_json::{Map, Value as Json, json};
use std::io::Cursor;
use wprs_formatting::pomo::entry::{TranslationEntry, TranslationEntryArgs};
use wprs_formatting::pomo::mo::Mo;
use wprs_formatting::pomo::plural_forms::PluralForms;
use wprs_formatting::pomo::po::{Po, PoLineReader, PoReadEntry};
use wprs_formatting::pomo::streams::{
    PomoCachedFileReader, PomoCachedIntFileReader, PomoFileReader, PomoReader, PomoStream,
    PomoStringReader,
};
use wprs_formatting::pomo::translations::{GettextTranslations, NoopTranslations, Translations};

pub const NAMES: &[&str] = &[
    "Translation_Entry::key",
    "Plural_Forms::execute",
    "POMO_Reader::readint32",
    "Translations::translate",
    "PO::export",
    "MO::export",
];

fn str_vec(v: &Json) -> Vec<String> {
    v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn entry_from_json(v: &Json) -> TranslationEntry {
    let args = TranslationEntryArgs {
        is_plural: v.get("is_plural").and_then(Json::as_bool),
        context: v
            .get("context")
            .and_then(Json::as_str)
            .map(ToString::to_string),
        singular: v
            .get("singular")
            .and_then(Json::as_str)
            .map(ToString::to_string),
        plural: v
            .get("plural")
            .and_then(Json::as_str)
            .map(ToString::to_string),
        translations: v.get("translations").map(str_vec),
        translator_comments: v
            .get("translator_comments")
            .and_then(Json::as_str)
            .map(ToString::to_string),
        extracted_comments: v
            .get("extracted_comments")
            .and_then(Json::as_str)
            .map(ToString::to_string),
        references: v.get("references").map(str_vec),
        flags: v.get("flags").map(str_vec),
    };
    TranslationEntry::new(args)
}

fn entry_to_json(e: &TranslationEntry) -> Json {
    json!({
        "is_plural": e.is_plural,
        "context": e.context,
        "singular": e.singular,
        "plural": e.plural,
        "translations": e.translations,
        "translator_comments": e.translator_comments,
        "extracted_comments": e.extracted_comments,
        "references": e.references,
        "flags": e.flags,
        "key": match e.key() {
            Some(k) => Json::String(k),
            None => Json::Bool(false),
        },
    })
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(s: &str) -> Vec<u8> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16).unwrap_or(0) as u8;
        let lo = (bytes[i + 1] as char).to_digit(16).unwrap_or(0) as u8;
        out.push((hi << 4) | lo);
        i += 2;
    }
    out
}

fn headers_to_json(hdrs: &[(String, String)]) -> Json {
    let mut map = Map::new();
    for (k, v) in hdrs {
        map.insert(k.clone(), Json::String(v.clone()));
    }
    Json::Object(map)
}

fn entries_to_json(entries: &[(String, TranslationEntry)]) -> Json {
    let mut map = Map::new();
    for (k, e) in entries {
        map.insert(k.clone(), entry_to_json(e));
    }
    Json::Object(map)
}

fn replay_entry(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step[0].as_str().unwrap_or("");
        let out = match op {
            "construct" => entry_to_json(&entry_from_json(&step[1])),
            "construct_php4" => {
                let mut e = entry_from_json(&step[1]);
                let e2 = TranslationEntry::translation_entry_php4(TranslationEntryArgs {
                    singular: e.singular.take(),
                    plural: e.plural.take(),
                    context: e.context.take(),
                    translations: Some(e.translations),
                    flags: Some(e.flags),
                    references: Some(e.references),
                    translator_comments: Some(e.translator_comments),
                    extracted_comments: Some(e.extracted_comments),
                    is_plural: Some(e.is_plural),
                });
                entry_to_json(&e2)
            }
            "merge" => {
                let mut a = entry_from_json(&step[1]);
                let b = entry_from_json(&step[2]);
                a.merge_with(&b);
                entry_to_json(&a)
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_plural_forms(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let expr = step["expr"].as_str().unwrap_or("");
        let nums: Vec<i64> = step["nums"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_i64)
            .collect();
        match PluralForms::new(expr) {
            Err(msg) => results.push(json!({"error": msg})),
            Ok(mut pf) => {
                let mut get_vals = Vec::new();
                let mut exec_vals = Vec::new();
                let mut err_msg: Option<String> = None;
                for &n in &nums {
                    match pf.get(n) {
                        Ok(v) => get_vals.push(v),
                        Err(e) => {
                            err_msg = Some(e);
                            break;
                        }
                    }
                    match pf.execute(n) {
                        Ok(v) => exec_vals.push(v),
                        Err(e) => {
                            err_msg = Some(e);
                            break;
                        }
                    }
                }
                if let Some(e) = err_msg {
                    results.push(json!({"error": e}));
                } else {
                    // Call get() a second time on first num to exercise cache hit.
                    let cached = nums.first().and_then(|&n| pf.get(n).ok());
                    results.push(json!({
                        "get": get_vals,
                        "execute": exec_vals,
                        "cached": cached,
                    }));
                }
            }
        }
    }
    Json::Array(results)
}

fn replay_streams(input: &Json) -> Json {
    let mut results = Vec::new();
    let tmp_path = std::env::temp_dir().join(format!("wprs_pomo_stream_{}.bin", std::process::id()));
    let tmp_str = tmp_path.to_string_lossy().into_owned();

    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step[0].as_str().unwrap_or("");
        let out = match op {
            "base_reader" => {
                let mut r = PomoReader::pomo_reader_php4();
                let is_res = r.is_resource();
                let pos0 = r.pos();
                let sub = String::from_utf8_lossy(&r.substr(b"abcdef", 1, Some(3))).into_owned();
                let slen = r.strlen(b"abcdef");
                let splits: Vec<String> = r
                    .str_split(b"abcdefg", 2)
                    .into_iter()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .collect();
                r.set_endian("big");
                let endian = r.endian.clone();
                let closed = r.close();
                json!({
                    "is_resource": is_res,
                    "pos": pos0,
                    "substr": sub,
                    "strlen": slen,
                    "str_split": splits,
                    "endian": endian,
                    "closed": closed,
                })
            }
            "string_reader" => {
                let raw = hex_decode(step[1].as_str().unwrap_or(""));
                let mut sr = PomoStringReader::pomo_string_reader_php4(raw);
                let len = sr.length();
                let i1 = sr.readint32();
                sr.reader_mut().set_endian("big");
                let i2 = sr.readint32();
                sr.reader_mut().set_endian("little");
                let arr = sr.readint32array(2);
                let pos_after = sr.reader().pos();
                let seeked = sr.seekto(4);
                let chunk = hex_encode(&sr.read(4));
                let rest = hex_encode(&sr.read_all());
                let seek_past = sr.seekto(9999);
                let short_i32 = sr.readint32();
                let short_arr = sr.readint32array(2);
                json!({
                    "length": len,
                    "i1": i1,
                    "i2": i2,
                    "arr": arr,
                    "pos_after": pos_after,
                    "seeked": seeked,
                    "chunk": chunk,
                    "rest": rest,
                    "seek_past": seek_past,
                    "short_i32": short_i32.map(Json::from).unwrap_or(Json::Bool(false)),
                    "short_arr": short_arr.map(Json::from).unwrap_or(Json::Bool(false)),
                })
            }
            "file_readers" => {
                let raw = hex_decode(step[1].as_str().unwrap_or(""));
                let _ = std::fs::write(&tmp_path, &raw);

                // POMO_FileReader
                let mut fr = PomoFileReader::pomo_file_reader_php4(&tmp_str);
                let fr_res = fr.is_resource();
                let fr_eof0 = fr.feof();
                let fr_i1 = fr.readint32();
                let fr_seek = fr.seekto(2);
                let fr_pos = fr.reader().pos();
                let fr_r2 = hex_encode(&fr.read(2).unwrap_or_default());
                let fr_all = hex_encode(&fr.read_all().unwrap_or_default());
                let fr_eof1 = fr.feof();
                let fr_close = fr.close();

                // POMO_CachedFileReader
                let mut cfr = PomoCachedFileReader::pomo_cached_file_reader_php4(&tmp_str);
                let cfr_len = cfr.inner.length();
                let cfr_i1 = cfr.readint32();
                let cfr_all = hex_encode(&cfr.read_all().unwrap_or_default());

                // POMO_CachedIntFileReader
                let mut cifr = PomoCachedIntFileReader::pomo_cached_int_file_reader_php4(&tmp_str);
                let cifr_len = cifr.inner.inner.length();
                let cifr_arr = cifr.readint32array(2);

                let _ = std::fs::remove_file(&tmp_path);
                json!({
                    "fr_res": fr_res,
                    "fr_eof0": fr_eof0,
                    "fr_i1": fr_i1,
                    "fr_seek": fr_seek,
                    "fr_pos": fr_pos,
                    "fr_r2": fr_r2,
                    "fr_all": fr_all,
                    "fr_eof1": fr_eof1,
                    "fr_close": fr_close,
                    "cfr_len": cfr_len,
                    "cfr_i1": cfr_i1,
                    "cfr_all": cfr_all,
                    "cifr_len": cifr_len,
                    "cifr_arr": cifr_arr,
                })
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_translations(input: &Json) -> Json {
    let mut results = Vec::new();
    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step[0].as_str().unwrap_or("");
        let out = match op {
            "base_translations" => {
                let mut t = Translations::new();
                let added_empty = t.add_entry(TranslationEntry::default());
                let added1 = t.add_entry(entry_from_json(&step[1]));
                let merged1 = t.add_entry_or_merge(entry_from_json(&step[2]));
                let added_pl = t.add_entry(entry_from_json(&step[3]));
                t.set_header("Language", "fr_FR");
                t.set_headers(&[
                    ("Project-Id-Version".to_string(), "WP".to_string()),
                    ("MIME-Version".to_string(), "1.0".to_string()),
                ]);
                let hdr_lang = t
                    .get_header("Language")
                    .map(|s| Json::String(s.to_string()))
                    .unwrap_or(Json::Bool(false));
                let hdr_miss = t
                    .get_header("Missing")
                    .map(|s| Json::String(s.to_string()))
                    .unwrap_or(Json::Bool(false));
                let tr_hit = t.translate("Hello", None);
                let tr_ctx_miss = t.translate("Hello", Some("verb"));
                let tr_miss = t.translate("Unknown", None);
                let te_hit = t
                    .translate_entry(&entry_from_json(&json!({"singular": "Hello"})))
                    .map(entry_to_json)
                    .unwrap_or(Json::Bool(false));
                let te_miss = t
                    .translate_entry(&entry_from_json(&json!({"singular": "Nope"})))
                    .map(entry_to_json)
                    .unwrap_or(Json::Bool(false));
                let pl0 = t.translate_plural("%d item", "%d items", 0, None);
                let pl1 = t.translate_plural("%d item", "%d items", 1, None);
                let pl5 = t.translate_plural("%d item", "%d items", 5, None);
                let pl_miss1 = t.translate_plural("cat", "cats", 1, None);
                let pl_miss2 = t.translate_plural("cat", "cats", 2, None);

                let mut other = Translations::new();
                other.add_entry(entry_from_json(&step[4]));
                let mut t_merge = t.clone();
                t_merge.merge_with(&other);
                let mut t_merge_orig = t.clone();
                t_merge_orig.merge_originals_with(&other);

                json!({
                    "added_empty": added_empty,
                    "added1": added1,
                    "merged1": merged1,
                    "added_pl": added_pl,
                    "hdr_lang": hdr_lang,
                    "hdr_miss": hdr_miss,
                    "tr_hit": tr_hit,
                    "tr_ctx_miss": tr_ctx_miss,
                    "tr_miss": tr_miss,
                    "te_hit": te_hit,
                    "te_miss": te_miss,
                    "select_0": t.select_plural_form(0),
                    "select_1": t.select_plural_form(1),
                    "select_2": t.select_plural_form(2),
                    "pl_count": t.get_plural_forms_count(),
                    "pl0": pl0,
                    "pl1": pl1,
                    "pl5": pl5,
                    "pl_miss1": pl_miss1,
                    "pl_miss2": pl_miss2,
                    "merged_entries": entries_to_json(&t_merge.entries),
                    "merged_orig_entries": entries_to_json(&t_merge_orig.entries),
                })
            }
            "gettext_translations" => {
                let mut gt = GettextTranslations::new();
                let raw_hdr = step[1].as_str().unwrap_or("");
                let made = gt.make_headers(raw_hdr);
                gt.set_headers(&made);
                let parsed_ru = gt.nplurals_and_expression_from_header(Some(
                    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
                ));
                let parsed_bad = gt.nplurals_and_expression_from_header(Some("invalid"));
                let mut fn_bad = gt.make_plural_form_function(2, "n @@ 1");
                let bad_eval = vec![
                    fn_bad.get(0).unwrap_or(0),
                    fn_bad.get(1).unwrap_or(0),
                    fn_bad.get(2).unwrap_or(0),
                ];
                let paren = gt.parenthesize_plural_exression("n==1 ? 0 : n==2 ? 1 : 2");
                let selects: Vec<i64> = [0, 1, 2, 5, 11, 21, 22, 25]
                    .into_iter()
                    .map(|n| gt.gettext_select_plural_form(n))
                    .collect();
                json!({
                    "made_headers": headers_to_json(&made),
                    "parsed_ru": [parsed_ru.0, parsed_ru.1],
                    "parsed_bad": [parsed_bad.0, parsed_bad.1],
                    "bad_eval": bad_eval,
                    "paren": paren,
                    "selects": selects,
                    "nplurals": gt.nplurals,
                })
            }
            "noop_translations" => {
                let mut nt = NoopTranslations::new();
                let added = nt.add_entry(entry_from_json(&json!({"singular": "Hi", "translations": ["Salut"]})));
                nt.set_header("Language", "de_DE");
                nt.set_headers(&[("A".to_string(), "B".to_string())]);
                let hdr = nt.get_header("Language").is_some();
                let te = nt.translate_entry(&entry_from_json(&json!({"singular": "Hi"}))).is_some();
                let tr = nt.translate("Hi", Some("ctx"));
                let tp1 = nt.translate_plural("one", "many", 1, None);
                let tp2 = nt.translate_plural("one", "many", 2, None);
                let sp1 = nt.select_plural_form(1);
                let sp2 = nt.select_plural_form(2);
                let cnt = nt.get_plural_forms_count();
                let other = Translations::new();
                nt.merge_with(&other);
                json!({
                    "added": added,
                    "hdr": hdr,
                    "te": te,
                    "tr": tr,
                    "tp1": tp1,
                    "tp2": tp2,
                    "sp1": sp1,
                    "sp2": sp2,
                    "cnt": cnt,
                })
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_po(input: &Json) -> Json {
    let mut results = Vec::new();
    let tmp_path = std::env::temp_dir().join(format!("wprs_pomo_po_{}.po", std::process::id()));
    let tmp_str = tmp_path.to_string_lossy().into_owned();

    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step[0].as_str().unwrap_or("");
        let out = match op {
            "static_helpers" => {
                let poify_cases: Vec<String> = step[1]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|v| Po::poify(v.as_str().unwrap_or("")))
                    .collect();
                let unpoify_cases: Vec<String> = step[2]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|v| Po::unpoify(v.as_str().unwrap_or("")))
                    .collect();
                let trim_cases: Vec<String> = step[3]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|v| Po::trim_quotes(v.as_str().unwrap_or("")))
                    .collect();
                let prepend = Po::prepend_each_line("line1\nline2\n", "# ");
                let prepend_no_nl = Po::prepend_each_line("line1\nline2", "#. ");
                let comment_blk = Po::comment_block(
                    "This is a fairly long comment that should wrap cleanly across multiple lines when exceeding the PO maximum line length.",
                    ".",
                );
                let match_nl = vec![
                    Po::match_begin_and_end_newlines("hola", "\nhello\n"),
                    Po::match_begin_and_end_newlines("\nhola\n", "hello"),
                    Po::match_begin_and_end_newlines("", "\nhello\n"),
                    Po::match_begin_and_end_newlines("\n\nhola\n\n", "hello"),
                ];
                json!({
                    "poify": poify_cases,
                    "unpoify": unpoify_cases,
                    "trim_quotes": trim_cases,
                    "prepend": prepend,
                    "prepend_no_nl": prepend_no_nl,
                    "comment_block": comment_blk,
                    "match_nl": match_nl,
                    "is_final": [Po::is_final("msgstr"), Po::is_final("msgstr_plural"), Po::is_final("msgid")],
                })
            }
            "export_and_import" => {
                let mut po = Po::new();
                po.set_comment_before_headers("Copyright 2026\nSecond line");
                po.gettext.set_header("Project-Id-Version", "Demo 1.0");
                po.gettext.set_header("MIME-Version", "1.0");
                po.gettext.set_header(
                    "Plural-Forms",
                    "nplurals=2; plural=n != 1;",
                );
                for ej in step[1].as_array().into_iter().flatten() {
                    po.gettext.base.add_entry(entry_from_json(ej));
                }
                let exported_hdrs = po.export_headers();
                let exported_entries = po.export_entries();
                let exported_full = po.export(true);
                let exported_no_hdr = po.export(false);
                let empty_export = Po::export_entry(&TranslationEntry::default())
                    .map(Json::String)
                    .unwrap_or(Json::Bool(false));

                let wrote = po.export_to_file(&tmp_str, true);
                let mut po2 = Po::new();
                let imported = po2.import_from_file(&tmp_str);
                let _ = std::fs::remove_file(&tmp_path);

                // Also test read_entry + read_line + add_comment_to_entry directly on CR-only lines
                let cr_data = b"# translator note\r#. extracted\r#: a.php:1 b.php:2\r#, php-format, fuzzy\rmsgctxt \"ctx\"\rmsgid \"hello\"\rmsgstr \"bonjour\"\r";
                let mut cursor = Cursor::new(&cr_data[..]);
                let mut lr = PoLineReader::new();
                let re_res = po2.read_entry(&mut cursor, &mut lr, 0);
                let _ = lr.read_line(&mut cursor, "clear");
                let cr_entry = match re_res {
                    PoReadEntry::Entry { entry, lineno } => {
                        json!({"entry": entry_to_json(&entry), "lineno": lineno})
                    }
                    _ => Json::Bool(false),
                };

                // Test invalid PO file returns false
                let _ = std::fs::write(&tmp_path, "not valid po syntax\n");
                let mut po_bad = Po::new();
                let bad_imported = po_bad.import_from_file(&tmp_str);
                let _ = std::fs::remove_file(&tmp_path);

                json!({
                    "exported_hdrs": exported_hdrs,
                    "exported_entries": exported_entries,
                    "exported_full": exported_full,
                    "exported_no_hdr": exported_no_hdr,
                    "empty_export": empty_export,
                    "wrote": wrote,
                    "imported": imported,
                    "imported_headers": headers_to_json(&po2.gettext.base.headers),
                    "imported_entries": entries_to_json(&po2.gettext.base.entries),
                    "cr_entry": cr_entry,
                    "bad_imported": bad_imported,
                })
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

fn replay_mo(input: &Json) -> Json {
    let mut results = Vec::new();
    let tmp_path = std::env::temp_dir().join(format!("wprs_pomo_mo_{}.mo", std::process::id()));
    let tmp_str = tmp_path.to_string_lossy().into_owned();

    for step in input["steps"].as_array().into_iter().flatten() {
        let op = step[0].as_str().unwrap_or("");
        let out = match op {
            "roundtrip" => {
                let mut mo = Mo::new();
                mo.set_header("Project-Id-Version", "Demo 1.0");
                mo.set_header(
                    "Plural-Forms",
                    "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);",
                );
                for ej in step[1].as_array().into_iter().flatten() {
                    mo.gettext.base.add_entry(entry_from_json(ej));
                }
                let good_flags: Vec<bool> = mo
                    .gettext
                    .base
                    .entries
                    .iter()
                    .map(|(_, e)| mo.is_entry_good_for_export(e))
                    .collect();
                let exp_hdrs = mo.export_headers();
                let exp_origs: Vec<String> = mo
                    .gettext
                    .base
                    .entries
                    .iter()
                    .map(|(_, e)| mo.export_original(e))
                    .collect();
                let exp_trans: Vec<String> = mo
                    .gettext
                    .base
                    .entries
                    .iter()
                    .filter(|(_, e)| mo.is_entry_good_for_export(e))
                    .map(|(_, e)| mo.export_translations(e))
                    .collect();

                let raw = mo.export();
                let wrote = mo.export_to_file(&tmp_str);
                let mut mo2 = Mo::new();
                let imported = mo2.import_from_file(&tmp_str);
                let filename_match = mo2.get_filename() == tmp_str;
                let _ = std::fs::remove_file(&tmp_path);

                let selects: Vec<i64> = [0, 1, 2, 5, 21]
                    .into_iter()
                    .map(|n| mo2.select_plural_form(n))
                    .collect();
                let pl_cnt = mo2.get_plural_forms_count();
                let tr_sing = mo2.gettext.base.translate("Hello", None);
                let tr_ctx = mo2.gettext.base.translate("Post", Some("noun"));
                let tr_pl1 = mo2.translate_plural("%d file", "%d files", 1, None);
                let tr_pl2 = mo2.translate_plural("%d file", "%d files", 2, None);
                let tr_pl5 = mo2.translate_plural("%d file", "%d files", 5, None);

                let byteorders = vec![
                    Mo::get_byteorder(0x9504_12de)
                        .map(|s| Json::String(s.to_string()))
                        .unwrap_or(Json::Bool(false)),
                    Mo::get_byteorder(0xde12_0495)
                        .map(|s| Json::String(s.to_string()))
                        .unwrap_or(Json::Bool(false)),
                    Mo::get_byteorder(0x1234_5678)
                        .map(|s| Json::String(s.to_string()))
                        .unwrap_or(Json::Bool(false)),
                ];
                let made = mo2.make_entry("ctx\x04one\0many", "un\0plusieurs");

                // Also test big-endian MO import via POMO_StringReader
                let be_raw = hex_decode(step[2].as_str().unwrap_or(""));
                let mut sr = PomoStringReader::new(be_raw);
                let mut mo_be = Mo::new();
                let be_ok = mo_be.import_from_reader(&mut sr);

                // Missing file returns false
                let mut mo_miss = Mo::new();
                let miss_ok = mo_miss.import_from_file("/nonexistent/wprs_pomo_missing.mo");

                json!({
                    "good_flags": good_flags,
                    "exp_hdrs": exp_hdrs,
                    "exp_origs": exp_origs,
                    "exp_trans": exp_trans,
                    "raw_hex": hex_encode(&raw),
                    "wrote": wrote,
                    "imported": imported,
                    "filename_match": filename_match,
                    "imported_headers": headers_to_json(&mo2.gettext.base.headers),
                    "imported_entries": entries_to_json(&mo2.gettext.base.entries),
                    "selects": selects,
                    "pl_cnt": pl_cnt,
                    "tr_sing": tr_sing,
                    "tr_ctx": tr_ctx,
                    "tr_pl1": tr_pl1,
                    "tr_pl2": tr_pl2,
                    "tr_pl5": tr_pl5,
                    "byteorders": byteorders,
                    "made_entry": entry_to_json(&made),
                    "be_ok": be_ok,
                    "be_entries": entries_to_json(&mo_be.gettext.base.entries),
                    "miss_ok": miss_ok,
                })
            }
            _ => Json::Null,
        };
        results.push(out);
    }
    Json::Array(results)
}

pub fn replay(function: &str, input: Json) -> Result<Json, Box<dyn std::error::Error>> {
    match function {
        "Translation_Entry::key" => Ok(replay_entry(&input)),
        "Plural_Forms::execute" => Ok(replay_plural_forms(&input)),
        "POMO_Reader::readint32" => Ok(replay_streams(&input)),
        "Translations::translate" => Ok(replay_translations(&input)),
        "PO::export" => Ok(replay_po(&input)),
        "MO::export" => Ok(replay_mo(&input)),
        other => Err(format!("unknown pomo vector function: {other}").into()),
    }
}
