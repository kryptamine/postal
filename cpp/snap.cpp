#include "snap.h"

#include "colour.h"
#include "dom.h"
#include "geometry.h"
#include "hidden.h"

#include <algorithm>
#include <cstdlib>
#include <utility>

using namespace litehtml;

namespace cg
{
namespace
{
void snap(css_length& l, float (*to)(float))
{
    if(!l.is_predefined() && l.units() == css_units_px) l.set_value(to(l.val()), css_units_px);
}

bool share(const css_length& l) { return !l.is_predefined() && l.units() == css_units_percentage; }

bool under_a_row(const css_length& l) { return !l.is_predefined() && l.units() == css_units_px && l.val() < CH; }

// An empty zero-height block with borders is a divider, like `<hr>`.
bool rule_box(const element::ptr& el, const css_properties& css, const css_margins& p)
{
    if(tag_is(el, "hr")) return true;
    if(css.get_display() != display_block) return false;
    bool zero_h = css.get_height().is_predefined() || under_a_row(css.get_height());
    bool zero_min = css.get_min_height().is_predefined() || under_a_row(css.get_min_height());
    return zero_h && zero_min && p.top.val() == 0 && p.bottom.val() == 0 && bare(el);
}

// An empty fill under half a row high is a rule drawn in a colour: under a
// row it covered no cell's centre, and the line under a signature or
// between a receipt's sections left only blank rows. It takes a top border.
void hairline(const element::ptr& el, css_properties& css, uint32_t under)
{
    const web_color& own = css.get_bg().m_color;
    float high = px_or(css.get_height(), 0);
    bool narrow = px_or(css.get_width(), 4 * CW) < 4 * CW;
    if(!own.alpha || high <= 0 || high >= CH / 2 || narrow || !bare(el) || alike(rgb(own), under)) return;
    css_borders b = css.get_borders();
    b.top = css_border();
    b.top.style = border_style_solid;
    b.top.width = css_length(CH, css_units_px);
    b.top.color = own;
    css.set_borders(b);
    background bg = css.get_bg();
    bg.m_color = web_color::transparent;
    css.set_bg(bg);
    css.set_height(css_length(0, css_units_px));
    css.set_padding(css_margins());
}

// A transparent border, or one the colour of the fill under it, takes no
// room. A page-light or grey fill may give way to the terminal's background
// (src/render/mail_colours.rs), and then the border is the box's shape.
void hide_unseen(css_borders& b, uint32_t fill)
{
    bool fill_may_go = !fill || page_light(fill) || grey(fill);
    for(css_border* e : {&b.top, &b.bottom, &b.left, &b.right})
    {
        if(!shown(*e)) continue;
        if(e->color.alpha < 13 || (!fill_may_go && alike(over(fill, e->color), fill))) hide(*e);
    }
}

// Inline-blocks holding blocks are the columns of a fluid layout. On the
// baseline their bottoms line up, which only images of one height hide.
void top_aligned(const element::ptr& el, css_properties& css)
{
    // litehtml lays the lines of an inline box aligned so over each other.
    bool edge = css.get_vertical_align() == va_top || css.get_vertical_align() == va_bottom;
    if(edge && css.get_display() == display_inline && !tag_is(el, "img")) css.set_vertical_align(va_baseline);
    if(css.get_display() != display_inline_block || css.get_vertical_align() != va_baseline) return;
    for(auto& child : el->children())
        if(child->is_block_box() || child->css().get_display() == display_table)
        {
            css.set_vertical_align(va_top);
            return;
        }
}

// A shown border is one cell thick: a row above and below, a column at each
// side. A rule has no content between its edges, so four such borders would
// draw an empty box two rows high: one edge is the line.
void one_cell_thick(css_borders& b, bool rule)
{
    if(shown(b.top)) b.top.width = CH;
    if(shown(b.bottom)) b.bottom.width = CH;
    if(shown(b.left)) b.left.width = CW;
    if(shown(b.right)) b.right.width = CW;
    if(rule && (shown(b.top) || shown(b.bottom)))
    {
        if(shown(b.top)) b.bottom.width = 0;
        b.left.width = b.right.width = 0;
    }
}

// A block set as wide as its container spills by its borders: 2 px in a
// browser, two columns here, where the right one left the pane.
void within_borders(const element::ptr& el, css_properties& css, const css_borders& b)
{
    css_length w = css.get_width();
    bool full = share(w) && w.val() >= 100;
    bool block = css.get_display() == display_block && css.get_float() == float_none && !tag_is(el, "img");
    if(full && block && (shown(b.left) || shown(b.right))) css.set_width(css_length::predef_value(sizing_auto));
}

// A table cell takes no min-width or max-width, as in Blink: a fluid
// column of `display: table-cell; max-width: 320px` stood at half the pane.
void cell_widths(css_properties& css)
{
    if(css.get_display() != display_table_cell) return;
    css.set_min_width(css_length::predef_value(0));
    css.set_max_width(css_length::predef_value(0));
}

// An empty block's margins collapse through it, as in a browser; litehtml
// adds them, and an unclosed `<p>` left two blank rows.
void collapse_through_empty(const element::ptr& el, css_properties& css)
{
    const css_borders& b = css.get_borders();
    const css_margins& p = css.get_padding();
    if(css.get_display() != display_block || !bare(el) || b.top.width.val() != 0 || b.bottom.width.val() != 0 ||
       p.top.val() != 0 || p.bottom.val() != 0 || px_or(css.get_height(), 0) != 0 ||
       px_or(css.get_min_height(), 0) != 0)
        return;
    css_margins m = css.get_margins();
    m.top = m.bottom = css_length(0, css_units_px);
    css.set_margins(m);
}

// A list item's top and bottom margins take its first and last child's, as
// a block's do: `<li><p>` stood two rows from the item before.
void collapse_into_item(const element::ptr& el, css_properties& css)
{
    if(css.get_display() != display_list_item) return;
    element::ptr first, last;
    for(auto& child : el->children())
    {
        if(unseen(child) || child->css().get_display() != display_block) continue;
        if(!first) first = child;
        last = child;
    }
    if(!first) return;
    css_margins m = css.get_margins(), p = css.get_padding();
    css_margins fm = first->css().get_margins(), lm = last->css().get_margins();
    if(p.top.val() == 0 && px_or(fm.top, -1) > 0)
    {
        m.top.set_value(std::max(px_or(m.top, 0), px_or(fm.top, 0)), css_units_px);
        fm.top.set_value(0, css_units_px);
        first->css().set_margins(fm);
        if(first == last) lm = std::move(fm);
    }
    if(p.bottom.val() == 0 && px_or(lm.bottom, -1) > 0)
    {
        m.bottom.set_value(std::max(px_or(m.bottom, 0), px_or(lm.bottom, 0)), css_units_px);
        lm.bottom.set_value(0, css_units_px);
        last->css().set_margins(lm);
    }
    css.set_margins(m);
}

// Quotes nested deeper than this stand at the last one's indent.
const int QUOTE_LEVELS = 4;

// A reply chain quotes each mail a level deeper, three columns each: at
// seventeen levels the oldest words stood in a column half the pane.
void flatten_deep_quote(const element::ptr& el, css_properties& css, css_borders& b)
{
    if(!tag_is(el, "blockquote")) return;
    int depth = 0;
    for(auto a = el; a; a = a->parent()) depth += tag_is(a, "blockquote");
    if(depth <= QUOTE_LEVELS) return;
    css_margins m = css.get_margins(), p = css.get_padding();
    m.left = p.left = css_length(0, css_units_px);
    css.set_margins(m);
    css.set_padding(p);
    hide(b.left);
}

// Inline padding under a column sets a word off a page-light fill, which
// gives way to the terminal: a space stood before the comma after `CLAUDE.md`.
// With no fill, it is the gap between two words.
void unpad_light_inline(const element::ptr& el, const css_properties& css, css_margins& p)
{
    if(css.get_display() != display_inline || !css.get_bg().m_color.alpha || filled(el)) return;
    for(css_length* side : {&p.left, &p.right})
        if(px_or(*side, CW) < CW) side->set_value(0, css_units_px);
}

// `fill` is the background the nearest ancestor with one is drawn in.
void snap_box(const element::ptr& el, uint32_t fill)
{
    css_properties& css = el->css();
    hairline(el, css, fill);
    if(const web_color& own = css.get_bg().m_color; own.alpha) fill = rgb(own);
    top_aligned(el, css);
    // One line of text is one row. Set here, not in a user style: litehtml
    // lets an author's `line-height: 1.5 !important` win over the user's.
    css.line_height().css_value = css_length::predef_value(0);
    css.line_height().computed_value = css.get_font_metrics().height;

    collapse_through_empty(el, css);
    collapse_into_item(el, css);
    css_margins m = css.get_margins();
    snap(m.top, rows_above);
    snap(m.bottom, rows_below);
    snap(m.left, columns);
    snap(m.right, columns);
    css.set_margins(m);

    css_borders b = css.get_borders();
    hide_unseen(b, fill);
    flatten_deep_quote(el, css, b);
    // A border is a row of its own, which already sets the text apart: under
    // it, padding short of a full row would only add a blank one.
    css_margins p = css.get_padding();
    if(shown(b.top) && under_a_row(p.top)) p.top.set_value(0, css_units_px);
    if(shown(b.bottom) && under_a_row(p.bottom)) p.bottom.set_value(0, css_units_px);
    snap(p.top, rows_above);
    snap(p.bottom, rows_below);
    unpad_light_inline(el, css, p);
    snap(p.left, columns);
    snap(p.right, columns);
    css.set_padding(p);
    one_cell_thick(b, rule_box(el, css, p));
    css.set_borders(b);
    within_borders(el, css, b);
    cell_widths(css);

    // A share of the page's height has no base: a mail has no page to
    // fill, and `height: 100%` took the 1000-row viewport instead.
    css_length h = css.get_height();
    if(share(h)) h = css_length::predef_value(sizing_auto);
    snap(h, rows_above);
    css.set_height(h);
    css_length min_h = css.get_min_height();
    if(share(min_h)) min_h = css_length(0, css_units_px);
    snap(min_h, rows_above);
    css.set_min_height(min_h);

    css_length spacing = css.get_border_spacing_y();
    snap(spacing, rows_above);
    css.set_border_spacing_y(spacing);
    // A collapsed border gives each cell half its width, which puts a rule
    // between two rows; separate borders with no spacing look the same.
    if(css.get_border_collapse() == border_collapse_collapse)
    {
        css.set_border_collapse(border_collapse_separate);
        css.set_border_spacing_x(css_length(0, css_units_px));
        css.set_border_spacing_y(css_length(0, css_units_px));
    }

    for(auto& child : el->children()) snap_box(child, fill);
}

// The rows of a table that collapses its borders draw theirs on their cells:
// such a table is laid out with separate borders, where a row draws none.
void border_cells(const element::ptr& el)
{
    for(auto& child : el->children()) border_cells(child);
    if(!tag_is(el, "tr") || el->css().get_border_collapse() != border_collapse_collapse) return;
    const css_borders& row = el->css().get_borders();
    for(auto& cell : cells_of(el))
    {
        css_borders b = cell->css().get_borders();
        if(!shown(b.top)) b.top = row.top;
        // A cell that spans rows ends under another row's rule.
        if(!shown(b.bottom) && std::strtol(cell->get_attr("rowspan", "1"), nullptr, 10) <= 1) b.bottom = row.bottom;
        cell->css().set_borders(b);
        // A rule under each row sets it apart from the next.
        css_margins p = cell->css().get_padding();
        if(!shown(row.bottom) || !under_a_row(p.top)) continue;
        p.top.set_value(0, css_units_px);
        cell->css().set_padding(p);
    }
}
} // namespace

void snap_tree(const element::ptr& root)
{
    border_cells(root);
    snap_box(root, 0);
}
} // namespace cg
