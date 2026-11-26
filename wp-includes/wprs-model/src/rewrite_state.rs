//! `WP_Rewrite` registration state touched by post type registration:
//! `init`'s `front`/`root`, `add_rewrite_tag`, `remove_rewrite_tag`,
//! `add_permastruct`, `remove_permastruct` and `add_rule` (index.php rules),
//! plus the `WP::add_query_var` / `WP::remove_query_var` list. All of it is
//! explicit state, so the registration functions can be compared with the
//! pinned PHP on a fresh `WP_Rewrite`.

use wprs_php::{Key, PhpArray, Value};

fn text(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

/// A PHP list that remembers its next free integer key, so a removal leaves a
/// gap and a later `[] =` does not reuse it.
#[derive(Clone, Debug, Default)]
pub struct Seq {
    pub next: i64,
    pub items: Vec<(i64, Vec<u8>)>,
}

impl Seq {
    pub fn from_list(list: &[&str]) -> Self {
        Self {
            next: list.len() as i64,
            items: list
                .iter()
                .enumerate()
                .map(|(i, s)| (i as i64, text(s)))
                .collect(),
        }
    }

    pub fn push(&mut self, value: Vec<u8>) {
        self.items.push((self.next, value));
        self.next += 1;
    }

    pub fn contains(&self, value: &[u8]) -> bool {
        self.items.iter().any(|(_, v)| v == value)
    }

    /// `array_diff( $list, array( $value ) )`: keys are kept.
    pub fn without(&mut self, value: &[u8]) {
        self.items.retain(|(_, v)| v != value);
    }

    pub fn to_array(&self) -> PhpArray {
        let mut out = PhpArray::new();
        for (key, value) in &self.items {
            out.insert(Key::Int(*key), Value::String(value.clone()));
        }
        out
    }
}

/// One rewrite tag: key, `%tag%`, regex and query replacement.
pub type TagRow = (i64, Vec<u8>, Vec<u8>, Vec<u8>);

/// `$rewritecode`, `$rewritereplace` and `$queryreplace`, which share keys.
#[derive(Clone, Debug)]
pub struct RewriteTags {
    pub next: i64,
    pub rows: Vec<TagRow>,
}

impl Default for RewriteTags {
    fn default() -> Self {
        let rows: Vec<TagRow> = [
            ("%year%", "([0-9]{4})", "year="),
            ("%monthnum%", "([0-9]{1,2})", "monthnum="),
            ("%day%", "([0-9]{1,2})", "day="),
            ("%hour%", "([0-9]{1,2})", "hour="),
            ("%minute%", "([0-9]{1,2})", "minute="),
            ("%second%", "([0-9]{1,2})", "second="),
            ("%postname%", "([^/]+)", "name="),
            ("%post_id%", "([0-9]+)", "p="),
            ("%author%", "([^/]+)", "author_name="),
            ("%pagename%", "([^/]+?)", "pagename="),
            ("%search%", "(.+)", "s="),
        ]
        .iter()
        .enumerate()
        .map(|(i, (a, b, c))| (i as i64, text(a), text(b), text(c)))
        .collect();
        Self {
            next: rows.len() as i64,
            rows,
        }
    }
}

impl RewriteTags {
    /// `WP_Rewrite::add_rewrite_tag( $tag, $regex, $query )`.
    pub fn add(&mut self, tag: &[u8], regex: &[u8], query: &[u8]) {
        if let Some(row) = self.rows.iter_mut().find(|row| row.1 == tag) {
            row.2 = regex.to_vec();
            row.3 = query.to_vec();
        } else {
            self.rows
                .push((self.next, tag.to_vec(), regex.to_vec(), query.to_vec()));
            self.next += 1;
        }
    }

    /// `WP_Rewrite::remove_rewrite_tag( $tag )`.
    pub fn remove(&mut self, tag: &[u8]) {
        self.rows.retain(|row| row.1 != tag);
    }

    /// The three arrays as PHP holds them.
    pub fn to_arrays(&self) -> (PhpArray, PhpArray, PhpArray) {
        let mut code = PhpArray::new();
        let mut replace = PhpArray::new();
        let mut query = PhpArray::new();
        for (key, c, r, q) in &self.rows {
            code.insert(Key::Int(*key), Value::String(c.clone()));
            replace.insert(Key::Int(*key), Value::String(r.clone()));
            query.insert(Key::Int(*key), Value::String(q.clone()));
        }
        (code, replace, query)
    }
}

#[derive(Clone, Debug)]
pub struct RewriteState {
    pub permalink_structure: Vec<u8>,
    pub front: Vec<u8>,
    pub root: Vec<u8>,
    pub index: Vec<u8>,
    pub pagination_base: Vec<u8>,
    pub feeds: Vec<Vec<u8>>,
    pub tags: RewriteTags,
    /// `$extra_permastructs`: name => args (with `struct`).
    pub extra_permastructs: PhpArray,
    pub extra_rules: PhpArray,
    pub extra_rules_top: PhpArray,
    /// `$non_wp_rules`: external rules, regex => query.
    pub non_wp_rules: PhpArray,
    /// `$endpoints`: `[ places, name, query_var ]` rows.
    pub endpoints: Vec<[Value; 3]>,
}

impl RewriteState {
    /// A fresh `WP_Rewrite` after `init()` with the given `permalink_structure` option.
    pub fn new(permalink_structure: &[u8]) -> Self {
        let mut state = Self {
            permalink_structure: Vec::new(),
            front: Vec::new(),
            root: Vec::new(),
            index: text("index.php"),
            pagination_base: text("page"),
            feeds: ["feed", "rdf", "rss", "rss2", "atom"]
                .iter()
                .map(|s| text(s))
                .collect(),
            tags: RewriteTags::default(),
            extra_permastructs: PhpArray::new(),
            extra_rules: PhpArray::new(),
            extra_rules_top: PhpArray::new(),
            non_wp_rules: PhpArray::new(),
            endpoints: Vec::new(),
        };
        state.init(permalink_structure);
        state
    }

    /// `WP_Rewrite::init()`: the `front` and `root` it derives.
    pub fn init(&mut self, permalink_structure: &[u8]) {
        self.extra_rules = PhpArray::new();
        self.non_wp_rules = PhpArray::new();
        self.endpoints = Vec::new();
        self.permalink_structure = permalink_structure.to_vec();
        // substr( $structure, 0, strpos( $structure, '%' ) ): strpos false is 0.
        self.front = match permalink_structure.iter().position(|b| *b == b'%') {
            Some(at) => permalink_structure[..at].to_vec(),
            None => Vec::new(),
        };
        self.root = Vec::new();
        if self.using_index_permalinks() {
            self.root = self.index.clone();
            self.root.push(b'/');
        }
    }

    /// `WP_Rewrite::using_index_permalinks()`.
    pub fn using_index_permalinks(&self) -> bool {
        if self.permalink_structure.is_empty() || self.permalink_structure == b"0" {
            return false;
        }
        let stripped: &[u8] = {
            let mut s = self.permalink_structure.as_slice();
            while let [b'/', rest @ ..] = s {
                s = rest;
            }
            s
        };
        stripped.starts_with(&self.index)
    }

    /// `WP_Rewrite::add_permastruct( $name, $struct, $args )` for an array `$args`.
    pub fn add_permastruct(&mut self, name: &[u8], structure: &[u8], args: &PhpArray) {
        let defaults: [(&str, Value); 7] = [
            ("with_front", Value::Bool(true)),
            ("ep_mask", Value::Int(0)),
            ("paged", Value::Bool(true)),
            ("feed", Value::Bool(true)),
            ("forcomments", Value::Bool(false)),
            ("walk_dirs", Value::Bool(true)),
            ("endpoints", Value::Bool(true)),
        ];
        let mut merged = PhpArray::new();
        for (key, default) in defaults {
            let value = args.get_bytes(key.as_bytes()).cloned().unwrap_or(default);
            merged.insert(Key::from_bytes(text(key)), value);
        }
        let mut full = if merged.get_bytes(b"with_front").is_some_and(Value::to_bool) {
            self.front.clone()
        } else {
            self.root.clone()
        };
        full.extend_from_slice(structure);
        merged.insert(Key::from_bytes(text("struct")), Value::String(full));
        self.extra_permastructs
            .insert(Key::from_bytes(name.to_vec()), Value::Array(merged));
    }

    /// `WP_Rewrite::remove_permastruct( $name )`.
    pub fn remove_permastruct(&mut self, name: &[u8]) {
        self.extra_permastructs
            .remove(&Key::from_bytes(name.to_vec()));
    }

    /// `WP_Rewrite::add_rule( $regex, $query, $after )`.
    pub fn add_rule<C: wprs_hooks::HookContext>(
        &mut self,
        ctx: &mut C,
        regex: &[u8],
        query: &Value,
        after: &Value,
    ) {
        let (query, external) = if let Value::Array(args) = query {
            let pairs: Vec<(Vec<u8>, Value)> = args
                .iter()
                .map(|(k, v)| {
                    let name = match k {
                        Key::Int(i) => i.to_string().into_bytes(),
                        Key::String(b) => b.clone(),
                    };
                    (name, v.clone())
                })
                .collect();
            let built = wprs_formatting::query_arg::add_query_arg(ctx, &pairs, b"index.php")
                .unwrap_or_default();
            (built, false)
        } else {
            let text = query.to_string_bytes();
            let index = text.iter().position(|b| *b == b'?').unwrap_or(text.len());
            let external = text[..index] != self.index[..];
            (text, external)
        };
        if external {
            self.add_external_rule(regex, &query);
        } else if matches!(after, Value::String(a) if a == b"bottom") {
            self.extra_rules
                .insert(Key::from_bytes(regex.to_vec()), Value::String(query));
        } else {
            self.extra_rules_top
                .insert(Key::from_bytes(regex.to_vec()), Value::String(query));
        }
    }

    /// `WP_Rewrite::add_external_rule( $regex, $query )`.
    pub fn add_external_rule(&mut self, regex: &[u8], query: &[u8]) {
        self.non_wp_rules.insert(
            Key::from_bytes(regex.to_vec()),
            Value::String(query.to_vec()),
        );
    }
}
