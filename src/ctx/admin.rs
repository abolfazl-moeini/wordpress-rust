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
