use crate::*;

impl wprs_http_client::HttpContext for Ctx {
    fn home_url(&mut self) -> String {
        login::home_url(self, "")
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default()
    }

    fn site_url(&mut self) -> String {
        login::site_url(self, "", None)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default()
    }

    fn wp_version(&self) -> &str {
        "7.1.4"
    }

    fn http_config(&self) -> wprs_http_client::HttpConfig {
        wprs_http_client::HttpConfig {
            block_external: self.block_external_http,
            ..Default::default()
        }
    }

    fn temp_dir(&self) -> std::path::PathBuf {
        std::env::temp_dir()
    }

    fn pre_oembed_result(
        &mut self,
        url: &str,
        args: &wprs_http_client::oembed::OEmbedArgs,
    ) -> Option<String> {
        wprs_rest::oembed::wp_filter_pre_oembed_result(self, url, args)
            .ok()
            .flatten()
    }
}
