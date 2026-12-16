#include "image_labels.h"

#include "alt_names.h"
#include "dom.h"
#include "geometry.h"
#include "hidden.h"
#include "link_names.h"
#include "said_already.h"
#include "shared_prefix.h"
#include "text.h"

#include <algorithm>
#include <array>
#include <set>
#include <utility>

using namespace litehtml;

namespace cg
{
namespace
{
// Mail tags each link with where in the mail it sits, in the query.
std::string page_of(const char* href)
{
    std::string url(href);
    return url.substr(0, url.find_first_of("?#"));
}

// The attributes that name an image, or the link round it, by trust.
const std::array<const char*, 3> NAME_ATTRS = {"alt", "title", "aria-label"};

// A picture with no alt this wide is a clickable banner, not a logo.
const float BANNER_PX = 300;

// Under this on a side, an image that names and opens nothing is a spacer.
const float SPACER_PX = 12;

// A picture says something, opens something, or is drawn large enough to
// show: a slice of a banner, a list's icon. A spacer image does none, and
// its box keeps the gap it was put there for.
bool picture(const element::ptr& img)
{
    for(const char* attr : NAME_ATTRS)
        if(const char* val = img->get_attr(attr); val && *val) return true;
    for(auto p = img->parent(); p; p = p->parent())
        if(tag_is(p, "a")) return true;
    const css_properties& css = img->css();
    return px_or(css.get_width(), SPACER_PX) >= SPACER_PX && px_or(css.get_height(), SPACER_PX) >= SPACER_PX;
}

struct LinkScan
{
    // The pages links with words open, and each link with none.
    std::set<std::string> worded;
    std::vector<std::pair<const element*, std::string>> bare;
    // Bare links since the last words, and those the next words were a link's.
    std::vector<const element*> pending;
    std::set<const element*> followed;
};

void scan(const element::ptr& el, LinkScan& s)
{
    if(unseen(el)) return;
    if(el->is_text())
    {
        std::string text;
        el->get_text(text);
        if(squeezed(text).empty()) return;
        if(link_of(el)) s.followed.insert(s.pending.begin(), s.pending.end());
        s.pending.clear();
        return;
    }
    if(tag_is(el, "a"))
        if(const char* href = el->get_attr("href"); href && *href)
        {
            std::string text;
            shown_text(el, text);
            if(!squeezed(text).empty()) s.worded.insert(page_of(href));
            else
            {
                s.pending.push_back(el.get());
                s.bare.emplace_back(el.get(), page_of(href));
            }
        }
    for(auto& child : el->children()) scan(child, s);
}

// Links that show nothing but whose page a button or a title opens too: a
// product's picture beside its title, or a banner over its button.
std::set<const element*> redundant_links(const element::ptr& root)
{
    LinkScan s;
    scan(root, s);
    for(auto& [link, page] : s.bare)
        if(s.worded.count(page)) s.followed.insert(link);
    return s.followed;
}

// A link to `#` or to nothing opens no page, so its picture needs no name.
bool leads_out(const element::ptr& link)
{
    const char* href = link->get_attr("href");
    return href && *href && *href != '#';
}

bool sized_icon(const element::ptr& img)
{
    float w = px_or(img->css().get_width(), -1), h = px_or(img->css().get_height(), -1);
    return (w >= 0 || h >= 0) && w <= 64 && h <= 64;
}

// Under one column wide or 2 px high: a tracking pixel or a spacer.
bool invisible(const element::ptr& img)
{
    float w = px_or(img->css().get_width(), -1), h = px_or(img->css().get_height(), -1);
    return (w >= 0 && w < CW) || (h >= 0 && h <= 2);
}

std::string name_of(const element::ptr& el)
{
    for(const char* attr : NAME_ATTRS)
        if(const char* value = el->get_attr(attr); value && *value)
            if(std::string name = alt_name(squeezed(value)); !name.empty()) return name;
    return "";
}

// The names of the icons under `el`, by the table each sits in.
void icon_names(const element::ptr& el, std::map<const element*, std::vector<std::string>>& out)
{
    if(el->is_comment() || el->css().get_display() == display_none) return;
    if(tag_is(el, "img") && sized_icon(el))
        if(std::string name = name_of(el); !name.empty()) out[table_of(el).get()].push_back(name);
    for(auto& child : el->children()) icon_names(child, out);
}

// An alt this many words long or fewer names a logo.
const size_t NAME_WORDS = 3;

// The images in document order before the mail's first words, and after its
// last: the sender's logo at the top or the bottom.
void ends(const element::ptr& el, std::vector<const element*>& before, std::vector<const element*>& after, bool& worded)
{
    if(unseen(el)) return;
    if(el->is_text())
    {
        std::string text;
        el->get_text(text);
        if(squeezed(text).empty()) return;
        worded = true;
        after.clear();
        return;
    }
    if(tag_is(el, "img")) (worded ? after : before).push_back(el.get());
    for(auto& child : el->children()) ends(child, before, after, worded);
}

// The pictures under `el` with a description, and the words those hold.
struct Described
{
    size_t pictures = 0;
    size_t words = 0;
};

void describe(const element::ptr& el, Described& d)
{
    if(unseen(el)) return;
    if(tag_is(el, "img") && !invisible(el))
        if(std::string name = name_of(el); description(name))
        {
            d.pictures++;
            d.words += word_count(name);
        }

    for(auto& child : el->children()) describe(child, d);
}
} // namespace

void ImageLabels::label(const element::ptr& root, int cols)
{
    label_widths = LabelWidths(cols);
    redundant = redundant_links(root);
    mail_words = MailWords(root);
    std::map<const element*, std::vector<std::string>> names;
    icon_names(root, names);
    for(auto& [table, in_table] : names)
        if(std::string prefix = shared_prefix(in_table); !prefix.empty()) prefixes.emplace(table, prefix);
    std::vector<const element*> before, after;
    bool worded = false;
    ends(root, before, after, worded);
    // A mail of pictures alone has no ends to tell a logo by.
    if(worded)
    {
        logos.insert(before.begin(), before.end());
        logos.insert(after.begin(), after.end());
    }
    // One described picture is a photo in a short mail; several that say
    // more than the text does are the mail, drawn whole as pictures.
    Described d;
    describe(root, d);
    told_in_pictures = d.pictures > 1 && d.words > mail_words.count();
    walk(root);
}

void ImageLabels::walk(const element::ptr& el)
{
    for(auto& child : el->children()) walk(child);
    if(!tag_is(el, "img")) return;
    if(picture(el)) pictured.push_back(el);
    if(el->css().get_display() != display_none) label_one(el);
}

// `name`, the name of `img`, as its row of icons shows it: each names its
// sender, and `Kraken on X` is `X`.
std::string ImageLabels::named(const element::ptr& img, const std::string& name, bool icon) const
{
    auto shared = prefixes.find(table_of(img).get());
    if(!icon || shared == prefixes.end() || name.compare(0, shared->second.size(), shared->second) != 0) return name;
    return name.substr(shared->second.size());
}

namespace
{
// The words of `node`, a text, a space or an inline box round them.
std::string words_of(const element::ptr& node)
{
    std::string text;
    shown_text(node, text);
    return squeezed(text);
}

// Words run on either side of `img` in its line: `Sent with ♥ from
// Berlin`, where its alt is a word of the sentence.
bool in_sentence(const element::ptr& img)
{
    auto parent = img->parent();
    style_display d = img->css().get_display();
    if(!parent || (d != display_inline_block && d != display_inline)) return false;
    const auto& kids = parent->children();
    auto at = std::find(kids.begin(), kids.end(), img);
    if(at == kids.end()) return false;
    auto before =
        std::find_if(std::make_reverse_iterator(at), kids.rend(), [](auto& k) { return !words_of(k).empty(); });
    auto after = std::find_if(std::next(at), kids.end(), [](auto& k) { return !words_of(k).empty(); });
    auto inline_text = [](const element::ptr& k) { return k->is_text() || k->css().get_display() == display_inline; };
    return before != kids.rend() && after != kids.end() && inline_text(*before) && inline_text(*after);
}
} // namespace

// What an image shows, before any cut to its box; empty when it goes.
std::string ImageLabels::text_for(const element::ptr& el, bool icon, const element::ptr& link, bool sole)
{
    std::string alt = name_of(el);
    if(alt.empty() && sole) alt = name_of(link);
    bool banner = alt.empty() && px_or(el->css().get_width(), 0) >= BANNER_PX;
    bool logo = logos.count(el.get()) && !banner && word_count(alt) <= NAME_WORDS;
    if(invisible(el) || logo || said_already(el, alt, mail_words)) return "";
    // An icon in a sentence is one of its words, and the sentence reads
    // wrong without it.
    bool spoken = word_count(alt) <= 2 && in_sentence(el);
    std::string shown = spoken ? shown_alt(alt, true, false) : shown_alt(alt, sole, icon);
    if(description(shown) && !told_in_pictures) shown.clear();
    if(!shown.empty() || !sole || icon) return named(el, shown, icon);
    if(redundant.count(link.get()) || !leads_out(link)) return "";
    // A second picture to the same page, in its link or another, tells the
    // reader nothing new.
    const char* href = link->get_attr("href");
    return labelled_hrefs.insert(href).second ? "[" + link_name(href) + "]" : "";
}

void ImageLabels::label_one(const element::ptr& el)
{
    bool icon = sized_icon(el);
    element::ptr link = link_of(el);
    std::string link_text;
    if(link) shown_text(link, link_text);
    bool sole = link && squeezed(link_text).empty();
    std::string label = text_for(el, icon, link, sole);
    if(!label_widths.fit(el, cells(label.c_str()), icon, sole))
    {
        el->css().set_display(display_none);
        return;
    }

    // Each image gets a src of its own: one icon file carries many alts.
    std::string key = "postal:image/" + std::to_string(labels.size());
    el->set_attr("src", key.c_str());
    el->parse_attributes();
    labels.emplace(key, label);
}

const std::string* ImageLabels::of(const std::string& src) const
{
    auto it = labels.find(src);
    return it == labels.end() ? nullptr : &it->second;
}
} // namespace cg
