//! Client-side media processing in wp-admin (wp-includes/media.php, 7.1):
//! wp_is_client_side_media_processing_enabled, wp_get_chromium_major_version,
//! wp_set_up_cross_origin_isolation's output buffer
//! (wp_add_crossorigin_attributes) and the cross-origin pass over
//! wp_print_media_templates' output (media-template.php).
use super::page::lossy;
use crate::Ctx;
use wprs_html::tag_processor::{Attribute, AttributeValue, Query, TagProcessor};

/// wp_is_client_side_media_processing_enabled() for a plain-HTTP request:
/// a `localhost` or `*.localhost` Host. Callers have checked that the
/// `wp_client_side_media_processing_enabled` filter has no callbacks.
pub(crate) fn enabled(ctx: &Ctx) -> bool {
    let host = lossy(&ctx.request_host).to_ascii_lowercase();
    // strtok( $host, ':' ): the part before the first colon.
    let host = host.split(':').find(|part| !part.is_empty()).unwrap_or("");
    host == "localhost" || host.ends_with(".localhost")
}

/// wp_get_chromium_major_version(): `Chrome/(\d+)` in the User-Agent.
pub(crate) fn chromium_major_version(ctx: &Ctx) -> Option<i64> {
    let ua = lossy(ctx.user_agent.as_ref()?);
    if ua.is_empty() {
        return None;
    }
    let at = ua.find("Chrome/")?;
    let digits: String = ua[at + 7..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    if digits.is_empty() {
        return None;
    }
    // (int) of a digit run that overflows saturates, as PHP's does.
    Some(digits.parse::<i64>().unwrap_or(i64::MAX))
}

/// wp_add_crossorigin_attributes( $html ).
pub(crate) fn add_crossorigin_attributes(site_url: &[u8], html: &[u8]) -> Vec<u8> {
    let mut processor = TagProcessor::new(html.to_vec());
    let attributes = |tag: &[u8]| -> Option<&'static [&'static [u8]]> {
        match tag {
            b"AUDIO" => Some(&[b"src"]),
            b"LINK" => Some(&[b"href"]),
            b"SCRIPT" => Some(&[b"src"]),
            b"VIDEO" => Some(&[b"src", b"poster"]),
            b"SOURCE" => Some(&[b"src"]),
            _ => None,
        }
    };
    while processor.next_tag(None) {
        let Some(tag) = processor.get_tag() else {
            continue;
        };
        let Some(names) = attributes(&tag) else {
            continue;
        };
        if processor.get_attribute(b"crossorigin").is_some() {
            continue;
        }
        if tag == b"AUDIO" || tag == b"VIDEO" {
            processor.set_bookmark(b"audio-video-parent");
        }
        processor.set_bookmark(b"resume");
        let mut sought = false;
        let mut is_cross_origin = false;
        for name in names {
            // is_string( $url ): a boolean attribute is `true`, not a string.
            if let Some(Attribute::Value(url)) = processor.get_attribute(name)
                && !url.starts_with(site_url)
                && !url.starts_with(b"/")
            {
                is_cross_origin = true;
            }
            if is_cross_origin {
                break;
            }
        }
        if is_cross_origin {
            if tag == b"SOURCE" {
                sought = processor.seek(b"audio-video-parent");
                if sought {
                    processor
                        .set_attribute(b"crossorigin", AttributeValue::Text(b"anonymous".to_vec()));
                }
            } else {
                processor
                    .set_attribute(b"crossorigin", AttributeValue::Text(b"anonymous".to_vec()));
            }
            if sought {
                processor.seek(b"resume");
                processor.release_bookmark(b"audio-video-parent");
            }
        }
    }
    processor.get_updated_html()
}

/// wp_print_media_templates() with cross-origin isolation enabled: every
/// AUDIO and VIDEO tag inside a `<script type="text/html">` template gets
/// crossorigin="anonymous" unless it has a string crossorigin attribute.
pub(crate) fn media_templates(html: &[u8]) -> Vec<u8> {
    let mut scripts = TagProcessor::new(html.to_vec());
    let query = Query {
        tag_name: Some(b"SCRIPT".to_vec()),
        ..Query::default()
    };
    while scripts.next_tag(Some(&query)) {
        if scripts.get_attribute(b"type") != Some(Attribute::Value(b"text/html".to_vec())) {
            continue;
        }
        let mut template = TagProcessor::new(scripts.get_modifiable_text());
        while template.next_tag(None) {
            if matches!(template.get_tag().as_deref(), Some(b"AUDIO" | b"VIDEO"))
                && !matches!(
                    template.get_attribute(b"crossorigin"),
                    Some(Attribute::Value(_))
                )
            {
                template.set_attribute(b"crossorigin", AttributeValue::Text(b"anonymous".to_vec()));
            }
        }
        let updated = template.get_updated_html();
        scripts.set_modifiable_text(&updated);
    }
    scripts.get_updated_html()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossorigin_only_for_cross_origin_urls() {
        let html = br#"<script src="http://site/a.js"></script><script src="https://cdn/b.js"></script><link href="/c.css"><video src="https://cdn/v.mp4"><source src="x"></video><audio><source src="https://cdn/a.mp3"></audio>"#;
        let out = add_crossorigin_attributes(b"http://site", html);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            r#"<script src="http://site/a.js"></script><script crossorigin="anonymous" src="https://cdn/b.js"></script><link href="/c.css"><video crossorigin="anonymous" src="https://cdn/v.mp4"><source src="x"></video><audio crossorigin="anonymous"><source src="https://cdn/a.mp3"></audio>"#
        );
    }

    #[test]
    fn media_templates_mark_audio_and_video() {
        let html = br#"<script type="text/html" id="t"><audio controls><video crossorigin="use-credentials"><img src="x"></script><script>var a = "<video>";</script>"#;
        let out = media_templates(html);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            r#"<script type="text/html" id="t"><audio crossorigin="anonymous" controls><video crossorigin="use-credentials"><img src="x"></script><script>var a = "<video>";</script>"#
        );
    }
}
