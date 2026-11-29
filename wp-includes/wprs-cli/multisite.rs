//! Multisite-only WP-CLI commands on single-site installations (WP-CLI 2.11.0):
//! `wp network`, `wp network meta`, `wp super-admin`, `wp user signup`,
//! plus shared `not_multisite` guard used by `wp site` and `wp user`.

use super::{Assoc, Cli, Command, Halt, Param};

pub(super) const META_WRITE_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["plaintext", "json"],
    default: Some("plaintext"),
};

pub(super) const META_GET_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["var_export", "json", "yaml"],
    default: Some("var_export"),
};

pub(super) const META_LIST_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "csv", "json", "yaml", "count"],
    default: Some("table"),
};

pub(super) const META_LIST_ORDERBY: Param = Param {
    name: "orderby",
    desc: "Set orderby which field.",
    options: &["id", "meta_key", "meta_value"],
    default: Some("id"),
};

pub(super) const META_LIST_ORDER: Param = Param {
    name: "order",
    desc: "Set ascending or descending order.",
    options: &["asc", "desc"],
    default: Some("asc"),
};

const SUPER_ADMIN_LIST_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["list", "table", "csv", "json", "count", "ids", "yaml"],
    default: Some("list"),
};

const SIGNUP_GET_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "csv", "json", "yaml"],
    default: Some("table"),
};

const SIGNUP_LIST_FORMAT: Param = Param {
    name: "format",
    desc: "Render output in a particular format.",
    options: &["table", "csv", "ids", "json", "count", "yaml"],
    default: Some("table"),
};

pub(super) static COMMANDS: &[Command] = &[
    Command {
        path: "network meta",
        alias: None,
        synopsis: "<command>",
        params: &[],
        run: None,
    },
    Command {
        path: "network meta add",
        alias: None,
        synopsis: "<id> <key> [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "network meta delete",
        alias: None,
        synopsis: "<id> [<key>] [<value>] [--all]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "network meta get",
        alias: None,
        synopsis: "<id> <key> [--format=<format>]",
        params: &[META_GET_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "network meta list",
        alias: None,
        synopsis: "<id> [--keys=<keys>] [--fields=<fields>] [--format=<format>] [--orderby=<fields>] [--order=<order>] [--unserialize]",
        params: &[META_LIST_FORMAT, META_LIST_ORDERBY, META_LIST_ORDER],
        run: Some(not_multisite),
    },
    Command {
        path: "network meta patch",
        alias: None,
        synopsis: "<action> <id> <key> <key-path>... [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "network meta pluck",
        alias: None,
        synopsis: "<id> <key> <key-path>... [--format=<format>]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "network meta update",
        alias: None,
        synopsis: "<id> <key> [<value>] [--format=<format>]",
        params: &[META_WRITE_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "super-admin add",
        alias: None,
        synopsis: "<user>...",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "super-admin list",
        alias: None,
        synopsis: "[--format=<format>]",
        params: &[SUPER_ADMIN_LIST_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "super-admin remove",
        alias: None,
        synopsis: "<user>...",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "user signup activate",
        alias: None,
        synopsis: "<signup>...",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "user signup delete",
        alias: None,
        synopsis: "[<signup>...] [--all]",
        params: &[],
        run: Some(not_multisite),
    },
    Command {
        path: "user signup get",
        alias: None,
        synopsis: "<signup> [--field=<field>] [--fields=<fields>] [--format=<format>]",
        params: &[SIGNUP_GET_FORMAT],
        run: Some(not_multisite),
    },
    Command {
        path: "user signup list",
        alias: None,
        synopsis: "[--<field>=<value>] [--field=<field>] [--fields=<fields>] [--format=<format>] [--per_page=<per_page>]",
        params: &[SIGNUP_LIST_FORMAT],
        run: Some(not_multisite),
    },
];

/// WP-CLI's `if ( ! is_multisite() ) { WP_CLI::error( 'This is not a multisite installation.' ); }`.
pub(super) fn not_multisite(cli: &mut Cli, _args: &[String], _assoc: &Assoc) -> Result<(), Halt> {
    Err(cli.error("This is not a multisite installation."))
}
