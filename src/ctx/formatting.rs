use crate::*;

impl wprs_formatting::protocols::ProtocolContext for Ctx {
    fn protocol_state(&mut self) -> &mut wprs_formatting::protocols::ProtocolState {
        &mut self.protocols
    }
}

impl wprs_formatting::url::UrlContext for Ctx {
    fn url_entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::escaping::EscapeContext for Ctx {
    fn entity_tables(&self) -> &wprs_formatting::entities::EntityTables {
        &self.entities
    }
}

impl wprs_formatting::utf8::Utf8Context for Ctx {
    type Error = wprs_options::OptionError;
    fn cached_utf8_charset(&mut self) -> &mut Option<bool> {
        &mut self.utf8_charset
    }
    fn blog_charset(&mut self) -> Result<wprs_php::Value, Self::Error> {
        wprs_options::get(self, "blog_charset", None)
    }
}

impl wprs_formatting::kses::KsesContext for Ctx {
    fn kses_state(&mut self) -> &mut wprs_formatting::kses::KsesState<Self::Error> {
        &mut self.kses
    }
}

impl wprs_formatting::OptionSanitizeContext for Ctx {
    fn setting_role_exists(
        &mut self,
        role: &wprs_php::Value,
    ) -> Result<bool, wprs_formatting::SanitizeError<Self::Error>> {
        wprs_auth::roles::exists(self, role).map_err(wprs_formatting::SanitizeError::Context)
    }
    fn setting_stored_value(
        &mut self,
        option: &str,
    ) -> Result<wprs_php::Value, wprs_formatting::SanitizeError<Self::Error>> {
        wprs_options::get(self, option, None).map_err(wprs_formatting::SanitizeError::Context)
    }
}

impl wprs_formatting::texturize::TexturizeContext for Ctx {
    fn texturize_state(&mut self) -> &mut wprs_formatting::texturize::TexturizeState {
        &mut self.texturize
    }
    fn shortcode_tags(&self) -> Vec<Vec<u8>> {
        wprs_formatting::texturize::CORE_SHORTCODES
            .iter()
            .map(|s| s.as_bytes().to_vec())
            .collect()
    }
}

impl wprs_formatting::smilies::SmiliesContext for Ctx {
    fn smilies_state(&mut self) -> &mut wprs_formatting::smilies::SmiliesState {
        &mut self.smilies
    }
    fn use_smilies(&mut self) -> bool {
        wprs_options::get(self, "use_smilies", None).is_ok_and(|v| v.to_bool())
    }
    fn site_url(&mut self) -> Vec<u8> {
        option_text(self, "siteurl")
    }
    /// link-template.php::includes_url via get_site_url('wp-includes/').
    fn includes_url(&mut self, path: &[u8]) -> Vec<u8> {
        let url = [
            option_text(self, "siteurl").as_slice(),
            b"/wp-includes/",
            path,
        ]
        .concat();
        match wprs_hooks::apply_filters(
            self,
            "includes_url",
            wprs_php::Value::String(url.clone()),
            &[
                wprs_php::Value::String(path.to_vec()),
                wprs_php::Value::Null,
            ],
        ) {
            wprs_php::Value::String(s) => s,
            _ => url,
        }
    }
}
