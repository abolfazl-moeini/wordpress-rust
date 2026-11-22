//! WordPress oEmbed consumer API (`wp-includes/class-wp-oembed.php`, `wp-includes/embed.php`).
//!
//! Implements `WP_oEmbed` (sanctioned provider list, wildcard-to-regex matching,
//! `<link>` discovery, JSON/XML provider fetching, `data2html`, `_strip_newlines`),
//! `wp_oembed_ensure_format`, and `wp_embed_defaults`.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json};
use wprs_formatting::html401::html_entity_decode_compat;
use wprs_formatting::protocols::bad_protocol;
use wprs_formatting::query_arg::{add_query_arg, urlencode};
use wprs_hooks::apply_filters;
use wprs_php::pcre::{preg_match, preg_quote};
use wprs_php::{Key, PhpArray, Value};

use crate::{
    HttpContext, RequestArgs, wp_remote_retrieve_body, wp_remote_retrieve_response_code,
    wp_safe_remote_get,
};

/// Result of an oEmbed provider fetch (`stdClass` in PHP).
pub type OEmbedData = Map<String, Json>;

/// Arguments accepted by `WP_oEmbed::get_provider`, `fetch`, `get_data`, and `get_html`.
#[derive(Debug, Clone)]
pub struct OEmbedArgs {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub discover: bool,
}

impl Default for OEmbedArgs {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            discover: true,
        }
    }
}

/// A single oEmbed provider entry: `(match_mask, endpoint, is_regex)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderEntry {
    pub match_mask: String,
    pub endpoint: String,
    pub is_regex: bool,
}

/// `wp_embed_defaults( $url )`: default `(width, height)` for oEmbed requests.
pub fn wp_embed_defaults(_url: &str) -> (i64, i64) {
    let width = 500_i64;
    let height = ((width as f64 * 1.5).ceil() as i64).min(1000);
    (width, height)
}

/// `wp_oembed_ensure_format( $format )`: normalizes format to `"json"` or `"xml"`.
pub fn wp_oembed_ensure_format(format: &str) -> &'static str {
    if format == "xml" { "xml" } else { "json" }
}

/// Sanctioned oEmbed providers matching `WP_oEmbed::__construct()` in WordPress 7.1.
fn default_providers(home_url: &str) -> Vec<ProviderEntry> {
    let host = String::from_utf8_lossy(&urlencode(home_url.as_bytes())).into_owned();
    let vp_endpoint = format!("https://public-api.wordpress.com/oembed/?for={host}");
    let entries: &[(&str, &str)] = &[
        (
            r"#https?://((m|www)\.)?youtube\.com/watch.*#i",
            "https://www.youtube.com/oembed",
        ),
        (
            r"#https?://((m|www)\.)?youtube\.com/playlist.*#i",
            "https://www.youtube.com/oembed",
        ),
        (
            r"#https?://((m|www)\.)?youtube\.com/shorts/*#i",
            "https://www.youtube.com/oembed",
        ),
        (
            r"#https?://((m|www)\.)?youtube\.com/live/*#i",
            "https://www.youtube.com/oembed",
        ),
        (
            r"#https?://youtu\.be/.*#i",
            "https://www.youtube.com/oembed",
        ),
        (
            r"#https?://(.+\.)?vimeo\.com/.*#i",
            "https://vimeo.com/api/oembed.{format}",
        ),
        (
            r"#https?://(www\.)?dailymotion\.com/.*#i",
            "https://www.dailymotion.com/services/oembed",
        ),
        (
            r"#https?://dai\.ly/.*#i",
            "https://www.dailymotion.com/services/oembed",
        ),
        (
            r"#https?://(www\.)?flickr\.com/.*#i",
            "https://www.flickr.com/services/oembed/",
        ),
        (
            r"#https?://flic\.kr/.*#i",
            "https://www.flickr.com/services/oembed/",
        ),
        (
            r"#https?://(.+\.)?smugmug\.com/.*#i",
            "https://api.smugmug.com/services/oembed/",
        ),
        (
            r"#https?://(www\.)?scribd\.com/(doc|document)/.*#i",
            "https://www.scribd.com/services/oembed",
        ),
        (
            r"#https?://wordpress\.tv/.*#i",
            "https://wordpress.tv/oembed/",
        ),
        (
            r"#https?://(.+\.)?crowdsignal\.net/.*#i",
            "https://api.crowdsignal.com/oembed",
        ),
        (
            r"#https?://(.+\.)?polldaddy\.com/.*#i",
            "https://api.crowdsignal.com/oembed",
        ),
        (
            r"#https?://poll\.fm/.*#i",
            "https://api.crowdsignal.com/oembed",
        ),
        (
            r"#https?://(.+\.)?survey\.fm/.*#i",
            "https://api.crowdsignal.com/oembed",
        ),
        (
            r"#https?://(www\.)?twitter\.com/\w{1,15}/status(es)?/.*#i",
            "https://publish.twitter.com/oembed",
        ),
        (
            r"#https?://(www\.)?twitter\.com/\w{1,15}$#i",
            "https://publish.twitter.com/oembed",
        ),
        (
            r"#https?://(www\.)?twitter\.com/\w{1,15}/likes$#i",
            "https://publish.twitter.com/oembed",
        ),
        (
            r"#https?://(www\.)?twitter\.com/\w{1,15}/lists/.*#i",
            "https://publish.twitter.com/oembed",
        ),
        (
            r"#https?://(www\.)?twitter\.com/\w{1,15}/timelines/.*#i",
            "https://publish.twitter.com/oembed",
        ),
        (
            r"#https?://(www\.)?twitter\.com/i/moments/.*#i",
            "https://publish.twitter.com/oembed",
        ),
        (
            r"#https?://(www\.)?soundcloud\.com/.*#i",
            "https://soundcloud.com/oembed",
        ),
        (
            r"#https?://(open|play)\.spotify\.com/.*#i",
            "https://embed.spotify.com/oembed/",
        ),
        (
            r"#https?://(www\.)?issuu\.com/.+/docs/.+#i",
            "https://issuu.com/oembed_wp",
        ),
        (
            r"#https?://(www\.)?mixcloud\.com/.*#i",
            "https://app.mixcloud.com/oembed/",
        ),
        (
            r"#https?://(www\.|embed\.)?ted\.com/talks/.*#i",
            "https://www.ted.com/services/v1/oembed.{format}",
        ),
        (
            r"#https?://(www\.)?(animoto|video214)\.com/play/.*#i",
            "https://animoto.com/oembeds/create",
        ),
        (
            r"#https?://(.+)\.tumblr\.com/.*#i",
            "https://www.tumblr.com/oembed/1.0",
        ),
        (
            r"#https?://(www\.)?kickstarter\.com/projects/.*#i",
            "https://www.kickstarter.com/services/oembed",
        ),
        (
            r"#https?://kck\.st/.*#i",
            "https://www.kickstarter.com/services/oembed",
        ),
        (r"#https?://cloudup\.com/.*#i", "https://cloudup.com/oembed"),
        (
            r"#https?://((legacy|www)\.)?reverbnation\.com/.*#i",
            "https://legacy.reverbnation.com/oembed",
        ),
        (r"#https?://videopress\.com/v/.*#", vp_endpoint.as_str()),
        (
            r"#https?://(www\.)?reddit\.com/r/[^/]+/comments/.*#i",
            "https://www.reddit.com/oembed",
        ),
        (
            r"#https?://(www\.)?speakerdeck\.com/.*#i",
            "https://speakerdeck.com/oembed.{format}",
        ),
        (
            r"#https?://([a-z0-9-]+\.)?amazon\.(com|com\.mx|com\.br|ca)/.*#i",
            "https://read.amazon.com/kp/api/oembed",
        ),
        (
            r"#https?://([a-z0-9-]+\.)?amazon\.(co\.uk|de|fr|it|es|in|nl|ru)/.*#i",
            "https://read.amazon.co.uk/kp/api/oembed",
        ),
        (
            r"#https?://([a-z0-9-]+\.)?amazon\.(co\.jp|com\.au)/.*#i",
            "https://read.amazon.com.au/kp/api/oembed",
        ),
        (
            r"#https?://([a-z0-9-]+\.)?amazon\.cn/.*#i",
            "https://read.amazon.cn/kp/api/oembed",
        ),
        (
            r"#https?://(www\.)?a\.co/.*#i",
            "https://read.amazon.com/kp/api/oembed",
        ),
        (
            r"#https?://(www\.)?amzn\.to/.*#i",
            "https://read.amazon.com/kp/api/oembed",
        ),
        (
            r"#https?://(www\.)?amzn\.eu/.*#i",
            "https://read.amazon.co.uk/kp/api/oembed",
        ),
        (
            r"#https?://(www\.)?amzn\.in/.*#i",
            "https://read.amazon.in/kp/api/oembed",
        ),
        (
            r"#https?://(www\.)?amzn\.asia/.*#i",
            "https://read.amazon.com.au/kp/api/oembed",
        ),
        (
            r"#https?://(www\.)?z\.cn/.*#i",
            "https://read.amazon.cn/kp/api/oembed",
        ),
        (
            r"#https?://(www\.)?tiktok\.com/.*/video/.*#i",
            "https://www.tiktok.com/oembed",
        ),
        (
            r"#https?://(www\.)?tiktok\.com/@.*#i",
            "https://www.tiktok.com/oembed",
        ),
        (
            r"#https?://([a-z]{2}|www)\.pinterest\.com(\.(au|mx))?/.*#i",
            "https://www.pinterest.com/oembed.json",
        ),
        (
            r"#https?://(www\.)?wolframcloud\.com/obj/.+#i",
            "https://www.wolframcloud.com/oembed",
        ),
        (r"#https?://pca\.st/.+#i", "https://pca.st/oembed.json"),
        (
            r"#https?://((play|www)\.)?anghami\.com/.*#i",
            "https://api.anghami.com/rest/v1/oembed.view",
        ),
        (
            r"#https?://bsky\.app/profile/.*/post/.*#i",
            "https://embed.bsky.app/oembed",
        ),
        (
            r"#https?://(www\.)?canva\.com/design/.*/view.*#i",
            "https://canva.com/_oembed",
        ),
    ];
    entries
        .iter()
        .map(|(mask, ep)| ProviderEntry {
            match_mask: (*mask).to_string(),
            endpoint: (*ep).to_string(),
            is_regex: true,
        })
        .collect()
}

/// `WP_oEmbed` consumer client.
#[derive(Debug, Clone)]
pub struct WpOEmbed {
    pub providers: Vec<ProviderEntry>,
}

impl WpOEmbed {
    /// Construct `WP_oEmbed` with the default sanctioned provider list and `oembed_providers` filter.
    pub fn new<C: HttpContext>(ctx: &mut C) -> Self {
        let home = ctx.home_url();
        let initial = default_providers(&home);
        let mut arr = PhpArray::new();
        for p in &initial {
            let mut pair = PhpArray::new();
            pair.insert(Key::Int(0), Value::String(p.endpoint.as_bytes().to_vec()));
            pair.insert(Key::Int(1), Value::Bool(p.is_regex));
            arr.insert(
                Key::String(p.match_mask.as_bytes().to_vec()),
                Value::Array(pair),
            );
        }
        let filtered = apply_filters(ctx, "oembed_providers", Value::Array(arr), &[]);
        let providers = if let Value::Array(map) = filtered {
            let mut out = Vec::new();
            for (k, v) in map.iter() {
                let Key::String(mask_bytes) = k else {
                    continue;
                };
                let Value::Array(pair) = v else {
                    continue;
                };
                let Some(Value::String(ep_bytes)) = pair.get(&Key::Int(0)) else {
                    continue;
                };
                let is_regex = pair.get(&Key::Int(1)).map(|b| b.to_bool()).unwrap_or(false);
                out.push(ProviderEntry {
                    match_mask: String::from_utf8_lossy(mask_bytes).into_owned(),
                    endpoint: String::from_utf8_lossy(ep_bytes).into_owned(),
                    is_regex,
                });
            }
            out
        } else {
            initial
        };
        Self { providers }
    }

    /// Add a provider entry (`wp_oembed_add_provider`).
    pub fn add_provider(&mut self, format: &str, provider: &str, regex: bool) {
        if let Some(existing) = self.providers.iter_mut().find(|p| p.match_mask == format) {
            existing.endpoint = provider.to_string();
            existing.is_regex = regex;
        } else {
            self.providers.push(ProviderEntry {
                match_mask: format.to_string(),
                endpoint: provider.to_string(),
                is_regex: regex,
            });
        }
    }

    /// Remove a provider entry (`wp_oembed_remove_provider`).
    pub fn remove_provider(&mut self, format: &str) -> bool {
        let before = self.providers.len();
        self.providers.retain(|p| p.match_mask != format);
        self.providers.len() != before
    }

    /// `WP_oEmbed::get_provider( $url, $args )`.
    pub fn get_provider<C: HttpContext>(
        &self,
        ctx: &mut C,
        url: &str,
        discover: bool,
    ) -> Option<String> {
        for entry in &self.providers {
            let pattern = if entry.is_regex {
                entry.match_mask.clone()
            } else {
                let with_token = entry.match_mask.replace('*', "___wildcard___");
                let quoted =
                    String::from_utf8_lossy(&preg_quote(with_token.as_bytes(), Some(b'#')))
                        .into_owned();
                let re = format!("#{}#i", quoted.replace("___wildcard___", "(.+)"));
                if let Some(rest) = re.strip_prefix("#http\\://") {
                    format!("#https?\\://{rest}")
                } else {
                    re
                }
            };
            if let Ok(Some(_)) = preg_match(pattern.as_bytes(), url.as_bytes()) {
                return Some(entry.endpoint.replace("{format}", "json"));
            }
        }
        if discover {
            return self.discover(ctx, url);
        }
        None
    }

    /// `WP_oEmbed::discover( $url )`: inspect `<link>` tags in the target URL's `<head>`.
    pub fn discover<C: HttpContext>(&self, ctx: &mut C, url: &str) -> Option<String> {
        let args = RequestArgs {
            limit_response_size: Some(153_600),
            ..Default::default()
        };
        let resp = wp_safe_remote_get(ctx, url, args).ok()?;
        let body = wp_remote_retrieve_body(&resp);
        if body.is_empty() {
            return None;
        }
        let html_str = String::from_utf8_lossy(body);
        let head = match find_ascii_ci(&html_str, "</head>") {
            Some(pos) if pos > 0 => &html_str[..pos],
            _ => html_str.as_ref(),
        };

        let linktypes = [
            ("application/json+oembed", "json"),
            ("text/xml+oembed", "xml"),
            ("application/xml+oembed", "xml"),
        ];
        let head_lower = head.to_ascii_lowercase();
        if !linktypes.iter().any(|(lt, _)| head_lower.contains(lt)) {
            return None;
        }

        let mut json_provider: Option<String> = None;
        let mut xml_provider: Option<String> = None;

        for tag_inner in extract_link_tags(head) {
            let atts = parse_html_atts(tag_inner);
            let Some(link_type) = atts.get("type") else {
                continue;
            };
            let Some((_, fmt)) = linktypes
                .iter()
                .find(|(lt, _)| lt.eq_ignore_ascii_case(link_type))
            else {
                continue;
            };
            let Some(href) = atts.get("href").filter(|h| !h.is_empty()) else {
                continue;
            };
            let decoded =
                String::from_utf8_lossy(&html_entity_decode_compat(href.as_bytes())).into_owned();
            if *fmt == "json" {
                json_provider = Some(decoded);
                break;
            } else if *fmt == "xml" && xml_provider.is_none() {
                xml_provider = Some(decoded);
            }
        }

        json_provider.or(xml_provider)
    }

    /// `WP_oEmbed::fetch( $provider, $url, $args )`.
    pub fn fetch<C: HttpContext>(
        &self,
        ctx: &mut C,
        provider: &str,
        url: &str,
        args: &OEmbedArgs,
    ) -> Option<OEmbedData> {
        let (def_w, def_h) = wp_embed_defaults(url);
        let width = args.width.unwrap_or(def_w);
        let height = args.height.unwrap_or(def_h);

        let prov = add_query_arg(
            ctx,
            &[
                (
                    b"maxwidth".to_vec(),
                    Value::String(width.to_string().into_bytes()),
                ),
                (
                    b"maxheight".to_vec(),
                    Value::String(height.to_string().into_bytes()),
                ),
                (b"url".to_vec(), Value::String(urlencode(url.as_bytes()))),
                (b"dnt".to_vec(), Value::String(b"1".to_vec())),
            ],
            provider.as_bytes(),
        )
        .ok()?;

        let filtered = apply_filters(
            ctx,
            "oembed_fetch_url",
            Value::String(prov),
            &[
                Value::String(url.as_bytes().to_vec()),
                Value::Array(PhpArray::new()),
            ],
        );
        let Value::String(prov_bytes) = filtered else {
            return None;
        };

        for format in ["json", "xml"] {
            let full_url = add_query_arg(
                ctx,
                &[(
                    b"format".to_vec(),
                    Value::String(format.as_bytes().to_vec()),
                )],
                &prov_bytes,
            )
            .ok()?;
            let full_url_str = String::from_utf8_lossy(&full_url).into_owned();
            let resp = match wp_safe_remote_get(ctx, &full_url_str, RequestArgs::default()) {
                Ok(r) => r,
                Err(_) => return None,
            };
            if wp_remote_retrieve_response_code(&resp) == 501 {
                continue;
            }
            let body = wp_remote_retrieve_body(&resp);
            if body.is_empty() {
                return None;
            }
            let body_str = String::from_utf8_lossy(body);
            return if format == "json" {
                parse_json_oembed(&body_str)
            } else {
                parse_xml_oembed(&body_str)
            };
        }
        None
    }

    /// `WP_oEmbed::get_data( $url, $args )`.
    pub fn get_data<C: HttpContext>(
        &self,
        ctx: &mut C,
        url: &str,
        args: &OEmbedArgs,
    ) -> Option<OEmbedData> {
        let provider = self.get_provider(ctx, url, args.discover)?;
        self.fetch(ctx, &provider, url, args)
    }

    /// `WP_oEmbed::data2html( $data, $url )`.
    pub fn data2html<C: HttpContext>(
        &self,
        ctx: &mut C,
        data: &OEmbedData,
        url: &str,
    ) -> Option<String> {
        let kind = data.get("type").and_then(Json::as_str)?;
        let html = match kind {
            "photo" => {
                let img_url = data
                    .get("url")
                    .and_then(Json::as_str)
                    .filter(|s| !s.is_empty())?;
                let width = json_numeric_str(data.get("width")?)?;
                let height = json_numeric_str(data.get("height")?)?;
                let title = data.get("title").and_then(Json::as_str).unwrap_or("");
                format!(
                    "<a href=\"{}\"><img src=\"{}\" alt=\"{}\" width=\"{}\" height=\"{}\" /></a>",
                    esc_url_basic(url),
                    esc_url_basic(img_url),
                    esc_attr_basic(title),
                    esc_attr_basic(&width),
                    esc_attr_basic(&height),
                )
            }
            "video" | "rich" => {
                let h = data
                    .get("html")
                    .and_then(Json::as_str)
                    .filter(|s| !s.is_empty())?;
                h.to_string()
            }
            "link" => {
                let title = data
                    .get("title")
                    .and_then(Json::as_str)
                    .filter(|s| !s.is_empty())?;
                format!(
                    "<a href=\"{}\">{}</a>",
                    esc_url_basic(url),
                    esc_html_basic(title)
                )
            }
            _ => return None,
        };

        let stripped = strip_newlines(&html);
        let filtered = apply_filters(
            ctx,
            "oembed_dataparse",
            Value::String(stripped.as_bytes().to_vec()),
            &[Value::Null, Value::String(url.as_bytes().to_vec())],
        );
        match filtered {
            Value::String(s) => Some(String::from_utf8_lossy(&s).into_owned()),
            Value::Bool(false) | Value::Null => None,
            _ => Some(stripped),
        }
    }

    /// `WP_oEmbed::get_html( $url, $args )`.
    pub fn get_html<C: HttpContext>(
        &self,
        ctx: &mut C,
        url: &str,
        args: &OEmbedArgs,
    ) -> Option<String> {
        let pre = apply_filters(
            ctx,
            "pre_oembed_result",
            Value::Null,
            &[
                Value::String(url.as_bytes().to_vec()),
                Value::Array(PhpArray::new()),
            ],
        );
        match pre {
            Value::Null => {}
            Value::Bool(false) => return None,
            Value::String(s) => return Some(String::from_utf8_lossy(&s).into_owned()),
            _ => return None,
        }

        let data = self.get_data(ctx, url, args)?;
        let html = self.data2html(ctx, &data, url);
        let html_val = match &html {
            Some(h) => Value::String(h.as_bytes().to_vec()),
            None => Value::Bool(false),
        };
        let filtered = apply_filters(
            ctx,
            "oembed_result",
            html_val,
            &[
                Value::String(url.as_bytes().to_vec()),
                Value::Array(PhpArray::new()),
            ],
        );
        match filtered {
            Value::String(s) => Some(String::from_utf8_lossy(&s).into_owned()),
            _ => None,
        }
    }
}

/// `WP_oEmbed::_parse_json`.
pub fn parse_json_oembed(body: &str) -> Option<OEmbedData> {
    match serde_json::from_str::<Json>(body.trim()) {
        Ok(Json::Object(map)) if !map.is_empty() => Some(map),
        _ => None,
    }
}

/// `WP_oEmbed::_parse_xml` / `_parse_xml_body`: flat `<oembed>` XML without DOCTYPE.
pub fn parse_xml_oembed(body: &str) -> Option<OEmbedData> {
    let trimmed = body.trim();
    if trimmed.is_empty() || trimmed.to_ascii_uppercase().contains("<!DOCTYPE") {
        return None;
    }
    let start = trimmed.find("<oembed")?;
    let after_open = trimmed[start..].find('>')? + start + 1;
    let end = trimmed[after_open..].rfind("</oembed>")? + after_open;
    let inner = &trimmed[after_open..end];

    let mut map = OEmbedData::new();
    let mut rest = inner;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        if rest.starts_with('/') || rest.starts_with('!') || rest.starts_with('?') {
            if let Some(gt) = rest.find('>') {
                rest = &rest[gt + 1..];
                continue;
            }
            break;
        }
        let Some(gt) = rest.find('>') else {
            break;
        };
        let tag_header = rest[..gt].trim();
        let self_closing = tag_header.ends_with('/');
        let tag_name = tag_header
            .trim_end_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("");
        rest = &rest[gt + 1..];
        if tag_name.is_empty() {
            continue;
        }
        if self_closing {
            map.insert(tag_name.to_string(), Json::String(String::new()));
            continue;
        }
        let close_tag = format!("</{tag_name}>");
        let close_pos = rest.find(&close_tag)?;
        let raw_val = &rest[..close_pos];
        let val = decode_xml_text(raw_val);
        map.insert(tag_name.to_string(), Json::String(val));
        rest = &rest[close_pos + close_tag.len()..];
    }
    Some(map)
}

fn decode_xml_text(raw: &str) -> String {
    let t = raw.trim();
    if let Some(inner) = t
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
    {
        return inner.to_string();
    }
    String::from_utf8_lossy(&html_entity_decode_compat(raw.as_bytes())).into_owned()
}

/// `WP_oEmbed::_strip_newlines`: strip `\r\n` and `\n` outside `<pre>...</pre>`.
pub fn strip_newlines(html: &str) -> String {
    if !html.contains('\n') {
        return html.to_string();
    }
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(pre_start) = find_ascii_ci(rest, "<pre") {
        let before = &rest[..pre_start];
        out.push_str(&before.replace("\r\n", "").replace('\n', ""));
        let after_pre = &rest[pre_start..];
        if let Some(pre_end) = find_ascii_ci(after_pre, "</pre>") {
            let end_idx = pre_end + "</pre>".len();
            out.push_str(&after_pre[..end_idx]);
            rest = &after_pre[end_idx..];
        } else {
            out.push_str(&after_pre.replace("\r\n", "").replace('\n', ""));
            return out;
        }
    }
    out.push_str(&rest.replace("\r\n", "").replace('\n', ""));
    out
}

fn find_ascii_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack
        .to_ascii_lowercase()
        .find(&needle.to_ascii_lowercase())
}

fn extract_link_tags(html: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let lower = html.to_ascii_lowercase();
    let mut pos = 0;
    while let Some(idx) = lower[pos..].find("<link") {
        let start = pos + idx + 5;
        let next_ch = html.as_bytes().get(start).copied();
        if !matches!(next_ch, Some(b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>')) {
            pos = start;
            continue;
        }
        if let Some(end) = html[start..].find('>') {
            let inner = html[start..start + end].trim_end_matches('/');
            if !inner.contains('<') {
                out.push(inner);
            }
            pos = start + end + 1;
        } else {
            break;
        }
    }
    out
}

fn parse_html_atts(input: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        if i == name_start {
            break;
        }
        let name = input[name_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let val = if bytes[i] == b'"' || bytes[i] == b'\'' {
            let q = bytes[i];
            i += 1;
            let v_start = i;
            while i < bytes.len() && bytes[i] != q {
                i += 1;
            }
            let v = input[v_start..i].to_string();
            if i < bytes.len() {
                i += 1;
            }
            v
        } else {
            let v_start = i;
            while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            input[v_start..i].to_string()
        };
        out.insert(name, val);
    }
    out
}

fn json_numeric_str(v: &Json) -> Option<String> {
    match v {
        Json::Number(n) => Some(n.to_string()),
        Json::String(s) if s.parse::<f64>().is_ok() => Some(s.clone()),
        _ => None,
    }
}

fn esc_url_basic(url: &str) -> String {
    let mut allowed = PhpArray::new();
    allowed.insert(Key::Int(0), Value::String(b"http".to_vec()));
    allowed.insert(Key::Int(1), Value::String(b"https".to_vec()));
    let cleaned = bad_protocol(url.trim().as_bytes(), &allowed).unwrap_or_default();
    let s = String::from_utf8_lossy(&cleaned);
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
}

fn esc_attr_basic(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn esc_html_basic(s: &str) -> String {
    esc_attr_basic(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_newlines_preserves_pre() {
        let html = "<div>\n<p>hi</p>\n<pre>\nkeep\nme\n</pre>\n</div>";
        assert_eq!(
            strip_newlines(html),
            "<div><p>hi</p><pre>\nkeep\nme\n</pre></div>"
        );
    }

    #[test]
    fn test_parse_xml_oembed_rejects_doctype() {
        let xml = "<!DOCTYPE foo><oembed><type>photo</type></oembed>";
        assert!(parse_xml_oembed(xml).is_none());
    }

    #[test]
    fn test_parse_xml_oembed_cdata_and_entities() {
        let xml = "<oembed><type>rich</type><title>A &amp; B</title><html><![CDATA[<b>hi</b>]]></html></oembed>";
        let parsed = parse_xml_oembed(xml).expect("valid xml");
        assert_eq!(parsed.get("type").and_then(Json::as_str), Some("rich"));
        assert_eq!(parsed.get("title").and_then(Json::as_str), Some("A & B"));
        assert_eq!(parsed.get("html").and_then(Json::as_str), Some("<b>hi</b>"));
    }
}
