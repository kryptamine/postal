#include "emptied_fluid_columns.h"

#include "dom.h"
#include "fluid_columns.h"
#include "hidden.h"

#include <algorithm>
#include <set>

using namespace litehtml;

namespace cg
{
namespace
{
void scale(css_length& l, float outer, float by)
{
    if(share(l)) l.set_value(l.val() * by, css_units_percentage);
    else if(in_px(l) && l.val() > 0) l.set_value(l.val() + outer * (by - 1), css_units_px);
}

void widen(const Column& c, float by)
{
    css_properties& css = c.el->css();
    css_length width = css.get_width(), most = css.get_max_width();
    // A column 100% wide up to a limit is as wide as its limit.
    if(!share(width) || width.val() < 100) scale(width, c.outer, by);
    scale(most, c.outer, by);
    css.set_width(width);
    css.set_max_width(most);
}

// A box of 100% and its padding is wider than the one round it, and the
// ends of the lines that now fill it would lie past that.
void hold_padding(const element::ptr& box)
{
    css_properties& css = box->css();
    if(share(css.get_width()) && css.get_width().val() >= 100) css.set_box_sizing(box_sizing_border_box);
}

void fill_the_row(const element::ptr& el)
{
    hold_padding(el->parent());
    css_properties& css = el->css();
    bool table = css.get_display() == display_table;
    if(!table) css.set_display(display_block);
    css.set_float(float_none);
    css.set_width(table ? css_length(100, css_units_percentage) : css_length::predef_value(sizing_auto));
    css.set_min_width(css_length(0, css_units_px));
    css.set_max_width(css_length::predef_value(0));
}

// Its picture is a background, which is never fetched either.
bool backdrop(const element::ptr& el)
{
    if(unseen(el) || el->is_text()) return false;
    const auto& images = el->css().get_bg().m_image;
    const auto& in = el->children();
    return std::any_of(images.begin(), images.end(), [](auto& image) { return !image.url.empty(); }) ||
           std::any_of(in.begin(), in.end(), backdrop);
}

class Leaving
{
  public:
    Leaving(const std::vector<element::ptr>& pictures, const Contents& contents) : contents(contents)
    {
        for(auto& picture : pictures)
            for(auto box = picture; box; box = box->parent())
                if(!pictured.insert(box.get()).second) break;
    }

    void walk(const element::ptr& box, float around)
    {
        if(unseen(box) || box->is_text()) return;
        float room = room_in(box, around);
        for(auto& run : runs_in(box, room))
            if(Row left = shown_in(run); left.size() == 1 && run.size() > 1) leave_alone(run, left.front());
        for(auto& row : rows_in(box, room)) settle(row);
        for(auto& child : box->children()) walk(child, room);
    }

  private:
    [[nodiscard]] Row shown_in(const Row& row) const
    {
        Row left;
        for(auto& c : row)
            if(!emptied(c)) left.push_back(c);
        return left;
    }

    // Alone however the pane breaks the run: a picture over its words in a
    // narrow one leaves them no less room than beside them.
    void leave_alone(const Row& run, const Column& left)
    {
        hide_emptied(run);
        fill_the_row(left.el);
    }

    void settle(const Row& row)
    {
        Row left = shown_in(row);
        if(left.empty() || left.size() == row.size()) return;
        if(left.size() == 1) return leave_alone(row, left.front());
        hide_emptied(row);
        float kept = width_of(left);
        // Negative margins can leave a row no width to share.
        if(kept <= 0) return;
        float by = width_of(row) / kept;
        for(auto& c : left) widen(c, by);
    }

    void hide_emptied(const Row& row) const
    {
        for(auto& c : row)
            if(emptied(c)) c.el->css().set_display(display_none);
    }

    // One that never held a picture is the mail's own gutter, or a swatch.
    [[nodiscard]] bool emptied(const Column& c) const
    {
        return contents.of(c.el.get()).shows_nothing() && (pictured.count(c.el.get()) || backdrop(c.el));
    }

    const Contents& contents;
    std::set<const element*> pictured;
};
} // namespace

void give_up_fluid_columns(const element::ptr& root, const std::vector<element::ptr>& pictures,
                           const Contents& contents, float pane)
{
    Leaving(pictures, contents).walk(root, pane);
}
} // namespace cg
