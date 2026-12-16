#include "icon_bars.h"

#include "dom.h"
#include "hidden.h"
#include "text.h"

#include <set>
#include <string>

using namespace litehtml;

namespace cg
{
namespace
{
const size_t BAR_ICONS = 3;
// A bar lies in the last third of the mail's words, by the footer: one
// higher up is the mail's own, the companies that viewed a profile.
const size_t TAIL_SHARE = 3;

struct Walk
{
    const std::set<const element*>& icons;
    size_t total, seen = 0;
};

// The pages the icon links under `el` open; false when it holds anything
// else that shows: a word, or a picture that is no icon link.
bool icon_links(const element::ptr& el, const Walk& w, std::set<std::string>& pages)
{
    if(unseen(el)) return true;
    if(tag_is(el, "img"))
    {
        element::ptr link = link_of(el);
        if(!link || !w.icons.count(el.get())) return false;
        pages.insert(link->get_attr("href"));
        return true;
    }
    for(auto& child : el->children())
        if(!icon_links(child, w, pages)) return false;
    return true;
}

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
    if(late && !worded(el) && icon_links(el, w, pages) && pages.size() >= BAR_ICONS)
    {
        el->css().set_display(display_none);
        return;
    }

    for(auto& child : el->children()) drop(child, w);
}
} // namespace

void drop_icon_bars(const element::ptr& root, const std::set<const element*>& icons)
{
    Walk w{icons, words_in(root)};
    drop(root, w);
}
} // namespace cg
