#include "icon_bars.h"

#include "contents.h"
#include "dom.h"
#include "hidden.h"
#include "text.h"

#include <algorithm>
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
    size_t total;
    size_t seen = 0;
    // The block of the last words, null once a picture shows after them.
    element::ptr before = nullptr;
};

// The pages the icon links of a box open: those that show, and those whose
// icon went for its name.
struct Pages
{
    std::set<std::string> shown, gone;
};

// Gathers the pages under `el`; false when it holds anything else that
// shows: a word, or a picture that is no icon link.
bool icon_links(const element::ptr& el, const Walk& w, Pages& pages)
{
    if(tag_is(el, "img"))
    {
        bool icon = w.icons.count(el.get()) > 0;
        if(icon) (unseen(el) ? pages.gone : pages.shown).insert(link_of(el)->get_attr("href"));
        return icon || unseen(el);
    }

    if(unseen(el)) return true;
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

bool broken(const element::ptr& el)
{
    const auto& in = el->children();
    return el->is_break() || std::any_of(in.begin(), in.end(), broken);
}

// One short line of words that ends in a colon.
bool caption(const element::ptr& block)
{
    if(!block || link_of(block) || broken(block)) return false;
    const Contents contents(block);
    const Holds& h = contents.of(block.get());
    const std::string words = h.words();
    return !h.anchored && !h.labelled && !h.blocks && !words.empty() && words.back() == ':';
}

// A cell stays, or the columns of its row would shift.
void drop_caption(const element::ptr& block)
{
    if(!cell_tag(block)) block->css().set_display(display_none);
    else
        for(auto& child : block->children()) child->css().set_display(display_none);
}

void drop(const element::ptr& el, Walk& w)
{
    if(unseen(el)) return;
    if(el->is_text())
    {
        w.seen += words_in(el);
        if(worded(el)) w.before = block_of(el);
        return;
    }

    if(tag_is(el, "img")) w.before = nullptr;
    Pages pages;
    bool late = w.seen * TAIL_SHARE >= w.total * (TAIL_SHARE - 1);
    if(late && !worded(el) && icon_links(el, w, pages))
    {
        if((pages.shown.empty() ? pages.gone : pages.shown).size() >= BAR_ICONS)
        {
            // One already empty keeps the gap it stands for.
            if(!pages.shown.empty()) el->css().set_display(display_none);
            if(caption(w.before)) drop_caption(w.before);
            return;
        }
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
