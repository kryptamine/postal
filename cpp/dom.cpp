#include "dom.h"

#include "colour.h"
#include "hidden.h"
#include "text.h"

#include <cstdlib>
#include <cstring>

using namespace litehtml;

namespace cg
{
bool tag_is(const element::ptr& el, const char* tag) { return std::strcmp(el->get_tagName(), tag) == 0; }

bool in_px(const css_length& l) { return !l.is_predefined() && l.units() == css_units_px; }

bool share(const css_length& l) { return !l.is_predefined() && l.units() == css_units_percentage; }

bool cell_tag(const element::ptr& el) { return tag_is(el, "td") || tag_is(el, "th"); }

float px_or(const css_length& l, float none)
{
    return !l.is_predefined() && l.units() == css_units_px ? float(l.val()) : none;
}

void shown_text(const element::ptr& el, std::string& out)
{
    if(unseen(el)) return;
    if(el->is_text() || el->is_space()) el->get_text(out);
    for(auto& child : el->children()) shown_text(child, out);
}

web_color fill_of(const element::ptr& el)
{
    return el->is_text() ? web_color::transparent : el->css().get_bg().m_color;
}

bool filled(const element::ptr& el)
{
    web_color fill = fill_of(el);
    return fill.alpha && !page_light(rgb(fill));
}

bool shown(const css_border& b)
{
    return b.width.val() > 0 && b.style != border_style_none && b.style != border_style_hidden;
}

bool shown(const border& b)
{
    return float(b.width) > 0.f && b.style != border_style_none && b.style != border_style_hidden;
}

element::ptr link_of(const element::ptr& el)
{
    for(auto p = el->parent(); p; p = p->parent())
        if(tag_is(p, "a"))
            if(const char* href = p->get_attr("href"); href && *href) return p;
    return nullptr;
}

element::ptr block_of(const element::ptr& el)
{
    element::ptr block = el->parent();
    while(block && block->css().get_display() == display_inline) block = block->parent();
    return block;
}

std::vector<element::ptr> cells_of(const element::ptr& row)
{
    std::vector<element::ptr> cells;
    for(auto& child : row->children())
        if(tag_is(child, "td") || tag_is(child, "th") || child->css().get_display() == display_table_cell)
            cells.push_back(child);
    return cells;
}

bool boxed(const element::ptr& el)
{
    const css_borders& b = el->css().get_borders();
    for(const css_border* e : {&b.top, &b.bottom, &b.left, &b.right})
        if(!shown(*e) || e->color.alpha == 0) return false;
    return true;
}

bool sized_icon(const element::ptr& img)
{
    float w = px_or(img->css().get_width(), -1), h = px_or(img->css().get_height(), -1);
    return (w >= 0 || h >= 0) && w <= ICON_PX && h <= ICON_PX;
}

bool worded(const element::ptr& el)
{
    std::string text;
    shown_text(el, text);
    return !squeezed(text).empty();
}

bool bare(const element::ptr& el)
{
    for(auto& child : el->children())
    {
        if(unseen(child)) continue;
        if(child->is_text())
        {
            std::string text;
            child->get_text(text);
            if(squeezed(text).empty()) continue;
        }

        return false;
    }

    return true;
}

void hide(css_border& b)
{
    b.style = border_style_none;
    b.width = css_length(0, css_units_px);
}

element::ptr table_of(const element::ptr& el)
{
    auto p = el->parent();
    while(p && !tag_is(p, "table")) p = p->parent();
    return p;
}

bool in_line(const element::ptr& el)
{
    style_display d = el->css().get_display();
    return d == display_inline || d == display_inline_text;
}

void leaf_boxes(const element::ptr& el, std::vector<position>& out)
{
    if(el->children().empty())
    {
        if(el->get_render_item())
        {
            position p = el->get_placement();
            if(float(p.width) > 0 && float(p.height) > 0) out.push_back(p);
        }
        return;
    }
    for(auto& child : el->children()) leaf_boxes(child, out);
}

std::vector<element::ptr> rows_of(const element::ptr& table)
{
    std::vector<element::ptr> rows;
    for(auto& child : table->children())
        if(tag_is(child, "tr")) rows.push_back(child);
        else if(tag_is(child, "thead") || tag_is(child, "tbody") || tag_is(child, "tfoot"))
            for(auto& row : child->children())
                if(tag_is(row, "tr")) rows.push_back(row);
    return rows;
}

bool spanned(const element::ptr& table, const char* attr)
{
    for(auto& row : rows_of(table))
        for(auto& c : cells_of(row))
            if(const char* span = c->get_attr(attr); span && std::strtol(span, nullptr, 10) > 1) return true;
    return false;
}
} // namespace cg
