#include "picture_boxes.h"

#include "dom.h"
#include "emptied_columns.h"

#include <algorithm>
#include <set>

using namespace litehtml;

namespace cg
{
namespace
{
bool cell(const element::ptr& el) { return tag_is(el, "td") || tag_is(el, "th"); }

bool hidden(const element::ptr& el) { return el->css().get_display() == display_none; }

void fit(const element::ptr& picture, const Contents& contents)
{
    for(auto box = picture->parent(); box && !hidden(box); box = box->parent())
    {
        // A space beside a picture sits on its label's row and sizes nothing.
        if(const Holds& h = contents.of(box.get()); h.over || !h.words().empty()) break;
        box->css().set_height(css_length::predef_value(sizing_auto));
        box->css().set_min_height(css_length(0, css_units_px));
    }
}

// Hides the outermost box round a gone picture that shows nothing else. A
// cell stays, or the columns of its row would shift, and so does a row
// another row spans; returns the outermost empty cell passed, if any.
element::ptr drop_box(const element::ptr& picture, const Contents& contents)
{
    element::ptr empty, emptied_cell;
    for(auto box = picture->parent(); box && !tag_is(box, "body"); box = box->parent())
    {
        if(hidden(box)) return nullptr;
        if(!contents.of(box.get()).shows_nothing()) break;
        if(cell(box)) emptied_cell = box;
        else if(!tag_is(box, "tr") || !spanned(table_of(box), "rowspan")) empty = box;
    }
    if(empty) empty->css().set_display(display_none);
    return emptied_cell;
}

void fit_over_backdrop(const element::ptr& root, const Contents& contents, bool over_backdrop)
{
    const auto& images = root->css().get_bg().m_image;
    over_backdrop =
        over_backdrop || std::any_of(images.begin(), images.end(), [](auto& image) { return !image.url.empty(); });
    if(over_backdrop && !contents.of(root.get()).shows_nothing())
    {
        root->css().set_height(css_length::predef_value(sizing_auto));
        root->css().set_min_height(css_length(0, css_units_px));
    }

    for(auto& child : root->children()) fit_over_backdrop(child, contents, over_backdrop);
}
} // namespace

void fit_backdrops(const element::ptr& root, const Contents& contents) { fit_over_backdrop(root, contents, false); }

void fit_picture_boxes(const std::vector<element::ptr>& pictures, const Contents& contents)
{
    for(auto& picture : pictures) fit(picture, contents);

    std::set<element::ptr> emptied;
    for(auto& picture : pictures)
    {
        if(!hidden(picture)) continue;
        element::ptr c = drop_box(picture, contents);
        if(c && tag_is(c->parent(), "tr")) emptied.insert(c);
    }
    for(auto& c : emptied) give_up_column(c, contents);
}
} // namespace cg
