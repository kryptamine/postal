#include "alt_names.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <string_view>

namespace cg
{
namespace
{
constexpr std::array PICTURE_NOUNS = {"icon", "image", "img", "logo", "picture", "photo", "banner", "illustration"};
// What a picture of a person is called after their name: `Ann's profile`.
constexpr std::array PORTRAIT_NOUNS = {"profile", "avatar"};
constexpr std::array POSSESSIVES = {"'s", "\u2019s"};
constexpr std::array ARTICLES = {"a", "an", "the", "some"};

template <size_t N> bool among(std::string word, const std::array<const char*, N>& words)
{
    for(auto& ch : word) ch = char(std::tolower(static_cast<unsigned char>(ch)));
    return std::find(words.begin(), words.end(), word) != words.end();
}

// `Ann Lee's profile` names `Ann Lee`, the person the picture shows.
std::string portrayed(const std::string& name)
{
    size_t cut = name.find_last_of(' ');
    if(cut == std::string::npos || !among(name.substr(cut + 1), PORTRAIT_NOUNS)) return name;
    std::string owner = name.substr(0, cut);
    for(std::string_view s : POSSESSIVES)
        if(owner.size() > s.size() && owner.compare(owner.size() - s.size(), s.size(), s) == 0)
            return owner.substr(0, owner.size() - s.size());
    return owner;
}

// Six words or more, a squeezed alt describes the picture rather than
// naming it: "An audience sits in a dark auditorium".
bool description(const std::string& alt) { return std::count(alt.begin(), alt.end(), ' ') >= 5; }

// One word with a `_`, as `github_original_white`.
bool file_name(const std::string& alt)
{
    return alt.find(' ') == std::string::npos && alt.find('_') != std::string::npos;
}

// An icon's file says what it shows, then how it is drawn.
std::string file_subject(const std::string& alt) { return alt.substr(0, alt.find('_')); }

std::string file_words(std::string alt)
{
    std::replace(alt.begin(), alt.end(), '_', ' ');
    return alt;
}

// One lowercase word, as `dots` or `car`.
bool file_word(const std::string& alt)
{
    return !alt.empty() && std::all_of(alt.begin(), alt.end(), [](unsigned char c) { return std::islower(c) != 0; });
}
// Where the picture noun ending a camel-case word starts, or npos: a mail's
// template names its icons so, and `RuStoreIcon` names `RuStore`.
size_t camel_noun(const std::string& word)
{
    if(word.find(' ') != std::string::npos) return std::string::npos;
    for(size_t cut = word.size(); cut-- > 1;)
        if(std::isupper(static_cast<unsigned char>(word[cut])))
        {
            auto before = static_cast<unsigned char>(word[cut - 1]);
            bool hump = std::islower(before) || std::isdigit(before);
            return hump && among(word.substr(cut), PICTURE_NOUNS) ? cut : std::string::npos;
        }

    return std::string::npos;
}
} // namespace

std::string alt_name(const std::string& alt)
{
    std::string out = alt;
    for(size_t cut; (cut = camel_noun(out)) != std::string::npos;) out.resize(cut);
    if(size_t cut = out.find(' '); cut != std::string::npos && among(out.substr(0, cut), PICTURE_NOUNS))
        out = out.substr(cut + 1);
    size_t cut = out.find_last_of(' ');
    std::string last = out.substr(cut == std::string::npos ? 0 : cut + 1);
    if(!among(last, PICTURE_NOUNS)) return out;
    std::string rest = cut == std::string::npos ? "" : out.substr(0, cut);
    if(rest.find(' ') == std::string::npos && among(rest, ARTICLES)) return "";
    return portrayed(rest);
}

std::string shown_alt(const std::string& alt, bool sole, bool icon)
{
    // An icon, or a file's name, decorates the text beside it.
    if(!sole && (icon || file_word(alt) || file_name(alt))) return "";
    std::string shown = file_name(alt) ? (icon ? file_subject(alt) : file_words(alt)) : alt;
    return description(shown) ? "" : shown;
}
} // namespace cg
