//! Differential checks for 12 core `wp-includes/` classes (Batch 3, 59 symbols):
//! `WP_Http_Cookie`, `WP_Http_Encoding`, `WP_HTTP_Requests_Response`,
//! `WP_HTTP_Requests_Hooks`, `WP_SimplePie_File`, `WP_SimplePie_Sanitize_KSES`,
//! `WP_Script_Modules::add_hooks`, `WP_Application_Passwords`,
//! `WP_Classic_To_Block_Menu_Converter`, `AtomFeed`, `AtomEntry`, and `AtomParser`.

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use wprs_auth::class_wp_application_passwords::WpApplicationPasswords;
use wprs_feeds::atomlib::{AtomField, AtomParser};
use wprs_feeds::class_wp_simplepie_sanitize_kses::{
    CONSTRUCT_BASE64, CONSTRUCT_HTML, CONSTRUCT_MAYBE_HTML, CONSTRUCT_TEXT, WpSimplePieSanitizeKses,
};
use wprs_hooks::HookContext;
use wprs_http_client::class_wp_http_encoding::WpHttpEncoding;
use wprs_http_client::class_wp_http_requests_response::{
    RequestsResponseData, WpHttpRequestsHooks, WpHttpRequestsResponse,
};
use wprs_http_client::class_wp_simplepie_file::WpSimplePieFile;
use wprs_http_client::cookie::WpHttpCookie;
use wprs_php::{Key, PhpArray, Value};
use wprs_scripts::module_registry::WpScriptModules;
use wprs_theme::class_wp_classic_to_block_menu_converter::{
    ClassicMenuItem, WpClassicToBlockMenuConverter,
};

pub(super) fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let sc = args.first().unwrap_or(&Json::Null);
    let op = sc["op"].as_str().unwrap_or("");
    match op {
        "http_cookie_encoding_requests" => run_http_cookie_encoding_requests(ctx),
        "simplepie_and_atomlib" => run_simplepie_and_atomlib(ctx),
        "modules_apppw_menu_converter" => run_modules_apppw_menu_converter(ctx),
        _ => Err(format!("unknown core_classes_batch3 op: {op}")),
    }
}

fn run_http_cookie_encoding_requests(ctx: &mut Ctx) -> Result<Json, String> {
    // WP_Http_Cookie
    let cookie = WpHttpCookie::parse_set_cookie(
        "session_id=abc123; Path=/blog/; Domain=example.com; Expires=Wed, 21 Oct 2037 07:28:00 GMT",
        "https://example.com/blog/post",
    )
    .expect("valid cookie");
    let c_hdr = cookie.get_header_value_filtered(ctx);
    let c_full = cookie.get_full_header(ctx);
    let (c_exp, c_path, c_dom) = cookie.get_attributes();
    let c_test_ok = cookie.test("https://example.com/blog/hello");
    let c_test_sub = cookie.test("https://sub.example.com/blog/hello");
    let c_test_wrong_path = cookie.test("https://example.com/other");
    let c_test_wrong_host = cookie.test("https://evil.org/blog/hello");

    // WP_Http_Encoding
    let raw = b"Hello WordPress HTTP Encoding compression test payload!";
    let compressed = WpHttpEncoding::compress(raw, 9).map_err(|e| e.to_string())?;
    let decompressed = WpHttpEncoding::decompress(&compressed);
    let decompressed_plain = WpHttpEncoding::decompress(b"not compressed");
    let accept_on = WpHttpEncoding::accept_encoding(ctx, "https://example.com/", true, false, None);
    let accept_off =
        WpHttpEncoding::accept_encoding(ctx, "https://example.com/", false, false, None);
    let content_enc = WpHttpEncoding::content_encoding();
    let is_avail = WpHttpEncoding::is_available();
    let mut hdr_arr = PhpArray::new();
    hdr_arr.insert(
        Key::String(b"content-encoding".to_vec()),
        Value::String(b"gzip".to_vec()),
    );
    let should_arr_true = WpHttpEncoding::should_decode(&Value::Array(hdr_arr));
    let should_arr_false = WpHttpEncoding::should_decode(&Value::Array(PhpArray::new()));
    let should_str_true =
        WpHttpEncoding::should_decode(&Value::String(b"Content-Encoding: deflate\r\n".to_vec()));
    let should_str_false =
        WpHttpEncoding::should_decode(&Value::String(b"Content-Type: text/plain\r\n".to_vec()));

    // WP_HTTP_Requests_Response
    let mut init_headers = BTreeMap::new();
    init_headers.insert("content-type".into(), vec!["text/html".into()]);
    let req_resp = RequestsResponseData {
        body: "initial".into(),
        status_code: 200,
        headers: init_headers,
        cookies: vec![cookie],
    };
    let mut rresp = WpHttpRequestsResponse::new(req_resp, "saved.bin");
    rresp.set_status(201);
    rresp.set_data("updated body");
    rresp.header("X-Custom", "v1", true);
    rresp.header("X-Custom", "v2", false);
    let r_status = rresp.get_status();
    let r_data = rresp.get_data().to_string();
    let r_headers = Json::Object(rresp.get_headers());
    let r_obj_status = rresp.get_response_object().status_code;
    let r_cookies_count = rresp.get_cookies().len();
    let r_arr = rresp.to_array();
    let mut new_h = BTreeMap::new();
    new_h.insert("x-reset".into(), vec!["1".into()]);
    rresp.set_headers(new_h);
    let r_after_set_headers = Json::Object(rresp.get_headers());

    // WP_HTTP_Requests_Hooks
    let fired = Arc::new(Mutex::new(Vec::<String>::new()));
    let f1 = Arc::clone(&fired);
    let f2 = Arc::clone(&fired);
    ctx.hooks().add(
        "http_api_curl",
        "req_hooks_test",
        10,
        wprs_hooks::Callback {
            function: Arc::new(move |_, _| {
                f1.lock().unwrap().push("http_api_curl".into());
                Value::Null
            }),
            accepted_args: 3,
        },
    );
    ctx.hooks().add(
        "requests-curl.before_send",
        "req_hooks_test",
        10,
        wprs_hooks::Callback {
            function: Arc::new(move |_, _| {
                f2.lock().unwrap().push("requests-curl.before_send".into());
                Value::Null
            }),
            accepted_args: 1,
        },
    );
    let rh = WpHttpRequestsHooks::new("https://example.com/", Value::Array(PhpArray::new()));
    let rh_dispatched = rh.dispatch(
        ctx,
        "curl.before_send",
        &[Value::String(b"handle".to_vec())],
    );
    ctx.hooks().remove("http_api_curl", "req_hooks_test", 10);
    ctx.hooks()
        .remove("requests-curl.before_send", "req_hooks_test", 10);
    let rh_fired = fired.lock().unwrap().clone();

    Ok(json!({
        "c_hdr": c_hdr,
        "c_full": c_full,
        "c_attrs": {"expires": c_exp, "path": c_path, "domain": c_dom},
        "c_tests": [c_test_ok, c_test_sub, c_test_wrong_path, c_test_wrong_host],
        "enc_roundtrip": String::from_utf8_lossy(&decompressed),
        "enc_plain": String::from_utf8_lossy(&decompressed_plain),
        "enc_accept": [accept_on, accept_off],
        "enc_content": content_enc,
        "enc_avail": is_avail,
        "enc_should": [should_arr_true, should_arr_false, should_str_true, should_str_false],
        "rr_status": r_status,
        "rr_data": r_data,
        "rr_headers": r_headers,
        "rr_obj_status": r_obj_status,
        "rr_cookies_count": r_cookies_count,
        "rr_arr_code": r_arr["response"]["code"],
        "rr_arr_msg": r_arr["response"]["message"],
        "rr_arr_file": r_arr["filename"],
        "rr_after_set_headers": r_after_set_headers,
        "rh_dispatched": rh_dispatched,
        "rh_fired": rh_fired,
    }))
}

fn run_simplepie_and_atomlib(ctx: &mut Ctx) -> Result<Json, String> {
    // WP_SimplePie_File (non-HTTP URL fails safely without network; HTTP URL intercepted by pre_http_request)
    let bad_file = WpSimplePieFile::new(ctx, "ftp://example.com/feed.xml", 10, 5, None, None);

    ctx.hooks().add(
        "pre_http_request",
        "sp_file_mock",
        10,
        wprs_hooks::Callback {
            function: Arc::new(|_, _| {
                let mut headers = PhpArray::new();
                headers.insert(
                    Key::String(b"content-type".to_vec()),
                    Value::String(b"application/rss+xml".to_vec()),
                );
                let mut response = PhpArray::new();
                response.insert(Key::String(b"code".to_vec()), Value::Int(200));
                response.insert(
                    Key::String(b"message".to_vec()),
                    Value::String(b"OK".to_vec()),
                );
                let mut out = PhpArray::new();
                out.insert(Key::String(b"headers".to_vec()), Value::Array(headers));
                out.insert(
                    Key::String(b"body".to_vec()),
                    Value::String(b"<rss><channel><title>T</title></channel></rss>".to_vec()),
                );
                out.insert(Key::String(b"response".to_vec()), Value::Array(response));
                Value::Array(out)
            }),
            accepted_args: 3,
        },
    );
    let ok_file = WpSimplePieFile::new(ctx, "http://example.com/feed.xml", 10, 5, None, None);
    ctx.hooks().remove("pre_http_request", "sp_file_mock", 10);

    // WP_SimplePie_Sanitize_KSES
    let kses = WpSimplePieSanitizeKses::new();
    let k_html = kses.sanitize(
        ctx,
        "  <p>Hello <script>alert(1)</script><b>world</b></p>  ",
        CONSTRUCT_HTML,
    );
    let k_maybe_html = kses.sanitize(ctx, "<strong>Bold</strong>", CONSTRUCT_MAYBE_HTML);
    let k_text = kses.sanitize(ctx, "1 < 2 & 3", CONSTRUCT_TEXT);
    // base64("<p>Hi</p>") = "PHA+SGk8L3A+"
    let k_b64 = kses.sanitize(ctx, "PHA+SGk8L3A+", CONSTRUCT_HTML | CONSTRUCT_BASE64);

    // AtomParser / AtomFeed / AtomEntry
    let atom_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <link href="https://example.com/" rel="alternate"/>
  <category term="tech"/>
  <entry>
    <link href="https://example.com/1"/>
    <category term="rust"/>
    <content type="text/html" src="https://example.com/body.html"/>
  </entry>
</feed>"#;
    let mut parser = AtomParser::atom_parser();
    let parsed_ok = parser.parse(atom_xml);
    let entry_count = parser.feed.entries.len();
    let entry0_content_src =
        parser
            .feed
            .entries
            .first()
            .and_then(|e| match e.fields.get("content") {
                Some(AtomField::Attrs(m)) => m.get("src").cloned(),
                _ => None,
            });
    parser.error_handler(1, "sample err", "f.php", 10);
    let escaped = parser.xml_escape("a & b < \"c\" 'd' >");
    let mapped_attr = AtomParser::map_attrs("href", "https://example.com");
    let mapped_xmlns_def =
        AtomParser::map_xmlns(0, &("".into(), "http://www.w3.org/2005/Atom".into()));
    let mapped_xmlns_pfx =
        AtomParser::map_xmlns(0, &("dc".into(), "http://purl.org/dc/elements/1.1/".into()));

    Ok(json!({
        "sp_bad": [bad_file.success, bad_file.status_code],
        "sp_ok": [ok_file.success, ok_file.status_code, ok_file.body, ok_file.headers.get("content-type")],
        "kses": [k_html, k_maybe_html, k_text, k_b64],
        "atom_ok": parsed_ok,
        "atom_feed_links": parser.feed.links.len(),
        "atom_feed_cats": parser.feed.categories.len(),
        "atom_entries": entry_count,
        "atom_e0_content_src": entry0_content_src,
        "atom_err": parser.error,
        "atom_helpers": [escaped, mapped_attr, mapped_xmlns_def, mapped_xmlns_pfx],
    }))
}

fn run_modules_apppw_menu_converter(ctx: &mut Ctx) -> Result<Json, String> {
    // WP_Script_Modules::add_hooks
    let sm = WpScriptModules::new();
    let is_block = crate::wp_theme::wp_is_block_theme(ctx).unwrap_or(false);
    let regs_classic = sm.add_hooks(ctx, is_block);
    let classic_head_count = regs_classic
        .iter()
        .filter(|(h, _, _)| *h == "wp_head")
        .count();
    let classic_footer_count = regs_classic
        .iter()
        .filter(|(h, _, _)| *h == "wp_footer")
        .count();
    let classic_admin_count = regs_classic
        .iter()
        .filter(|(h, _, _)| *h == "admin_print_footer_scripts")
        .count();
    for &(h, tag, prio) in &regs_classic {
        ctx.hooks().remove(h, tag, prio);
    }

    // WP_Application_Passwords
    let chunked1 = WpApplicationPasswords::chunk_password("abcd1234EFGH5678");
    let chunked2 = WpApplicationPasswords::chunk_password("ab-cd_12!34");
    let empty_err =
        WpApplicationPasswords::create_new_application_password(ctx, 1, "   ", "", 1700000000)
            .err()
            .map(|e| e.code);
    let (pw, item) = WpApplicationPasswords::create_new_application_password(
        ctx,
        1,
        "My <b>App</b>",
        "app-1",
        1700000000,
    )
    .map_err(|e| e.code)?;
    let pw_len = pw.len();
    let item_name = item
        .get_bytes(b"name")
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
    let item_app_id = item
        .get_bytes(b"app_id")
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
    let item_has_uuid = item
        .get_bytes(b"uuid")
        .is_some_and(|v| v.to_string_bytes().len() == 36);

    // WP_Classic_To_Block_Menu_Converter
    let conv_invalid = WpClassicToBlockMenuConverter::convert(false, &[]).err();
    let conv_empty = WpClassicToBlockMenuConverter::convert(true, &[]).ok();
    let items = vec![
        ClassicMenuItem {
            id: 101,
            menu_item_parent: 0,
            title: "Home".into(),
            url: "https://example.com/".into(),
            object: "custom".into(),
            object_id: Some(101),
            kind_type: Some("custom".into()),
            description: String::new(),
            attr_title: String::new(),
            target: Some("_blank".into()),
            xfn: Some("noopener".into()),
            classes: vec!["nav-home".into()],
        },
        ClassicMenuItem {
            id: 102,
            menu_item_parent: 101,
            title: "About".into(),
            url: "https://example.com/about".into(),
            object: "page".into(),
            object_id: Some(2),
            kind_type: Some("post_type".into()),
            description: "About us".into(),
            attr_title: "Go to about".into(),
            target: None,
            xfn: None,
            classes: Vec::new(),
        },
    ];
    let converted = WpClassicToBlockMenuConverter::convert(true, &items).unwrap_or_default();
    let conv_has_submenu = converted.contains("<!-- wp:navigation-submenu ");
    let conv_has_link = converted.contains("<!-- wp:navigation-link ");
    let conv_has_kind = converted.contains("\"kind\":\"post-type\"");
    let conv_has_new_tab = converted.contains("\"opensInNewTab\":true");

    Ok(json!({
        "sm_counts": [classic_head_count, classic_footer_count, classic_admin_count],
        "ap_chunked": [chunked1, chunked2],
        "ap_empty_err": empty_err,
        "ap_created": [pw_len, item_name, item_app_id, item_has_uuid],
        "conv_invalid": conv_invalid,
        "conv_empty": conv_empty,
        "conv_checks": [conv_has_submenu, conv_has_link, conv_has_kind, conv_has_new_tab],
    }))
}
