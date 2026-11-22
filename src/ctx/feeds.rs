use crate::*;

impl wprs_feeds::FeedContext for Ctx {
    fn feed_state(&mut self) -> &mut wprs_feeds::FeedState {
        &mut self.feed
    }
    fn conditional_headers(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
        (
            wprs_rest::RestContext::request_header(self, "if-none-match"),
            wprs_rest::RestContext::request_header(self, "if-modified-since"),
        )
    }
    fn request_uri(&self) -> Vec<u8> {
        self.request_uri.clone()
    }
    fn request_host(&self) -> Vec<u8> {
        self.request_host.clone()
    }
    /// The only bundled theme is the block theme Twenty Twenty-Five.
    fn is_block_theme(&self) -> bool {
        self.theme.classic.theme.is_none()
    }
    fn theme_supports_html5(&mut self, kind: &str) -> Option<bool> {
        if wprs_theme::classic::loaded(self).is_none() {
            // _add_default_theme_supports() for block themes.
            return Some(true);
        }
        wprs_theme::classic::supports::current_theme_supports(
            self,
            "html5",
            &[wprs_php::Value::String(kind.as_bytes().to_vec())],
        )
        .ok()
    }
    fn version(&self) -> &'static str {
        "7.1.4"
    }
    /// WP_ADMIN is defined by every wp-admin entry point.
    fn is_admin(&self) -> bool {
        self.request_uri.starts_with(b"/wp-admin/")
    }
    fn kses_one_attr(
        &mut self,
        attr: &[u8],
        element: &[u8],
    ) -> Option<Result<Vec<u8>, wprs_feeds::FeedError>> {
        Some(
            wprs_formatting::kses::one_attr(self, attr, element)
                .map_err(|e| wprs_feeds::FeedError::Unsupported(e.to_string())),
        )
    }
    fn gallery_shortcode(
        &mut self,
        attr: &wprs_php::PhpArray,
        instance: i64,
    ) -> Option<Result<Vec<u8>, wprs_feeds::FeedError>> {
        Some(
            wprs_theme::gallery_shortcode::render(self, attr, instance).map_err(|e| match e {
                wprs_theme::ThemeError::Unsupported(what) => {
                    wprs_feeds::FeedError::Unsupported(what)
                }
                other => wprs_feeds::FeedError::Unsupported(other.to_string()),
            }),
        )
    }
    fn playlist_shortcode(
        &mut self,
        attr: &wprs_php::PhpArray,
    ) -> Option<Result<Vec<u8>, wprs_feeds::FeedError>> {
        Some(
            wprs_theme::playlist_shortcode::render(self, attr).map_err(|e| match e {
                wprs_theme::ThemeError::Unsupported(what) => {
                    wprs_feeds::FeedError::Unsupported(what)
                }
                other => wprs_feeds::FeedError::Unsupported(other.to_string()),
            }),
        )
    }
    fn block_external_http(&self) -> bool {
        self.block_external_http
    }
    fn update_post_meta(
        &mut self,
        id: i64,
        key: &str,
        value: &[u8],
    ) -> Result<(), wprs_feeds::FeedError> {
        wprs_rest::media_writes::set_meta(self, id, key, &wprs_php::Value::String(value.to_vec()))
            .map_err(|e| wprs_feeds::FeedError::Unsupported(e.to_string()))
    }
    fn local_oembed(
        &mut self,
        url: &[u8],
        width: i64,
    ) -> Result<Option<wprs_feeds::LocalOembed>, wprs_feeds::FeedError> {
        let data = wprs_rest::oembed::response_data_for_url(self, url, width)
            .map_err(|e| wprs_feeds::FeedError::Unsupported(e.to_string()))?;
        Ok(data.map(|d| (d.title, d.html)))
    }
    fn enqueue_script(&mut self, handle: &str) -> Result<(), wprs_feeds::FeedError> {
        if !wprs_feeds::FeedContext::is_block_theme(self) {
            // Classic themes print the head before the content enqueues it;
            // the late header script's footer printing is not ported.
            return Err(wprs_feeds::FeedError::Unsupported(format!(
                "late wp_enqueue_script( '{handle}' ) in classic themes"
            )));
        }
        let scripts = &mut wprs_theme::ThemeContext::theme_state(self).enqueued_scripts;
        if !scripts.iter().any(|h| h == handle) {
            scripts.push(handle.into());
        }
        Ok(())
    }
    fn attachment_url(&mut self, id: i64) -> Result<Option<Vec<u8>>, wprs_feeds::FeedError> {
        wprs_theme::attachment::wp_get_attachment_url(self, id).map_err(|e| match e {
            wprs_theme::ThemeError::Unsupported(what) => wprs_feeds::FeedError::Unsupported(what),
            other => wprs_feeds::FeedError::Unsupported(other.to_string()),
        })
    }
    fn enqueue_mediaelement(&mut self, vimeo: bool) -> Result<(), wprs_feeds::FeedError> {
        let styles = &mut wprs_blocks::render::RenderContext::render_state(self).enqueued_styles;
        if !styles.iter().any(|h| h == "wp-mediaelement") {
            styles.push("wp-mediaelement".into());
        }
        let scripts = &mut wprs_theme::ThemeContext::theme_state(self).enqueued_scripts;
        for handle in ["wp-mediaelement", "mediaelement-vimeo"] {
            if (vimeo || handle == "wp-mediaelement") && !scripts.iter().any(|h| h == handle) {
                scripts.push(handle.into());
            }
        }
        Ok(())
    }
}
