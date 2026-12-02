//! The render callbacks of the ported dynamic blocks.
//!
//! Each block module lists the blocks it renders in its own `renderers()`
//! function, the way each block's `index.php` registers its own
//! `render_callback` with register_block_type_from_metadata. Porting a block
//! touches only its module. [`all`] lists each module once; a new module adds
//! one line there.
//!
//! [`super::render`] asks this table first. Blocks still rendered inline in
//! its `match` move here as their arms move into modules.

use crate::{ThemeContext, ThemeError};
use wprs_blocks::Block;

/// A render_callback: the block, its rendered inner blocks ($content), and
/// the markup it returns.
pub(crate) type Callback<C> = fn(&mut C, &Block, &[u8]) -> Result<Vec<u8>, ThemeError>;

/// One dynamic block and its render callback.
pub(crate) struct Renderer<C> {
    pub name: &'static [u8],
    pub callback: Callback<C>,
}

impl<C> Renderer<C> {
    pub(crate) fn new(name: &'static [u8], callback: Callback<C>) -> Self {
        Renderer { name, callback }
    }
}

fn all<C: ThemeContext>() -> Vec<Renderer<C>> {
    [
        crate::accordion::renderers(),
        crate::archives::renderers(),
        crate::breadcrumbs::renderers(),
        crate::button::renderers(),
        crate::calendar::renderers(),
        crate::categories::renderers(),
        crate::comments::renderers(),
        crate::excerpt::renderers(),
        crate::footnotes::renderers(),
        crate::gallery::renderers(),
        crate::latest_comments::renderers(),
        crate::latest_posts::renderers(),
        crate::legacy_widget::renderers(),
        crate::loginout::renderers(),
        crate::media_text::renderers(),
        crate::navigation::renderers(),
        crate::navigation_items::renderers(),
        crate::navigation_link::renderers(),
        crate::overlay_close::renderers(),
        crate::playlist::renderers(),
        crate::post_author::renderers(),
        crate::post_featured_image::renderers(),
        crate::post_navigation::renderers(),
        crate::post_time_to_read::renderers(),
        crate::query_loop::renderers(),
        crate::read_more::renderers(),
        crate::reusable_block::renderers(),
        crate::rss::renderers(),
        crate::search::renderers(),
        crate::site_logo::renderers(),
        crate::tabs::renderers(),
        crate::tag_cloud::renderers(),
        crate::term_blocks::renderers(),
        crate::term_template::renderers(),
        crate::terms::renderers(),
        crate::video::renderers(),
        crate::widget_group::renderers(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The render callback registered for a block name, if one is ported here.
pub(crate) fn find<C: ThemeContext>(name: &[u8]) -> Option<Callback<C>> {
    let all = all::<C>();
    let mut matches = all.iter().filter(|r| r.name == name);
    let found = matches.next().map(|r| r.callback);
    debug_assert!(
        matches.next().is_none(),
        "two renderers registered for {}",
        String::from_utf8_lossy(name)
    );
    found
}

/// Every block name in the table, for the binary's duplicate-name test
/// (`ThemeContext` is implemented only there).
pub fn names<C: ThemeContext>() -> Vec<&'static [u8]> {
    all::<C>().into_iter().map(|r| r.name).collect()
}
