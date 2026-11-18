//! Classic-style themes compiled into the server (SPEC §8.3, ADR 0014).
//!
//! A classic theme is a Rust crate that implements [`Theme`]: `setup` is its
//! `functions.php`, and its templates are Rust functions registered under the
//! file names WordPress would look up (`single` is `single.php`,
//! `template-parts/content/content` is `template-parts/content/content.php`).
//! Lookup, loading and output buffering follow `template.php` and
//! `template-loader.php`; child themes resolve child first, then parent.
//!
//! The paths passed to hooks (`{type}_template`, `template_include`,
//! `wp_before_load_template`, ...) are the paths the template files would have
//! under ABSPATH; no file is read from them.
pub mod hierarchy;
pub mod html;
pub mod supports;
pub mod tags;

use crate::{ThemeContext, ThemeError};
use wprs_hooks::do_action;
use wprs_php::{PhpArray, Value};

/// A template function: the body of one PHP template file. `args` is the
/// `$args` array passed to `load_template()` (empty for hierarchy templates).
pub type TemplateFn<C> = fn(&mut C, &PhpArray) -> Result<(), ThemeError>;

/// The template files a theme provides, keyed by their path relative to the
/// theme directory.
pub struct Templates<C> {
    entries: Vec<(String, TemplateFn<C>)>,
}

impl<C> Default for Templates<C> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<C> Templates<C> {
    /// Registers `{name}.php`. A later registration of the same name replaces
    /// the earlier one.
    pub fn add(&mut self, name: &str, template: TemplateFn<C>) -> &mut Self {
        let file = format!("{name}.php");
        match self.entries.iter_mut().find(|(known, _)| *known == file) {
            Some(entry) => entry.1 = template,
            None => self.entries.push((file, template)),
        }
        self
    }

    /// The template registered for a relative file name (`single.php`).
    pub fn get(&self, file: &[u8]) -> Option<TemplateFn<C>> {
        self.entries
            .iter()
            .find(|(known, _)| known.as_bytes() == file)
            .map(|(_, template)| *template)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(name, _)| name.as_str())
    }
}

/// A compiled classic-style theme.
pub trait Theme<C: ThemeContext>: Send + Sync {
    /// The theme directory name (`get_stylesheet()` when active).
    fn stylesheet(&self) -> &'static str;
    /// The unchanged style.css. Its `Template:` header names the parent of a
    /// child theme.
    fn style_css(&self) -> &'static str;
    /// The theme's theme.json, when it has one. Hybrid classic themes with
    /// theme.json are not ported yet and refuse to load.
    fn theme_json(&self) -> Option<&'static str> {
        None
    }
    /// The template files of this theme (not its parent's).
    fn templates(&self, templates: &mut Templates<C>);
    /// functions.php: runs once per request before `after_setup_theme`.
    fn setup(&self, ctx: &mut C) -> Result<(), ThemeError>;
}

/// The active classic theme and its parent (the same theme when it is not a
/// child theme).
pub struct Active<C: 'static> {
    pub stylesheet: &'static dyn Theme<C>,
    pub template: &'static dyn Theme<C>,
}

impl<C> Clone for Active<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C> Copy for Active<C> {}

impl<C: ThemeContext> Active<C> {
    /// is_child_theme().
    pub fn is_child_theme(&self) -> bool {
        self.stylesheet.stylesheet() != self.template.stylesheet()
    }

    fn theme(&self, stylesheet: &str) -> Option<&'static dyn Theme<C>> {
        [self.stylesheet, self.template]
            .into_iter()
            .find(|theme| theme.stylesheet() == stylesheet)
    }
}

/// Request state for the classic theme layer.
#[derive(Debug, Default)]
pub struct ClassicState {
    /// The PHP output buffer stack. Index 0 is the response body.
    pub output: Vec<Vec<u8>>,
    /// Template paths included so far (PHP's included-files list, which
    /// `require_once` consults).
    pub included: Vec<Vec<u8>>,
    /// functions.php files ran and `after_setup_theme` fired.
    pub loaded: bool,
    /// $_wp_theme_features, in registration order.
    pub supports: Vec<(String, Value)>,
    /// Constants defined by theme-support registration (BACKGROUND_COLOR, ...).
    pub constants: Vec<(String, Value)>,
    /// A typed failure raised inside a hook callback; the hook dispatch was
    /// aborted and the caller turns it back into an error.
    pub error: Option<String>,
}

fn unsupported<T>(part: impl Into<String>) -> Result<T, ThemeError> {
    Err(ThemeError::Unsupported(part.into()))
}

fn option<C: ThemeContext>(ctx: &mut C, name: &str) -> Result<Vec<u8>, ThemeError> {
    match wprs_options::get(ctx, name, None)? {
        Value::String(s) => Ok(s),
        Value::Bool(false) => Ok(Vec::new()),
        _ => unsupported(format!("non-string {name} option")),
    }
}

/// get_stylesheet() / get_template(): the option through its filter.
fn theme_option<C: ThemeContext>(ctx: &mut C, name: &str) -> Result<String, ThemeError> {
    if ctx.hooks().has(name, None, None).to_bool() {
        return unsupported(format!("{name} filter callbacks"));
    }
    String::from_utf8(option(ctx, name)?)
        .map_err(|_| ThemeError::Unsupported(format!("non UTF-8 {name} option")))
}

/// The active theme when it is a compiled classic theme. `None` means the
/// active theme is not a classic theme (a bundled block theme serves it).
pub fn active<C: ThemeContext>(ctx: &mut C) -> Result<Option<Active<C>>, ThemeError> {
    let themes = ctx.classic_themes();
    if themes.is_empty() {
        return Ok(None);
    }
    let stylesheet = theme_option(ctx, "stylesheet")?;
    let Some(child) = themes.iter().find(|theme| theme.stylesheet() == stylesheet) else {
        return Ok(None);
    };
    let template = theme_option(ctx, "template")?;
    let Some(parent) = themes.iter().find(|theme| theme.stylesheet() == template) else {
        return unsupported(format!(
            "classic theme {stylesheet} with an uncompiled or block parent {template}"
        ));
    };
    Ok(Some(Active {
        stylesheet: *child,
        template: *parent,
    }))
}

/// wp-settings.php: each active theme's functions.php, child first, then
/// `after_setup_theme`. Runs once per request.
pub fn load_theme<C: ThemeContext>(ctx: &mut C) -> Result<Option<Active<C>>, ThemeError> {
    let Some(active) = active(ctx)? else {
        return Ok(None);
    };
    if ctx.theme_state().classic.loaded {
        return Ok(Some(active));
    }
    ctx.theme_state().classic.loaded = true;
    let mut themes = vec![active.stylesheet];
    if active.is_child_theme() {
        themes.push(active.template);
    }
    for theme in themes {
        // wp_enable_block_templates on after_setup_theme would add
        // block-templates support for a theme with theme.json.
        if theme.theme_json().is_some() {
            return unsupported(format!(
                "classic theme {} with theme.json",
                theme.stylesheet()
            ));
        }
        theme.setup(ctx)?;
    }
    do_action(ctx, "after_setup_theme", &[]);
    take_hook_error(ctx)?;
    Ok(Some(active))
}

/// Records a failure raised inside a hook callback and stops the dispatch.
pub fn hook_error<C: ThemeContext>(ctx: &mut C, error: ThemeError) {
    let state = &mut ctx.theme_state().classic;
    if state.error.is_none() {
        state.error = Some(error.to_string());
    }
    ctx.hooks().abort();
}

/// Turns a failure recorded by [`hook_error`] back into an error.
pub fn take_hook_error<C: ThemeContext>(ctx: &mut C) -> Result<(), ThemeError> {
    match ctx.theme_state().classic.error.take() {
        Some(error) => {
            ctx.hooks().resume();
            Err(ThemeError::Unsupported(error))
        }
        None => Ok(()),
    }
}

/// `echo`: appends to the innermost output buffer.
pub fn echo<C: ThemeContext>(ctx: &mut C, bytes: impl AsRef<[u8]>) {
    let output = &mut ctx.theme_state().classic.output;
    if output.is_empty() {
        output.push(Vec::new());
    }
    output
        .last_mut()
        .expect("output buffer")
        .extend_from_slice(bytes.as_ref());
}

/// ob_start().
pub fn ob_start<C: ThemeContext>(ctx: &mut C) {
    let output = &mut ctx.theme_state().classic.output;
    if output.is_empty() {
        output.push(Vec::new());
    }
    output.push(Vec::new());
}

/// ob_get_clean(): the innermost buffer's contents, or `None` when no buffer
/// was started.
pub fn ob_get_clean<C: ThemeContext>(ctx: &mut C) -> Option<Vec<u8>> {
    let output = &mut ctx.theme_state().classic.output;
    if output.len() < 2 {
        return None;
    }
    output.pop()
}

/// ABSPATH . 'wp-content/themes' (get_theme_root()).
pub fn theme_root<C: ThemeContext>(ctx: &mut C) -> Vec<u8> {
    [ctx.abspath().as_slice(), b"wp-content/themes"].concat()
}

/// get_stylesheet_directory() / get_template_directory() for a theme.
pub fn theme_directory<C: ThemeContext>(ctx: &mut C, theme: &str) -> Vec<u8> {
    [theme_root(ctx).as_slice(), b"/", theme.as_bytes()].concat()
}

/// ABSPATH . WPINC . '/theme-compat'.
pub fn compat_directory<C: ThemeContext>(ctx: &mut C) -> Vec<u8> {
    [ctx.abspath().as_slice(), b"wp-includes/theme-compat"].concat()
}

/// A template located by locate_template().
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    /// A file in a theme directory, by theme directory name and relative path.
    Theme { theme: &'static str, name: Vec<u8> },
    /// A file in wp-includes/theme-compat.
    Compat(Vec<u8>),
}

impl Located {
    /// The file path that hooks see.
    pub fn path<C: ThemeContext>(&self, ctx: &mut C) -> Vec<u8> {
        match self {
            Self::Theme { theme, name } => {
                [theme_directory(ctx, theme).as_slice(), b"/", name].concat()
            }
            Self::Compat(name) => [compat_directory(ctx).as_slice(), b"/", name].concat(),
        }
    }
}

/// The theme-compat files shipped in wp-includes/theme-compat.
pub const COMPAT_FILES: &[&str] = &[
    "comments.php",
    "embed-404.php",
    "embed-content.php",
    "embed.php",
    "footer-embed.php",
    "footer.php",
    "header-embed.php",
    "header.php",
    "sidebar.php",
];

/// locate_template( $template_names ): the first name found in the child
/// theme, then (for a child theme) the parent theme, then theme-compat.
pub fn locate_template<C: ThemeContext>(
    ctx: &mut C,
    active: Active<C>,
    names: &[Vec<u8>],
) -> Result<Option<Located>, ThemeError> {
    let _ = ctx;
    let child = registry(active.stylesheet);
    let parent = active.is_child_theme().then(|| registry(active.template));
    hierarchy::locate(
        names,
        |name| child.get(name).is_some(),
        parent
            .as_ref()
            .map(|parent| move |name: &[u8]| parent.get(name).is_some()),
        |name| COMPAT_FILES.iter().any(|file| file.as_bytes() == name),
    )
    .map(|found| {
        found.map(|(origin, name)| match origin {
            hierarchy::Origin::Stylesheet => Located::Theme {
                theme: active.stylesheet.stylesheet(),
                name,
            },
            hierarchy::Origin::Template => Located::Theme {
                theme: active.template.stylesheet(),
                name,
            },
            hierarchy::Origin::Compat => Located::Compat(name),
        })
    })
}

fn registry<C: ThemeContext>(theme: &dyn Theme<C>) -> Templates<C> {
    let mut templates = Templates::default();
    theme.templates(&mut templates);
    templates
}

/// The template a path names, after realpath() and is_file(): a registered
/// template of the active theme or its parent, or a theme-compat file.
pub fn resolve_path<C: ThemeContext>(
    ctx: &mut C,
    active: Active<C>,
    path: &[u8],
) -> Result<Option<Located>, ThemeError> {
    let Some(path) = hierarchy::realpath(path)? else {
        return Ok(None);
    };
    let compat = [compat_directory(ctx).as_slice(), b"/"].concat();
    if let Some(name) = path.strip_prefix(compat.as_slice()) {
        return Ok(COMPAT_FILES
            .iter()
            .any(|file| file.as_bytes() == name)
            .then(|| Located::Compat(name.to_vec())));
    }
    for theme in [active.stylesheet, active.template] {
        let directory = [theme_directory(ctx, theme.stylesheet()).as_slice(), b"/"].concat();
        if let Some(name) = path.strip_prefix(directory.as_slice()) {
            return Ok(registry(theme).get(name).map(|_| Located::Theme {
                theme: theme.stylesheet(),
                name: name.to_vec(),
            }));
        }
    }
    unsupported(format!(
        "template path outside the active theme: {}",
        String::from_utf8_lossy(&path)
    ))
}

/// Runs a located template file (`include`/`require`). With `once`, a file
/// already included in this request is skipped (`require_once`).
pub fn include<C: ThemeContext>(
    ctx: &mut C,
    active: Active<C>,
    located: &Located,
    once: bool,
    args: &PhpArray,
) -> Result<(), ThemeError> {
    let path = located.path(ctx);
    if once && ctx.theme_state().classic.included.contains(&path) {
        return Ok(());
    }
    let template = match located {
        Located::Compat(name) => {
            return unsupported(format!(
                "theme-compat/{} templates",
                String::from_utf8_lossy(name)
            ));
        }
        Located::Theme { theme, name } => {
            let Some(theme) = active.theme(theme) else {
                return unsupported(format!("template of inactive theme {theme}"));
            };
            match registry(theme).get(name) {
                Some(template) => template,
                None => {
                    return unsupported(format!(
                        "unregistered template {}",
                        String::from_utf8_lossy(name)
                    ));
                }
            }
        }
    };
    ctx.theme_state().classic.included.push(path);
    template(ctx, args)
}

/// load_template( $_template_file, $load_once, $args ).
pub fn load_template<C: ThemeContext>(
    ctx: &mut C,
    active: Active<C>,
    located: &Located,
    load_once: bool,
    args: &PhpArray,
) -> Result<(), ThemeError> {
    let path = Value::String(located.path(ctx));
    let hook_args = [path, Value::Bool(load_once), Value::Array(args.clone())];
    do_action(ctx, "wp_before_load_template", &hook_args);
    take_hook_error(ctx)?;
    include(ctx, active, located, load_once, args)?;
    do_action(ctx, "wp_after_load_template", &hook_args);
    take_hook_error(ctx)
}

/// locate_template( $template_names, $load, $load_once, $args ): the
/// located template, loaded when `load` is set.
pub fn locate_and_load<C: ThemeContext>(
    ctx: &mut C,
    active: Active<C>,
    names: &[Vec<u8>],
    load: bool,
    load_once: bool,
    args: &PhpArray,
) -> Result<Option<Located>, ThemeError> {
    let located = locate_template(ctx, active, names)?;
    if load && let Some(located) = &located {
        load_template(ctx, active, located, load_once, args)?;
    }
    Ok(located)
}

/// template-loader.php for a classic theme, after template_redirect: the
/// located template is included and the output buffer becomes the body.
pub fn serve<C: ThemeContext>(
    ctx: &mut C,
    main: &wprs_query::wp_query::WpQuery,
    active: Active<C>,
) -> Result<crate::Response, ThemeError> {
    ctx.theme_state().main = Some(main.clone());
    ctx.feed_state().post = main.posts.first().cloned();
    ctx.feed_state().wp_query = Some(std::sync::Arc::new(main.clone()));
    let template = hierarchy::template_loader(ctx, active, main)?;
    ctx.theme_state().classic.output = vec![Vec::new()];
    if let Some(path) = template
        && let Some(located) = resolve_path(ctx, active, &path)?
    {
        let path = Value::String(located.path(ctx));
        do_action(ctx, "wp_before_include_template", &[path]);
        take_hook_error(ctx)?;
        include(ctx, active, &located, false, &PhpArray::new())?;
    }
    // Open buffers are flushed at shutdown.
    let body = std::mem::take(&mut ctx.theme_state().classic.output).concat();
    let headers = crate::document_headers(ctx, main)?;
    let status = if ctx.theme_state().sent_404 { 404 } else { 200 };
    Ok(crate::Response {
        status,
        headers,
        body,
    })
}
