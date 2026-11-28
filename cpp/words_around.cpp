#include "words_around.h"

#include "dom.h"
#include "hidden.h"
#include "text.h"

using namespace litehtml;

namespace cg
{
namespace
{
// The words looked at on each side: a name or a caption, not the mail.
const size_t REACH = 200;

// `pos` moved back onto the first byte of the UTF-8 sequence it is in.
size_t lead_byte(const std::string& s, size_t pos)
{
    while(pos > 0 && pos < s.size() && (static_cast<unsigned char>(s[pos]) & 0xC0) == 0x80) pos--;
    return pos;
}
} // namespace

void WordsAround::scan(const element::ptr& root) { walk(root); }

void WordsAround::walk(const element::ptr& el)
{
    if(unseen(el)) return;
    if(el->is_text() || el->is_space())
    {
        el->get_text(text);
        return;
    }
    // Two blocks' words read apart even with no space between them.
    bool block = el->css().get_display() != display_inline;
    if(block) text += ' ';
    if(tag_is(el, "img")) at.emplace(el.get(), text.size());
    for(auto& child : el->children()) walk(child);
    if(block) text += ' ';
}

bool WordsAround::say(const element* img, const std::string& alt) const
{
    auto found = at.find(img);
    if(alt.empty() || found == at.end()) return false;
    size_t pos = found->second;
    size_t from = lead_byte(text, pos > REACH ? pos - REACH : 0);
    std::string before = folded(text.substr(from, pos - from));
    std::string after = folded(text.substr(pos, lead_byte(text, pos + REACH) - pos));
    bool ends = before.size() >= alt.size() && before.compare(before.size() - alt.size(), alt.size(), alt) == 0 &&
                (before.size() == alt.size() || before[before.size() - alt.size() - 1] == ' ');
    bool starts = after.compare(0, alt.size(), alt) == 0 && (after.size() == alt.size() || after[alt.size()] == ' ');
    return ends || starts;
}
} // namespace cg
