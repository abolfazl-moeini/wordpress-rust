#![forbid(unsafe_code)]
//! Rust port of WordPress 7.1.4's stock `hello.php` (Hello Dolly v1.7.2) plugin.
//!
//! When activated, displays a random lyric from Jerry Herman's *Hello, Dolly!*
//! in the upper right of every `wp-admin` screen via `admin_notices` and injects
//! its positioning stylesheet via `admin_head`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use wprs_formatting::texturize::{TexturizeContext, wptexturize};
use wprs_hooks::HookContext;
use wprs_sdk::hooks::{ADMIN_HEAD, ADMIN_NOTICES, add_action};
use wprs_sdk::{Plugin, PluginMeta};

/// Exact 27 lyrics from WordPress 7.1.4 `wp-content/plugins/hello.php`.
pub const LYRICS: &[&str] = &[
    "Hello, Dolly",
    "Well, hello, Dolly",
    "It's so nice to have you back where you belong",
    "You're lookin' swell, Dolly",
    "I can tell, Dolly",
    "You're still glowin', you're still crowin'",
    "You're still goin' strong",
    "I feel the room swayin'",
    "While the band's playin'",
    "One of our old favorite songs from way back when",
    "So, take her wrap, fellas",
    "Dolly, never go away again",
    "Hello, Dolly",
    "Well, hello, Dolly",
    "It's so nice to have you back where you belong",
    "You're lookin' swell, Dolly",
    "I can tell, Dolly",
    "You're still glowin', you're still crowin'",
    "You're still goin' strong",
    "I feel the room swayin'",
    "While the band's playin'",
    "One of our old favorite songs from way back when",
    "So, golly, gee, fellas",
    "Have a little faith in me, fellas",
    "Dolly, never go away",
    "Promise, you'll never go away",
    "Dolly'll never go away again",
];

/// Exact CSS emitted by `dolly_css()` on `admin_head` in WordPress 7.1.4 `hello.php`.
pub const DOLLY_CSS: &str = "
\t<style type='text/css'>
\t#dolly {
\t\tfloat: right;
\t\tpadding: 5px 10px;
\t\tmargin: 0;
\t\tfont-size: 12px;
\t\tline-height: 1.6666;
\t}
\t.rtl #dolly {
\t\tfloat: left;
\t}
\t.block-editor-page #dolly {
\t\tdisplay: none;
\t}
\t@media screen and (max-width: 782px) {
\t\t#dolly,
\t\t.rtl #dolly {
\t\t\tfloat: none;
\t\t\tpadding-left: 0;
\t\t\tpadding-right: 0;
\t\t}
\t}
\t</style>
\t";

static LYRIC_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Context hooks required by `HelloDollyPlugin` to emit `admin_head` CSS and
/// `admin_notices` HTML on the active request context.
pub trait HelloDollyContext: HookContext + TexturizeContext {
    /// Current user locale (equivalent to WordPress `get_user_locale()`).
    fn hello_dolly_user_locale(&mut self) -> String;

    /// Translate the screen-reader label (`__( 'Quote from Hello Dolly song, by Jerry Herman:' )`).
    fn hello_dolly_translate(&mut self, text: &str) -> String {
        text.to_owned()
    }

    /// Append HTML emitted by `admin_head` callbacks.
    fn push_admin_head_output(&mut self, html: &str);

    /// Append HTML emitted by `admin_notices` callbacks.
    fn push_admin_notices_output(&mut self, html: &str);
}

/// Select a pseudo-random lyric index in `0..LYRICS.len()`.
fn pick_lyric_index() -> usize {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let seq = LYRIC_COUNTER.fetch_add(1, Ordering::Relaxed);
    // SplitMix64 finalizer for uniform distribution across rapid requests.
    let mut x = nanos.wrapping_add(seq.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    (x as usize) % LYRICS.len()
}

/// Port of `hello_dolly_get_lyric()` from `wp-content/plugins/hello.php`.
pub fn hello_dolly_get_lyric<C: TexturizeContext>(cx: &mut C) -> String {
    let raw = LYRICS[pick_lyric_index()];
    let bytes = wptexturize(cx, raw.as_bytes()).unwrap_or_else(|_| raw.as_bytes().to_vec());
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Format the `<p id="dolly">` notice markup matching `hello_dolly()`.
pub fn format_hello_dolly_notice(label: &str, locale: &str, chosen: &str) -> String {
    let lang = if locale.starts_with("en_") {
        ""
    } else {
        " lang=\"en\""
    };
    format!(
        "<p id=\"dolly\"><span class=\"screen-reader-text\">{label} </span><span dir=\"ltr\"{lang}>{chosen}</span></p>"
    )
}

/// Compiled-in Rust implementation of WordPress's Hello Dolly plugin (`hello.php`).
#[derive(Debug, Default, Clone, Copy)]
pub struct HelloDollyPlugin;

impl HelloDollyPlugin {
    pub const FILE: &'static str = "hello.php";
    pub const SLUG: &'static str = "hello-dolly";

    pub fn plugin_meta() -> PluginMeta {
        let mut meta = PluginMeta::new(Self::SLUG, "Hello Dolly", "1.7.2")
            .with_file(Self::FILE)
            .with_author("Matt Mullenweg")
            .with_description(
                "This is not just a plugin, it symbolizes the hope and enthusiasm of an entire generation summed up in two words sung most famously by Louis Armstrong: Hello, Dolly. When activated you will randomly see a lyric from <cite>Hello, Dolly</cite> in the upper right of your admin screen on every page.",
            )
            .with_text_domain("hello-dolly");
        meta.author_uri = "http://ma.tt/".into();
        meta.plugin_uri = "http://wordpress.org/plugins/hello-dolly/".into();
        meta.requires_wp = String::new();
        meta.requires_php = String::new();
        meta
    }
}

impl<C: HelloDollyContext + 'static> Plugin<C> for HelloDollyPlugin {
    fn meta(&self) -> PluginMeta {
        Self::plugin_meta()
    }

    fn load(&self, cx: &mut C) {
        add_action(cx, ADMIN_NOTICES, 10, |cx: &mut C| {
            let chosen = hello_dolly_get_lyric(cx);
            let locale = cx.hello_dolly_user_locale();
            let label = cx.hello_dolly_translate("Quote from Hello Dolly song, by Jerry Herman:");
            let html = format_hello_dolly_notice(&label, &locale, &chosen);
            cx.push_admin_notices_output(&html);
        });
        add_action(cx, ADMIN_HEAD, 10, |cx: &mut C| {
            cx.push_admin_head_output(DOLLY_CSS);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wprs_formatting::texturize::TexturizeState;
    use wprs_hooks::{Hooks, do_action};

    struct TestCtx {
        hooks: Hooks<Self>,
        texturize: TexturizeState,
        locale: String,
        head: String,
        notices: String,
    }

    impl TestCtx {
        fn new(locale: &str) -> Self {
            Self {
                hooks: Hooks::default(),
                texturize: TexturizeState::default(),
                locale: locale.to_owned(),
                head: String::new(),
                notices: String::new(),
            }
        }
    }

    impl HookContext for TestCtx {
        fn hooks(&mut self) -> &mut Hooks<Self> {
            &mut self.hooks
        }
    }

    impl TexturizeContext for TestCtx {
        fn texturize_state(&mut self) -> &mut TexturizeState {
            &mut self.texturize
        }
        fn shortcode_tags(&self) -> Vec<Vec<u8>> {
            Vec::new()
        }
    }

    impl HelloDollyContext for TestCtx {
        fn hello_dolly_user_locale(&mut self) -> String {
            self.locale.clone()
        }
        fn push_admin_head_output(&mut self, html: &str) {
            self.head.push_str(html);
        }
        fn push_admin_notices_output(&mut self, html: &str) {
            self.notices.push_str(html);
        }
    }

    #[test]
    fn metadata_matches_wordpress_7_1_4() {
        let meta = HelloDollyPlugin::plugin_meta();
        assert_eq!(meta.file, "hello.php");
        assert_eq!(meta.slug, "hello-dolly");
        assert_eq!(meta.name, "Hello Dolly");
        assert_eq!(meta.version, "1.7.2");
        assert_eq!(meta.author, "Matt Mullenweg");
        assert_eq!(meta.author_uri, "http://ma.tt/");
        assert_eq!(meta.plugin_uri, "http://wordpress.org/plugins/hello-dolly/");
        assert_eq!(meta.text_domain, "hello-dolly");
    }

    #[test]
    fn renders_lyric_and_css_via_wordpress_hooks() {
        let mut cx = TestCtx::new("en_US");
        HelloDollyPlugin.load(&mut cx);

        do_action(&mut cx, "admin_head", &[]);
        do_action(&mut cx, "admin_notices", &[]);

        assert!(cx.head.contains("#dolly {"));
        assert!(cx.head.contains(".rtl #dolly"));
        assert!(cx.head.contains(".block-editor-page #dolly"));
        assert!(cx.notices.starts_with("<p id=\"dolly\">"));
        assert!(
            cx.notices
                .contains("Quote from Hello Dolly song, by Jerry Herman:")
        );
        assert!(cx.notices.contains("<span dir=\"ltr\">"));
        assert!(!cx.notices.contains("lang=\"en\""));
    }

    #[test]
    fn non_english_locale_sets_lang_en() {
        let mut cx = TestCtx::new("de_DE");
        HelloDollyPlugin.load(&mut cx);
        do_action(&mut cx, "admin_notices", &[]);
        assert!(cx.notices.contains("<span dir=\"ltr\" lang=\"en\">"));
    }

    #[test]
    fn lyric_count_and_texturize() {
        assert_eq!(LYRICS.len(), 27);
        let mut cx = TestCtx::new("en_US");
        let texturized = String::from_utf8_lossy(
            &wptexturize(&mut cx, b"It's so nice to have you back where you belong").unwrap(),
        )
        .into_owned();
        assert_eq!(
            texturized,
            "It&#8217;s so nice to have you back where you belong"
        );
    }
}
