use crate::*;

impl wprs_auth::roles::RoleContext for Ctx {
    fn role_state(&mut self) -> &mut wprs_auth::roles::RoleState {
        &mut self.roles
    }
    fn role_key(&self) -> String {
        format!("{}user_roles", self.database.prefix())
    }
}

impl wprs_auth::cookie::AuthContext for Ctx {
    fn secrets(&self) -> &wprs_auth::cookie::Secrets {
        &self.secrets
    }
    fn now(&self) -> i64 {
        use wprs_options::transients::TransientContext;
        self.unix_time().unwrap_or(0)
    }
}

impl wprs_auth::capabilities::CapabilityContext for Ctx {
    fn cap_state(&mut self) -> &mut wprs_auth::capabilities::CapState {
        &mut self.caps
    }
    /// wp-config defines none of DISALLOW_FILE_EDIT/MODS, ALLOW_UNFILTERED_UPLOADS
    /// or DISALLOW_UNFILTERED_HTML for the served configuration; defined values
    /// are not yet read from wprs.toml.
    fn cap_constants(&self) -> wprs_auth::capabilities::CapConstants {
        wprs_auth::capabilities::CapConstants::default()
    }
    fn current_user_id(&self) -> u64 {
        self.current_user
    }
    fn cap_key(&self) -> String {
        format!("{}capabilities", self.database.prefix())
    }
    fn cap_post(
        &mut self,
        id: u64,
    ) -> Result<Option<wprs_auth::capabilities::CapPost>, wprs_auth::capabilities::CapError> {
        cap_check::sql_post(&self.database, &mut self.connection, id)
    }
    fn cap_comment_post_id(
        &mut self,
        id: i64,
    ) -> Result<Option<Vec<u8>>, wprs_auth::capabilities::CapError> {
        if let Some(row) = self.cache.get_comment(id) {
            return Ok(Some(
                wprs_query::wp_query::post_field(&row, "comment_post_ID")
                    .unwrap_or_default()
                    .to_vec(),
            ));
        }
        cap_check::sql_comment_post_id(&self.database, &mut self.connection, id)
    }
    fn cap_term_rows(
        &mut self,
        id: i64,
    ) -> Result<Vec<wprs_auth::capabilities::CapTerm>, wprs_auth::capabilities::CapError> {
        cap_check::sql_term_rows(&self.database, &mut self.connection, id)
    }
    fn cap_user_exists(&mut self, id: u64) -> Result<bool, wprs_auth::capabilities::CapError> {
        cap_check::sql_user_exists(&self.database, &mut self.connection, id)
    }
    fn cap_meta(
        &mut self,
        kind: wprs_auth::capabilities::MetaKind,
        object_id: u64,
        key: &[u8],
    ) -> Result<Option<wprs_php::Value>, wprs_auth::capabilities::CapError> {
        cap_check::sql_meta(&self.database, &mut self.connection, kind, object_id, key)
    }
}

impl wprs_auth::cookie::SessionStore for Ctx {
    fn user_by_login(
        &mut self,
        login: &[u8],
    ) -> Result<Option<wprs_auth::cookie::CookieUser>, wprs_auth::cookie::AuthError> {
        use wprs_auth::cookie::AuthError;
        use wprs_query::QueryContext;
        // WP_User::get_data_by('login'): trim, sanitize_user, then the lookup.
        let login = wprs_auth::pluggable::php_trim(login);
        if login.is_empty() || login == b"0" {
            return Ok(None);
        }
        let plain = login.iter().all(|c| c.is_ascii_graphic() || *c == b' ')
            && !login.iter().any(|c| matches!(c, b'<' | b'>' | b'%' | b'&'))
            && !login.windows(2).any(|w| w == b"  ");
        if !plain {
            return Err(AuthError::Unsupported(
                "sanitize_user changes to cookie logins",
            ));
        }
        let filtered = match wprs_hooks::apply_filters(
            self,
            "sanitize_user",
            wprs_php::Value::String(login.to_vec()),
            &[
                wprs_php::Value::String(login.to_vec()),
                wprs_php::Value::Bool(false),
            ],
        ) {
            wprs_php::Value::String(s) => s,
            _ => return Err(AuthError::Unsupported("non-string sanitize_user")),
        };
        let escaped = String::from_utf8(wprs_db::esc_sql(&filtered))
            .map_err(|_| AuthError::Unsupported("non-UTF-8 cookie logins"))?;
        let prefix = self.table_prefix();
        let rows = self
            .query_rows(&format!(
                "SELECT ID, user_login, user_pass FROM {prefix}users WHERE user_login = '{escaped}' LIMIT 1"
            ))
            .map_err(|_| AuthError::Database)?;
        Ok(rows.first().map(|row| {
            let field = |name: &str| {
                wprs_query::wp_query::post_field(row, name)
                    .unwrap_or_default()
                    .to_vec()
            };
            wprs_auth::cookie::CookieUser {
                id: wprs_php::Value::String(field("ID")).to_int().max(0) as u64,
                login: field("user_login"),
                pass: field("user_pass"),
            }
        }))
    }
    fn session_tokens(
        &mut self,
        user_id: u64,
    ) -> Result<wprs_php::Value, wprs_auth::cookie::AuthError> {
        use wprs_query::QueryContext;
        let prefix = self.table_prefix();
        let rows = self
            .query_column(&format!(
                "SELECT meta_value FROM {prefix}usermeta WHERE user_id = {user_id} AND meta_key = 'session_tokens' ORDER BY umeta_id ASC LIMIT 1"
            ))
            .map_err(|_| wprs_auth::cookie::AuthError::Database)?;
        Ok(rows.first().map_or(wprs_php::Value::Null, |stored| {
            wprs_php::decode_stored(stored)
        }))
    }
}

impl wprs_auth::sessions::SessionWriter for Ctx {
    fn save_sessions(
        &mut self,
        user_id: u64,
        sessions: wprs_php::Value,
    ) -> Result<(), wprs_auth::cookie::AuthError> {
        wprs_model::meta::update(
            self,
            wprs_model::meta::MetaType::User,
            user_id,
            b"session_tokens",
            sessions,
        )
        .map_err(|_| wprs_auth::cookie::AuthError::Database)?;
        Ok(())
    }
}
