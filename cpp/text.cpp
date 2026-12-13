#include "text.h"

#include "cell_grid.h"

#include <algorithm>
#include <cstring>

namespace cg
{
namespace
{
// More bytes than any cluster a cell can hold.
const size_t LONGEST = 128;

void utf8_push(std::string& out, uint32_t cp)
{
    if(cp < 0x80) out.push_back(char(cp));
    else if(cp < 0x800)
    {
        out.push_back(char(0xC0 | (cp >> 6)));
        out.push_back(char(0x80 | (cp & 0x3F)));
    }
    else if(cp < 0x10000)
    {
        out.push_back(char(0xE0 | (cp >> 12)));
        out.push_back(char(0x80 | ((cp >> 6) & 0x3F)));
        out.push_back(char(0x80 | (cp & 0x3F)));
    }
    else
    {
        out.push_back(char(0xF0 | (cp >> 18)));
        out.push_back(char(0x80 | ((cp >> 12) & 0x3F)));
        out.push_back(char(0x80 | ((cp >> 6) & 0x3F)));
        out.push_back(char(0x80 | (cp & 0x3F)));
    }
}

uint32_t to_upper(uint32_t cp)
{
    if(cp >= 'a' && cp <= 'z') return cp - 32;
    if(cp >= 0x00E0 && cp <= 0x00FE && cp != 0x00F7) return cp - 32;
    if(cp >= 0x0430 && cp <= 0x044F) return cp - 32;
    if(cp >= 0x0450 && cp <= 0x045F) return cp - 80;
    return cp;
}

uint32_t to_lower(uint32_t cp)
{
    if(cp >= 'A' && cp <= 'Z') return cp + 32;
    if(cp >= 0x00C0 && cp <= 0x00DE && cp != 0x00D7) return cp + 32;
    if(cp >= 0x0410 && cp <= 0x042F) return cp + 32;
    if(cp >= 0x0400 && cp <= 0x040F) return cp + 80;
    return cp;
}

bool is_letter(uint32_t cp)
{
    return (cp >= 'A' && cp <= 'Z') || (cp >= 'a' && cp <= 'z') ||
           (cp >= 0x00C0 && cp <= 0x00FF && cp != 0x00D7 && cp != 0x00F7) || (cp >= 0x0400 && cp <= 0x045F);
}
} // namespace

void utf8_next(const char*& s, uint32_t& cp)
{
    auto u = reinterpret_cast<const unsigned char*>(s);
    if(u[0] < 0x80)
    {
        cp = u[0];
        s += 1;
    }
    else if((u[0] >> 5) == 6 && u[1])
    {
        cp = ((u[0] & 31u) << 6) | (u[1] & 63u);
        s += 2;
    }
    else if((u[0] >> 4) == 14 && u[1] && u[2])
    {
        cp = ((u[0] & 15u) << 12) | ((u[1] & 63u) << 6) | (u[2] & 63u);
        s += 3;
    }
    else if(u[1] && u[2] && u[3])
    {
        cp = ((u[0] & 7u) << 18) | ((u[1] & 63u) << 12) | ((u[2] & 63u) << 6) | (u[3] & 63u);
        s += 4;
    }
    else
    {
        cp = 0xFFFD;
        s += 1;
    }
}

Cluster next_cluster(const char*& s)
{
    auto ascii = [](char c) { return static_cast<unsigned char>(c) < 0x80; };
    const char* start = s;
    uint32_t lead = 0;
    utf8_next(s, lead);
    // Nothing joins two ASCII characters, and most mail is made of them.
    if(ascii(start[0]) && ascii(start[1])) return {lead, 1};

    size_t bytes = 0;
    int width = cg_measure(start, strnlen(start, LONGEST), &bytes);
    s = start + bytes;
    return {lead, width};
}

int cells(const char* text)
{
    int w = 0;
    for(const char* s = text; *s;)
    {
        w += next_cluster(s).width;
    }

    return w;
}

std::string fit(const std::string& text, int cols)
{
    int w = 0;
    const char* s = text.c_str();
    const char* cut = s;
    while(*s)
    {
        w += next_cluster(s).width;
        if(w > cols) return std::string(text.c_str(), cut) + "…";
        if(w <= cols - 1) cut = s;
    }

    return text;
}

std::string loosely_squeezed(const std::string& s)
{
    std::string out;
    bool space = false;
    for(size_t i = 0; i < s.size(); i++)
    {
        bool nbsp = s.compare(i, 2, "\xC2\xA0") == 0;
        if(nbsp || std::strchr(" \t\r\n\f", s[i]))
        {
            space = true;
            i += nbsp;
            continue;
        }

        if(space) out += ' ';
        space = false;
        out += s[i];
    }

    if(space) out += ' ';
    return out;
}

std::string squeezed(const std::string& s)
{
    std::string out = loosely_squeezed(s);
    size_t start = out.compare(0, 1, " ") == 0, end = out.size();
    if(end > start && out[end - 1] == ' ') end--;
    return out.substr(start, end - start);
}

size_t word_count(const std::string& s) { return s.empty() ? 0 : size_t(std::count(s.begin(), s.end(), ' ')) + 1; }

void transform_case(std::string& text, Case mode)
{
    std::string out;
    out.reserve(text.size());
    bool in_word = false;
    for(const char* s = text.c_str(); *s;)
    {
        uint32_t cp = 0;
        utf8_next(s, cp);
        if(mode == Case::upper) cp = to_upper(cp);
        else if(mode == Case::lower) cp = to_lower(cp);
        else
        {
            bool letter = is_letter(cp);
            if(letter && !in_word) cp = to_upper(cp);
            in_word = letter;
        }

        utf8_push(out, cp);
    }

    text = std::move(out);
}

std::string folded(const std::string& s)
{
    std::string out = squeezed(s);
    transform_case(out, Case::lower);
    return out;
}
} // namespace cg
