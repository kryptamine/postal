#include "mail_words.h"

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

bool ends_with(const std::string& s, const std::string& end)
{
    return s.size() >= end.size() && s.compare(s.size() - end.size(), end.size(), end) == 0;
}
} // namespace

MailWords::MailWords(const element::ptr& root)
{
    walk(root);
    all_folded = folded(text);
}

void MailWords::walk(const element::ptr& el)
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

bool MailWords::beside(const element* img, const std::string& alt) const
{
    auto found = at.find(img);
    if(alt.empty() || found == at.end()) return false;
    size_t pos = found->second;
    size_t from = lead_byte(text, pos > REACH ? pos - REACH : 0);
    // Padded with a space, a match ends on a word's edge.
    std::string before = " " + folded(text.substr(from, pos - from));
    std::string after = folded(text.substr(pos, lead_byte(text, pos + REACH) - pos)) + " ";
    return ends_with(before, " " + alt) || after.compare(0, alt.size() + 1, alt + " ") == 0;
}

size_t MailWords::count() const { return word_count(all_folded); }

bool MailWords::show(const std::string& alt) const { return all_folded.find(alt) != std::string::npos; }
} // namespace cg
