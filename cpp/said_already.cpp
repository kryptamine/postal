#include "said_already.h"

#include "dom.h"
#include "text.h"

using namespace litehtml;

namespace cg
{
namespace
{
// An alt this long is a title rather than a name.
const int TITLE_CELLS = 16;

// The levels above an image its caption or its row's text is looked for in.
const int NEARBY = 5;

// The nearest text around `el` already says `alt`, as a caption or a
// name beside an avatar or a status icon does.
bool repeats_nearby(const element::ptr& el, const std::string& alt)
{
    if(alt.empty()) return false;
    auto p = el->parent();
    for(int depth = 0; p && depth < NEARBY; depth++, p = p->parent())
    {
        // A table's other rows are other content, not this image's row.
        if(tag_is(p, "table") || tag_is(p, "tbody") || tag_is(p, "thead")) return false;
        std::string text;
        shown_text(p, text);
        text = folded(text);
        // Past a caption's or a table row's length, the text is the mail's.
        if(!text.empty()) return text.size() <= 200 && text.find(alt) != std::string::npos;
    }

    return false;
}

// A title the mail shows as text is a card's picture beside its caption,
// however far the markup puts it; a name is looked for nearby only.
bool titles(const std::string& alt, const MailWords& words)
{
    return cells(alt.c_str()) >= TITLE_CELLS && words.show(alt);
}
} // namespace

bool said_already(const element::ptr& img, const std::string& alt, const MailWords& words)
{
    std::string said = folded(alt);
    return !said.empty() && (repeats_nearby(img, said) || words.beside(img.get(), said) || titles(said, words));
}
} // namespace cg
