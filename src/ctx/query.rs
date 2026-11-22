use crate::*;

impl wprs_query::QueryContext for Ctx {
    fn rewrite_cache(&mut self) -> Option<&mut wprs_query::rewrite::RewriteCache> {
        Some(&mut self.rewrite_cache)
    }
    fn query_column(&mut self, sql: &str) -> Result<Vec<Vec<u8>>, wprs_query::QueryError> {
        let result = self
            .database
            .query_column(&mut self.connection, sql)
            .map_err(|_| wprs_query::QueryError::Database)?;
        wprs_query::cache::invalidate_sql_write(&mut self.cache, sql);
        Ok(result)
    }
    fn query_rows(&mut self, sql: &str) -> Result<Vec<wprs_query::Row>, wprs_query::QueryError> {
        let result = self
            .database
            .query_rows(&mut self.connection, sql)
            .map_err(|_| wprs_query::QueryError::Database)?;
        wprs_query::cache::invalidate_sql_write(&mut self.cache, sql);
        Ok(result)
    }
    fn table_prefix(&self) -> String {
        self.database.prefix().to_string()
    }
    fn query_can(
        &mut self,
        cap: &str,
        args: &[wprs_php::Value],
    ) -> Result<bool, wprs_query::QueryError> {
        wprs_auth::capabilities::current_user_can(self, cap.as_bytes(), args)
            .map_err(|_| wprs_query::QueryError::Unsupported("query capability check"))
    }
    fn current_user_id(&self) -> u64 {
        self.current_user
    }
    fn query_time(&self) -> Result<i64, wprs_query::QueryError> {
        wprs_options::transients::TransientContext::unix_time(self)
            .map_err(wprs_query::QueryError::Option)
    }
    fn query_current_time(&mut self) -> Result<Vec<u8>, wprs_query::QueryError> {
        wprs_theme::date::current_time_mysql(self, false)
            .map(String::into_bytes)
            .map_err(|_| wprs_query::QueryError::Unsupported("site time zone for previews"))
    }
    fn show_post_preview(&self) -> bool {
        self.show_post_preview
    }
    fn activate_preview_meta(&mut self) {
        self.preview_meta_active = true;
    }
    fn preview_meta_active(&self) -> bool {
        self.preview_meta_active
    }
}
