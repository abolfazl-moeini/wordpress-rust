//! Differential check for Slice 44 (`theme:tags-core-classes-batch9`):
//! - `wp-includes/class-pop3.php`: `POP3` (class + 20 methods) + `stripos` (22 symbols)
//! - `wp-includes/rss.php`: `MagpieRSS` (13), `RSSCache` (11), 12 functions + `load_feed_engine` (37 new symbols)
//! - `wp-includes/class-snoopy.php`: `Snoopy` (class + 20 methods, 21 symbols)

use crate::Ctx;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::sync::{Arc, Mutex};
use wprs_feeds::rss_magpie::{
    MagpieField, MagpieRss, RssCache, fetch_remote_file_from_parts, fetch_rss_with,
    fire_load_feed_engine, format_get_rss, format_wp_rss, is_client_error, is_error, is_info,
    is_redirect, is_server_error, is_success, parse_w3cdtf, response_to_rss,
};
use wprs_hooks::{Callback, HookContext};
use wprs_http_client::class_snoopy::{Snoopy, SnoopyFormVal};
use wprs_mail::class_pop3::{Pop3Client, Pop3Transport, pop3_stripos};
use wprs_options::transients;
use wprs_php::Value;

fn hook_cb<F>(f: F, accepted_args: i64) -> Callback<Ctx>
where
    F: Fn(&mut Ctx, &[Value]) -> Value + Send + Sync + 'static,
{
    Callback {
        function: Arc::new(f),
        accepted_args,
    }
}

pub fn run(ctx: &mut Ctx, args: &[Json]) -> Result<Json, String> {
    let op = args
        .first()
        .and_then(|v| v.get("op"))
        .and_then(Json::as_str)
        .unwrap_or("");
    match op {
        "pop3_client" => Ok(run_pop3()),
        "magpie_rss" => run_magpie_rss(ctx),
        "snoopy_client" => Ok(run_snoopy()),
        other => Err(format!("unknown core_classes_batch9 op: {other}")),
    }
}

fn run_pop3() -> Json {
    // 1. Constructor, helpers, offline error paths
    let mut p0 = Pop3Client::new("mail.example.test", Some(15));
    let ctor_vals = json!([p0.mailserver, p0.timeout, p0.buffer, p0.update_timer()]);
    let p_empty_connect = {
        let mut pe = Pop3Client::new("", None);
        let ok = pe.connect("", None);
        json!([ok, pe.error])
    };
    let no_conn_user = p0.user("alice");
    let no_conn_err = p0.error.clone();
    let empty_user = p0.user("");
    let empty_user_err = p0.error.clone();

    let helpers = json!({
        "is_ok": [p0.is_ok("+OK hello"), p0.is_ok("+ok lower"), p0.is_ok("-ERR nope"), p0.is_ok("")],
        "strip_clf": p0.strip_clf("hello\r\nworld\n"),
        "banner": [
            p0.parse_banner("+OK POP3 ready <123.456@host>"),
            p0.parse_banner("+OK ready <1020@host>"),
        ],
        "stripos": [
            pop3_stripos("Hello +OK World", "+ok").map(|v| v as i64),
            pop3_stripos("Hello World", "+ok").map(|v| v as i64),
        ],
    });

    // 2. Full POP3 protocol session over in-memory mock transport (mirrors PHP stream_socket_pair)
    let scripted = vec![
        "+OK POP3 ready <1896.69717@dbc.mtview.ca.us>\r\n",
        "+OK apop accepted\r\n",
        "+OK 2 320\r\n",
        "+OK 2 320\r\n",
        "+OK 1 120\r\n",
        "+OK 2 messages\r\n",
        "1 120\r\n",
        "2 200\r\n",
        "+OK top follows\r\n",
        "Subject: Hi\r\n",
        "\r\n",
        "Line 1\r\n",
        ".\r\n",
        "+OK 120 octets\r\n",
        "From: a@b.test\r\n",
        "..dot-stuffed\r\n",
        ".\r\n",
        "+OK 1 uid-one\r\n",
        "+OK uidl follows\r\n",
        "1 uid-one\r\n",
        "2 uid-two\r\n",
        ".\r\n",
        "+OK deleted\r\n",
        "+OK reset ok\r\n",
        "+OK bye\r\n",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();

    let mut p = Pop3Client::new("", Some(30));
    p.allow_apop = true;
    p.attach_transport(Pop3Transport::mock(scripted), true);
    let greeting_banner = p.banner.clone();
    let apop_count = p.apop("alice", "secret");
    let stat = p.popstat();
    let list_1 = p.pop_list_single(1);
    let list_all = p.pop_list_all();
    let top_1 = p.top(1, 1);
    let retr_1 = p.get(1);
    let uidl_1 = p.uidl_single(1);
    let uidl_all: Option<Vec<String>> = p.uidl_all().map(|m| m.into_values().collect());
    let del_1 = p.delete("1");
    let reset_ok = p.reset();
    let quit_after_reset = p.quit();

    // 3. Login via USER/PASS
    let scripted_login = vec![
        "+OK user ok\r\n",
        "+OK pass ok\r\n",
        "+OK 3 500\r\n",
        "+OK custom\r\n",
        "+OK bye\r\n",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    let mut p2 = Pop3Client::new("", None);
    p2.attach_transport(Pop3Transport::mock(scripted_login), false);
    let login_count = p2.login("bob", "pw");
    let custom_cmd = p2.send_cmd("NOOP");
    let quit_ok = p2.quit();

    json!({
        "ctor": ctor_vals,
        "empty_connect": p_empty_connect,
        "no_conn": [no_conn_user, no_conn_err, empty_user, empty_user_err],
        "helpers": helpers,
        "session": {
            "banner": greeting_banner,
            "apop_count": apop_count,
            "stat": stat,
            "list_1": list_1,
            "list_all": list_all,
            "top_1": top_1,
            "retr_1": retr_1,
            "uidl_1": uidl_1,
            "uidl_all": uidl_all,
            "del_1": del_1,
            "reset_ok": reset_ok,
            "quit_after_reset": quit_after_reset,
        },
        "login": [login_count, custom_cmd, quit_ok],
    })
}

fn magpie_map_json(map: &BTreeMap<String, MagpieField>) -> Json {
    let mut obj = serde_json::Map::new();
    for (k, v) in map {
        let jv = match v {
            MagpieField::Text(s) => json!(s),
            MagpieField::Ns(inner) => json!(inner),
        };
        obj.insert(k.clone(), jv);
    }
    Json::Object(obj)
}

fn run_magpie_rss(ctx: &mut Ctx) -> Result<Json, String> {
    // 1. load_feed_engine hook
    let fired = Arc::new(Mutex::new(0usize));
    let f1 = fired.clone();
    ctx.hooks().add(
        "load_feed_engine",
        "wprs_b9_lfe",
        20,
        hook_cb(
            move |_ctx, _a| {
                *f1.lock().unwrap() += 1;
                Value::Null
            },
            0,
        ),
    );
    fire_load_feed_engine(ctx);
    ctx.hooks().remove("load_feed_engine", "wprs_b9_lfe", 20);
    let lfe_fired = *fired.lock().unwrap() > 0;

    // 2. MagpieRSS parsing (RSS 2.0 + Atom 0.3)
    let rss_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:dc="http://purl.org/dc/elements/1.1/">
<channel>
<title>Test Feed</title>
<link>http://example.com/</link>
<description>Feed Desc</description>
<image><title>Logo</title><url>http://example.com/logo.png</url></image>
<item>
<title>Post One</title>
<link>http://example.com/p1</link>
<description>Body &lt;b&gt;one&lt;/b&gt;</description>
<dc:creator>Alice</dc:creator>
</item>
<item>
<title>Post Two</title>
<link>http://example.com/p2</link>
<description>Body two</description>
</item>
</channel>
</rss>"#;
    let rss = MagpieRss::parse(rss_xml);

    let atom_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<feed version="0.3">
<title>Atom Feed</title>
<tagline>Atom Tagline</tagline>
<link rel="alternate" href="http://example.com/atom"/>
<entry>
<title>Atom Entry</title>
<link rel="alternate" href="http://example.com/e1"/>
<summary>Atom summary</summary>
<content><b>Hello</b></content>
</entry>
</feed>"#;
    let atom = MagpieRss::parse(atom_xml);

    // 3. RSSCache methods (using transients, cleaned up afterwards)
    let mut cache = RssCache::new("/tmp/wprs_rc", Some(120));
    let url = "http://example.com/wprs-b9-feed.xml";
    let fn_hash = cache.file_name(url);
    let miss = cache.check_cache(ctx, url)?;
    let miss_get = cache.get(ctx, url)?;
    let set_key = cache.set(ctx, url, Value::String(b"cached-rss-val".to_vec()))?;
    let hit = cache.check_cache(ctx, url)?;
    let hit_val = cache
        .get(ctx, url)?
        .map(|v| String::from_utf8_lossy(&v.to_string_bytes()).into_owned());
    let _ = transients::delete(ctx, &set_key);

    let ser = cache.serialize(&Value::String(b"abc".to_vec()))?;
    let unser = cache.unserialize(&ser)?;
    cache.error("test err");

    // 4. HTTP classifiers & parse_w3cdtf
    let status_checks = json!([
        is_info(100),
        is_info(200),
        is_success(201),
        is_success(404),
        is_redirect(302),
        is_redirect(200),
        is_error(404),
        is_error(500),
        is_error(200),
        is_client_error(403),
        is_client_error(500),
        is_server_error(503),
        is_server_error(404),
    ]);
    let dates = json!([
        parse_w3cdtf("2026-11-29T12:30:45Z"),
        parse_w3cdtf("2026-11-29T14:30:45+02:00"),
        parse_w3cdtf("2026-11-29T07:30:45-05:00"),
        parse_w3cdtf("not-a-date"),
    ]);

    // 5. _fetch_remote_file + _response_to_rss + fetch_rss + wp_rss + get_rss
    let remote = fetch_remote_file_from_parts(
        200,
        vec![
            ("etag".to_string(), "\"v1\"".to_string()),
            (
                "last-modified".to_string(),
                "Sun, 29 Nov 2026 00:00:00 GMT".to_string(),
            ),
        ],
        rss_xml.to_string(),
        None,
    );
    let parsed_remote = response_to_rss(&remote).unwrap();
    let fetched = fetch_rss_with(url, |_| remote.clone());
    let wp_rss_out = format_wp_rss(fetched.as_ref(), 1);
    let get_rss_out = format_get_rss(fetched.as_ref(), 2);
    let wp_rss_fail = format_wp_rss(None, -1);

    Ok(json!({
        "lfe_fired": lfe_fired,
        "rss": {
            "is_rss": rss.is_rss(),
            "is_atom": rss.is_atom().is_some(),
            "channel_title": rss.channel.get("title").and_then(MagpieField::as_str),
            "channel_tagline": rss.channel.get("tagline").and_then(MagpieField::as_str),
            "image": magpie_map_json(&rss.image),
            "item_count": rss.items.len(),
            "item0_title": rss.items[0].get("title").and_then(MagpieField::as_str),
            "item0_summary": rss.items[0].get("summary").and_then(MagpieField::as_str),
            "item0_dc": rss.items[0].get("dc").map(|f| match f {
                MagpieField::Ns(m) => json!(m),
                MagpieField::Text(s) => json!(s),
            }),
        },
        "atom": {
            "is_atom": atom.is_atom(),
            "is_rss": atom.is_rss().is_some(),
            "channel_desc": atom.channel.get("description").and_then(MagpieField::as_str),
            "channel_link": atom.channel.get("link").and_then(MagpieField::as_str),
            "item0_title": atom.items[0].get("title").and_then(MagpieField::as_str),
            "item0_desc": atom.items[0].get("description").and_then(MagpieField::as_str),
            "item0_content": atom.items[0].get("atom_content").and_then(MagpieField::as_str),
            "map_attrs": MagpieRss::map_attrs("href", "http://a"),
        },
        "cache": {
            "base": cache.base_cache,
            "max_age": cache.max_age,
            "file_name": fn_hash,
            "miss": miss,
            "miss_get_none": miss_get.is_none(),
            "set_key": set_key,
            "hit": hit,
            "hit_val": hit_val,
            "ser": String::from_utf8_lossy(&ser),
            "unser": String::from_utf8_lossy(&unser.to_string_bytes()),
            "err": cache.error,
        },
        "status": status_checks,
        "dates": dates,
        "remote": {
            "status": remote.status,
            "etag": parsed_remote.etag,
            "last_modified": parsed_remote.last_modified,
            "wp_rss": wp_rss_out,
            "get_rss": get_rss_out,
            "wp_rss_fail": wp_rss_fail,
        },
    }))
}

struct MockHttpStream {
    rx: Cursor<Vec<u8>>,
    tx: Vec<u8>,
}

impl Read for MockHttpStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.rx.read(buf)
    }
}

impl Write for MockHttpStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.tx.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn run_snoopy() -> Json {
    let mut s = Snoopy::default();
    let default_type = s.submit_type.clone();
    s.set_submit_multipart();
    let multi_type = s.submit_type.clone();
    s.set_submit_normal();
    let normal_type = s.submit_type.clone();

    // HTML extraction helpers
    let html = r#"<html><head><script>var x=1;</script></head><body><a href="http://example.com/a">A</a> <a href='/rel'>B</a> <a href=plain.html>C</a><form action="/go"><input name="q" value="1"><select name="s"><option value="v">Opt</option></select></form><p>Hi &amp; &quot;bye&quot;</p></body></html>"#;
    let links = s.striplinks(html);
    let form = s.stripform(html);
    let text = s.striptext(html);
    s.host = "example.com".to_string();
    let expanded = s.expandlinks(
        &[
            "/root".to_string(),
            "sub/page.html".to_string(),
            "mailto:a@b.com".to_string(),
        ],
        "http://example.com/dir/index.html?x=1",
    );

    // setcookies
    s.headers = vec![
        "HTTP/1.1 200 OK\r\n".to_string(),
        "Set-Cookie: sid=abc+123; path=/\r\n".to_string(),
        "Set-Cookie: mode=dark; HttpOnly\r\n".to_string(),
    ];
    s.setcookies();
    let cookies = s.cookies.clone();

    // _prepare_post_body (normal + multipart)
    let vars = vec![
        (
            "a".to_string(),
            SnoopyFormVal::Scalar("hello world".to_string()),
        ),
        (
            "tags".to_string(),
            SnoopyFormVal::List(vec!["x".to_string(), "y".to_string()]),
        ),
    ];
    let body_normal = s.prepare_post_body(&vars, &[]);
    s.set_submit_multipart();
    let body_multi = s.prepare_post_body(&vars, &[]).unwrap_or_default();
    let multi_has_parts = body_multi.contains("name=\"a\"\r\n\r\nhello world\r\n")
        && body_multi.contains("name=\"tags\\[\\]\"\r\n\r\nx\r\n");
    s.set_submit_normal();

    // _check_timeout
    let ct_disabled = s.check_timeout(true);
    s.read_timeout = 5;
    let ct_false = s.check_timeout(false);
    let ct_true = s.check_timeout(true);
    let timed_out = s.timed_out;
    s.read_timeout = 0;
    s.timed_out = false;

    // _httprequest over mock stream (mirrors PHP stream_socket_pair)
    let raw_resp = b"HTTP/1.0 200 OK\r\nContent-Type: text/html\r\nX-Test: yes\r\n\r\n<p>Hello</p>";
    let mut mock = MockHttpStream {
        rx: Cursor::new(raw_resp.to_vec()),
        tx: Vec::new(),
    };
    s.host = "example.com".to_string();
    s.port = 80;
    s.cookies.clear();
    let req_ok = s.httprequest("/test", &mut mock, "http://example.com/test", "GET", "", "");
    let req_status = s.status;
    let req_body = s.results.clone();
    let req_sent_first = String::from_utf8_lossy(&mock.tx)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();

    // Invalid protocol & https without curl_path across fetch*/submit*
    let mut s2 = Snoopy::default();
    let fetch_bad = s2.fetch("ftp://example.com/file");
    let fetch_bad_err = s2.error.clone();
    let submit_bad = s2.submit("ftp://example.com/form", &[], &[]);
    let submit_bad_err = s2.error.clone();
    let fetchlinks_bad = s2.fetchlinks("ftp://example.com/").is_some();
    let fetchform_bad = s2.fetchform("ftp://example.com/");
    let fetchtext_bad = s2.fetchtext("ftp://example.com/");
    let submitlinks_bad = s2.submitlinks("ftp://example.com/", &[], &[]).is_some();
    let submittext_bad = s2.submittext("ftp://example.com/", &[], &[]);
    s2.curl_path = None;
    let https_nocurl = s2.fetch("https://example.com/");
    let https_submit_nocurl = s2.submit("https://example.com/", &[], &[]);
    let _ = s2.httpsrequest("/", "https://example.com/", "GET", "", "");

    json!({
        "types": [default_type, multi_type, normal_type],
        "links": links,
        "form": form,
        "text": text,
        "expanded": expanded,
        "cookies": cookies,
        "body_normal": body_normal,
        "multi_has_parts": multi_has_parts,
        "timeout": [ct_disabled, ct_false, ct_true, timed_out],
        "httprequest": [req_ok, req_status, req_body, req_sent_first],
        "bad_proto": [
            fetch_bad,
            fetch_bad_err,
            submit_bad,
            submit_bad_err,
            fetchlinks_bad,
            fetchform_bad,
            fetchtext_bad,
            submitlinks_bad,
            submittext_bad,
            https_nocurl,
            https_submit_nocurl,
        ],
    })
}
