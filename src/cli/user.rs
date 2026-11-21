//! `wp user` (wp-cli/entity-command User_Command, WP-CLI 2.11.0) and
//! WP_CLI\Fetchers\User. Only the table is here so far: every leaf is
//! unported (`run: None`) and fails explicitly.

use super::{Cli, Command, Halt};
use wprs_php::Value;
use wprs_query::QueryContext;

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "user add-cap",
        alias: None,
        synopsis: "<user> <cap>",
        params: &[],
        run: None,
    },
    Command {
        path: "user add-role",
        alias: None,
        synopsis: "<user> [<role>...]",
        params: &[],
        run: None,
    },
    Command {
        path: "user application-password",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "user check-password",
        alias: None,
        synopsis: "<user> <user_pass> [--escape-chars]",
        params: &[],
        run: None,
    },
    Command {
        path: "user create",
        alias: None,
        synopsis: "<user-login> <user-email> [--role=<role>] [--user_pass=<password>] [--user_registered=<yyyy-mm-dd-hh-ii-ss>] [--display_name=<name>] [--user_nicename=<nice_name>] [--user_url=<url>] [--nickname=<nickname>] [--first_name=<first_name>] [--last_name=<last_name>] [--description=<description>] [--rich_editing=<rich_editing>] [--send-email] [--porcelain]",
        params: &[],
        run: None,
    },
    Command {
        path: "user delete",
        alias: None,
        synopsis: "<user>... [--network] [--reassign=<user-id>] [--yes]",
        params: &[],
        run: None,
    },
    Command {
        path: "user exists",
        alias: None,
        synopsis: "<id>",
        params: &[],
        run: None,
    },
    Command {
        path: "user generate",
        alias: None,
        synopsis: "[--count=<number>] [--role=<role>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "user get",
        alias: None,
        synopsis: "<user> [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "user import-csv",
        alias: None,
        synopsis: "<file> [--send-email] [--skip-update]",
        params: &[],
        run: None,
    },
    Command {
        path: "user list",
        alias: None,
        synopsis: "[--role=<role>] [--<field>=<value>] [--network] [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[],
        run: None,
    },
    Command {
        path: "user list-caps",
        alias: None,
        synopsis: "<user> [--format=<format>] [--origin=<origin>] [--exclude-role-names]",
        params: &[],
        run: None,
    },
    Command {
        path: "user meta",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "user remove-cap",
        alias: None,
        synopsis: "<user> <cap>",
        params: &[],
        run: None,
    },
    Command {
        path: "user remove-role",
        alias: None,
        synopsis: "<user> [<role>...]",
        params: &[],
        run: None,
    },
    Command {
        path: "user reset-password",
        alias: None,
        synopsis: "<user>... [--skip-email] [--show-password] [--porcelain]",
        params: &[],
        run: None,
    },
    Command {
        path: "user session",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "user set-role",
        alias: None,
        synopsis: "<user> [<role>]",
        params: &[],
        run: None,
    },
    Command {
        path: "user signup",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "user spam",
        alias: None,
        synopsis: "<user>...",
        params: &[],
        run: None,
    },
    Command {
        path: "user term",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "user unspam",
        alias: None,
        synopsis: "<user>...",
        params: &[],
        run: None,
    },
    Command {
        path: "user update",
        alias: None,
        synopsis: "<user>... [--user_pass=<password>] [--user_nicename=<nice_name>] [--user_url=<url>] [--user_email=<email>] [--display_name=<display_name>] [--nickname=<nickname>] [--first_name=<first_name>] [--last_name=<last_name>] [--description=<description>] [--rich_editing=<rich_editing>] [--user_registered=<yyyy-mm-dd-hh-ii-ss>] [--role=<role>] --<field>=<value> [--skip-email]",
        params: &[],
        run: None,
    },
];

/// WP_User::get_data_by( $field, $value )->ID through get_user_by(), with
/// `$field` one of `id`, `email` or `login`.
fn user_by(cli: &mut Cli, field: &str, value: &str) -> Result<Option<i64>, Halt> {
    let (column, value) = if field == "id" {
        let value = Value::String(value.as_bytes().to_vec());
        if value.numeric_value().is_none() {
            return Ok(None);
        }
        match value.to_int() {
            n if n < 1 => return Ok(None),
            n => ("ID", n.to_string().into_bytes()),
        }
    } else {
        let trimmed = wprs_php::functions::trim_default(value.as_bytes()).to_vec();
        // `! $value`: '' and '0' find no user.
        if trimmed.is_empty() || trimmed == b"0" {
            return Ok(None);
        }
        if field == "email" {
            ("user_email", trimmed)
        } else {
            let login = wprs_formatting::slug::sanitize_user::<
                _,
                <crate::Ctx as wprs_formatting::utf8::Utf8Context>::Error,
            >(&mut cli.ctx, &trimmed, false)
            .map_err(|e| super::error(&format!("wprs: could not sanitize the login: {e}")))?;
            ("user_login", login)
        }
    };
    let prefix = cli.ctx.table_prefix();
    let rows = cli
        .ctx
        .query_rows(&format!(
            "SELECT ID FROM {prefix}users WHERE {column} = '{}' LIMIT 1",
            String::from_utf8_lossy(&wprs_db::esc_sql(&value))
        ))
        .map_err(|e| super::error(&format!("wprs: could not read the user: {e}")))?;
    Ok(rows.first().map(|row| {
        let id = row
            .iter()
            .find(|(n, _)| n == "ID")
            .and_then(|(_, v)| v.clone())
            .unwrap_or_default();
        Value::String(id).to_int()
    }))
}

/// Fetchers\User::get: the user's ID, or None.
pub(super) fn fetch(cli: &mut Cli, arg: &str) -> Result<Option<i64>, Halt> {
    if std::env::var_os("WP_CLI_FORCE_USER_LOGIN").is_some_and(|v| !v.is_empty() && v != "0") {
        return user_by(cli, "login", arg);
    }
    let value = Value::String(arg.as_bytes().to_vec());
    if value.numeric_value().is_some() {
        let check = user_by(cli, "login", arg)?;
        let user = user_by(cli, "id", arg)?;
        if check.is_some() && user.is_some() {
            cli.warning(&format!(
                "Ambiguous user match detected (both ID and user_login exist for identifier '{}'). WP-CLI will default to the ID, but you can force user_login instead with WP_CLI_FORCE_USER_LOGIN=1.",
                value.to_int()
            ));
        }
        Ok(user)
    } else if wprs_formatting::email::is_email(&mut cli.ctx, arg.as_bytes()).to_bool() {
        match user_by(cli, "email", arg)? {
            Some(id) => Ok(Some(id)),
            // Logins can be emails.
            None => user_by(cli, "login", arg),
        }
    } else {
        user_by(cli, "login", arg)
    }
}

/// Fetchers\Base::get_check with Fetchers\User's message (`%s`).
pub(super) fn fetch_check(cli: &mut Cli, arg: &str) -> Result<i64, Halt> {
    match fetch(cli, arg)? {
        Some(id) => Ok(id),
        None => {
            let message = if std::env::var_os("WP_CLI_FORCE_USER_LOGIN")
                .is_some_and(|v| !v.is_empty() && v != "0")
            {
                format!("Invalid user login: '{arg}'")
            } else {
                format!("Invalid user ID, email or login: '{arg}'")
            };
            Err(cli.error(&message))
        }
    }
}
