//! `wp import` (`Import_Command`) and `wp eval-file` (`EvalFile_Command`, WP-CLI 2.11.0).

use super::format::{arg_string, truthy};
use super::{Assoc, Cli, Command, Globals, Halt, Param, error, unsupported};
use std::path::Path;

const IMPORT_AUTHORS: Param = Param {
    name: "authors",
    desc: "How the author mapping should be handled. Options are 'create', 'mapping.csv', or 'skip'. The first will create any non-existent users from the WXR file. The second will read author mapping associations from a CSV, or create a CSV for editing if the file path doesn't exist. The CSV requires two columns, and a header row like \"old_user_login,new_user_login\". The last option will skip any author mapping.",
    options: &[],
    default: None,
};

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "eval-file",
        alias: None,
        synopsis: "<file> [<arg>...] [--skip-wordpress] [--use-include]",
        params: &[],
        run: Some(eval_file),
    },
    Command {
        path: "import",
        alias: None,
        synopsis: "<file>... --authors=<authors> [--skip=<data-type>]",
        params: &[IMPORT_AUTHORS],
        run: Some(import_cmd),
    },
];

/// Dispatch `wp eval-file --skip-wordpress` before loading WordPress.
pub(super) fn try_run_before_wp_load(
    path: &str,
    _globals: &Globals,
    args: &[String],
    assoc: &Assoc,
) -> Option<Result<(), Halt>> {
    if path == "eval-file"
        && assoc
            .get("skip-wordpress")
            .is_some_and(|v| truthy(&arg_string(v)))
    {
        return Some(run_eval_file(args));
    }
    None
}

fn run_eval_file(args: &[String]) -> Result<(), Halt> {
    let file = args.first().map(String::as_str).unwrap_or("");
    if file != "-" && !Path::new(file).exists() {
        return Err(error(&format!("'{file}' does not exist.")));
    }
    Err(unsupported("executing PHP in `wp eval-file`"))
}

/// `EvalFile_Command::__invoke` after loading WordPress.
fn eval_file(_cli: &mut Cli, args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    run_eval_file(args)
}

/// `Import_Command::__invoke`: wprs compiles in no PHP plugins, so the
/// WordPress Importer plugin is not installed.
fn import_cmd(cli: &mut Cli, _args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    Err(cli.error(
        "WordPress Importer needs to be installed. Try 'wp plugin install wordpress-importer --activate'.",
    ))
}
