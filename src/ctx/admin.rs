use crate::*;

impl wprs_admin::install::InstallContext for Ctx {
    fn insert_initial_options(
        &mut self,
        rows: &[wprs_admin::install::InitialOption],
    ) -> Result<(), wprs_options::OptionError> {
        self.database
            .insert_initial_options(&mut self.connection, rows)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn delete_obsolete_rss_options(&mut self) -> Result<(), wprs_options::OptionError> {
        self.database
            .delete_obsolete_rss_options(&mut self.connection)
            .map_err(|_| wprs_options::OptionError::Database)
    }
}

impl wprs_admin::upgrade_helpers::UpgradeDbContext for Ctx {
    fn upgrade_query_rows(
        &mut self,
        sql: &str,
    ) -> Result<Vec<wprs_admin::upgrade_helpers::UpgradeRow>, wprs_model::ModelError> {
        self.database
            .query_rows(&mut self.connection, sql)
            .map_err(|_| wprs_model::ModelError::Database)
    }

    fn upgrade_execute(&mut self, sql: &str) -> Result<u64, wprs_model::ModelError> {
        self.database
            .execute(&mut self.connection, sql)
            .map_err(|_| wprs_model::ModelError::Database)
    }

    fn upgrade_table(&self, name: &str) -> Result<String, wprs_model::ModelError> {
        self.database
            .table(name)
            .map_err(|_| wprs_model::ModelError::Database)
    }

    fn upgrade_constant_str(&self, name: &str) -> Option<String> {
        self.wp_constants.get(name).and_then(|v| match v {
            crate::config::Constant::String(s) => Some(s.clone()),
            _ => None,
        })
    }

    fn upgrade_constant_defined(&self, name: &str) -> bool {
        self.wp_constants.contains_key(name)
    }
}
