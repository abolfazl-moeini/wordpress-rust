use crate::*;

impl wprs_options::OptionsContext for Ctx {
    fn cache(&mut self) -> &mut wprs_cache::ObjectCache {
        &mut self.cache
    }
    fn option_flags(&self) -> wprs_options::Flags {
        wprs_options::Flags {
            installing: self.installing,
            ..Default::default()
        }
    }
    fn option_rows(
        &mut self,
        autoload: Option<&[Vec<u8>]>,
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        self.database
            .option_rows(&mut self.connection, autoload)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn option_rows_named(
        &mut self,
        names: &[Vec<u8>],
    ) -> Result<wprs_options::Rows, wprs_options::OptionError> {
        self.database
            .option_rows_named(&mut self.connection, names)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn option_value(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>, wprs_options::OptionError> {
        match self.database.option_value(&mut self.connection, name) {
            Ok(value) => Ok(value),
            // get_option() suppresses database errors while installing: the
            // options table of an empty database does not exist yet.
            Err(_) if self.installing => Ok(None),
            Err(_) => Err(wprs_options::OptionError::Database),
        }
    }
}

impl wprs_options::OptionsWriteContext for Ctx {
    fn autoload_candidates(
        &mut self,
        on: &[Vec<u8>],
        off: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, wprs_options::OptionError> {
        self.database
            .autoload_candidates(&mut self.connection, on, off)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn set_autoload_rows(
        &mut self,
        names: &[Vec<u8>],
        mode: &[u8],
    ) -> Result<bool, wprs_options::OptionError> {
        self.database
            .set_autoload_rows(&mut self.connection, names, mode)
            .map_err(|_| wprs_options::OptionError::Database)
    }

    fn update_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: Option<&[u8]>,
    ) -> Result<bool, wprs_options::OptionError> {
        self.database
            .update_option_row(&mut self.connection, name, value, autoload)
            .map_err(|_| wprs_options::OptionError::Database)
    }

    fn insert_option_row(
        &mut self,
        name: &[u8],
        value: &[u8],
        autoload: &[u8],
    ) -> Result<bool, wprs_options::OptionError> {
        self.database
            .insert_option_row(&mut self.connection, name, value, autoload)
            .map_err(|_| wprs_options::OptionError::Database)
    }

    fn option_autoload(
        &mut self,
        name: &[u8],
    ) -> Result<Option<Vec<u8>>, wprs_options::OptionError> {
        self.database
            .option_autoload(&mut self.connection, name)
            .map_err(|_| wprs_options::OptionError::Database)
    }
    fn delete_option_row(&mut self, name: &[u8]) -> Result<bool, wprs_options::OptionError> {
        self.database
            .delete_option_row(&mut self.connection, name)
            .map_err(|_| wprs_options::OptionError::Database)
    }
}

impl wprs_options::transients::TransientCleanupContext for Ctx {
    fn delete_expired_rows(
        &mut self,
        site: bool,
        before: i64,
    ) -> Result<(), wprs_options::OptionError> {
        self.database
            .delete_expired_transient_rows(&mut self.connection, site, before)
            .map_err(|_| wprs_options::OptionError::Database)
    }
}

impl wprs_options::transients::TransientContext for Ctx {
    fn unix_time(&self) -> Result<i64, wprs_options::OptionError> {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seconds = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(duration) => i128::from(duration.as_secs()),
            Err(error) => {
                let duration = error.duration();
                -i128::from(duration.as_secs()) - i128::from(duration.subsec_nanos() != 0)
            }
        };
        i64::try_from(seconds).map_err(|_| wprs_options::OptionError::Clock)
    }
}
