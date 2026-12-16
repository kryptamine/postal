#include "icon_bars.h"

#include "dom.h"
#include "hidden.h"
#include "text.h"

#include <cstring>
#include <set>
#include <string>

using namespace litehtml;

namespace cg
{
namespace
{
// An icon is no larger on a side; a badge of a store is.
const float ICON_PX = 64;
const size_t BAR_ICONS = 3;
// A bar lies in the last third of the mail's words, by the footer: one
// higher up is the mail's own, the companies that viewed a profile.
const size_t TAIL_SHARE = 3;

bool labelled(const element::ptr& img)
{
    const char* src = img->get_attr("src");
    return src && std::strncmp(src, "postal:image/", 13) == 0;
}

void collect(const element::ptr& el, std::set<const element*>& out)
{
    if(tag_is(el, "img"))
    {
        float w = px_or(el->css().get_width(), ICON_PX + 1), h = px_or(el->css().get_height(), 0);
        if(w <= ICON_PX && h <= ICON_PX) out.insert(el.get());
    }
    for(auto& child : el->children()) collect(child, out);
}

// The pages the icon links under `el` open; false when it holds anything
// else that shows: a word, or a picture that is no icon link.
bool icon_links(const element::ptr& el, const std::set<const element*>& icons, std::set<std::string>& pages)
{
    if(unseen(el)) return true;
    if(tag_is(el, "img"))
    {
        element::ptr link = link_of(el);
        const char* href = link ? link->get_attr("href") : nullptr;
        if(!icons.count(el.get()) || !labelled(el) || !href) return false;
        pages.insert(href);
        return true;
    }
    for(auto& child : el->children())
        if(!icon_links(child, icons, pages)) return false;
    return true;
}
} // namespace

std::set<const element*> icons_under(const element::ptr& root)
{
    std::set<const element*> icons;
    collect(root, icons);
    return icons;
}

namespace
{
struct Walk
{
    const std::set<const element*>& icons;
    size_t total = 0, seen = 0;
};

size_t words_in(const element::ptr& el)
{
    if(unseen(el)) return 0;
    if(el->is_text())
    {
        std::string text;
        el->get_text(text);
        return word_count(text);
    }
    size_t n = 0;
    for(auto& child : el->children()) n += words_in(child);
    return n;
}

void drop(const element::ptr& el, Walk& w)
{
    if(unseen(el)) return;
    if(el->is_text())
    {
        w.seen += words_in(el);
        return;
    }
    std::set<std::string> pages;
    bool late = w.seen * TAIL_SHARE >= w.total * (TAIL_SHARE - 1);
    if(late && !worded(el) && icon_links(el, w.icons, pages) && pages.size() >= BAR_ICONS)
    {
        el->css().set_display(display_none);
        return;
    }

    for(auto& child : el->children()) drop(child, w);
}
} // namespace

void drop_icon_bars(const element::ptr& root, const std::set<const element*>& icons)
{
    Walk w{icons};
    w.total = words_in(root);
    drop(root, w);
}
} // namespace cg
