//! An HTML part as Preview lines: html2text lays it out, after a pass over
//! its DOM that drops what mail hides and reshapes layout tables.

mod clean;
mod decorator;
mod dom;
mod hidden;
mod lines;
mod nesting;
mod repeats;
mod tables;
mod wraps;

use html2text::{
    RcDom,
    config::{self, Config, ImageRenderMode},
};

use crate::render::styled_line::StyledLine;
use decorator::Decorator;

/// Columns enough for nearly any paragraph on one line. Each `<hr>` is drawn
/// this long too, so no more than that.
const WHOLE: usize = 10_000;

#[derive(Clone, Copy)]
pub enum Links {
    /// Link text only: the Preview reaches URLs through hint mode.
    Inline,
    /// `text[n]`, and every URL listed at the end, for the `$PAGER` copy.
    Footnotes,
}

/// `html` laid out in lines at most `width` columns wide, where it can be.
pub fn render(html: &str, width: usize, links: Links) -> Result<Vec<StyledLine>, html2text::Error> {
    let config = config(links);
    let dom = cleaned(&config, html, width)?;
    lay_out(&config, &dom, width)
}

/// As `render`, each row that goes on from the one above marked so.
/// html2text does not say where it broke a line: this lays `html` out twice.
pub fn wrapped(
    html: &str,
    width: usize,
    links: Links,
) -> Result<Vec<StyledLine>, html2text::Error> {
    let config = config(links);
    let dom = cleaned(&config, html, width)?;
    let mut rows = lay_out(&config, &dom, width)?;
    wraps::mark(&mut rows, &lay_out(&config, &dom, WHOLE)?);
    Ok(rows)
}

fn config(links: Links) -> Config<Decorator> {
    config::with_decorator(Decorator)
        .use_doc_css()
        .no_table_borders()
        .allow_width_overflow()
        // A URL broken across lines can no longer be copied whole.
        .no_link_wrapping()
        .link_footnotes(matches!(links, Links::Footnotes))
        .empty_img_mode(ImageRenderMode::IgnoreEmpty)
}

fn cleaned(
    config: &Config<Decorator>,
    html: &str,
    width: usize,
) -> Result<RcDom, html2text::Error> {
    let dom = config.parse_html(html.as_bytes())?;
    nesting::flatten(&dom);
    clean::clean(&dom, width);
    repeats::drop_repeated_images(&dom);
    Ok(dom)
}

fn lay_out(
    config: &Config<Decorator>,
    dom: &RcDom,
    width: usize,
) -> Result<Vec<StyledLine>, html2text::Error> {
    let tree = config.dom_to_render_tree(dom)?;
    Ok(lines::styled(config.render_to_lines(tree, width)?))
}
