#include "even_lines.h"

#include "dom.h"
#include "geometry.h"
#include "hidden.h"
#include "text.h"

#include <litehtml/render_inline_context.h>

#include <algorithm>
#include <cmath>
#include <optional>
#include <set>
#include <string>
#include <vector>

using namespace litehtml;

namespace cg
{
namespace
{
// A word where the layout put it.
struct Piece
{
    float left, right;
    int row;
    // A space parts it from the one before: a line may break there.
    bool spaced;
};

// The words between two breaks of the mail's own.
using Line = std::vector<Piece>;

struct Prose
{
    std::vector<Line> lines = std::vector<Line>(1);
    // A space stands after the words so far.
    bool spaced = false;
    bool linked = false;
    // A mark stands alone, as between the links of a menu.
    bool marked = false;
};

bool parts_links(const std::string& word) { return word == "|" || word == "•" || word == "·"; }

// Adds the words of `el`; false when it holds a box or a picture too.
bool gather(const element::ptr& el, Prose& prose)
{
    prose.linked |= tag_is(el, "a");
    for(auto& child : el->children())
    {
        if(unseen(child)) continue;
        if(tag_is(child, "br"))
        {
            // Where that space does not fit, the break is on a row of its own.
            if(prose.spaced && !prose.lines.back().empty()) prose.lines.back().back().right += CW;
            prose.lines.emplace_back();
            prose.spaced = false;
            continue;
        }

        if(!child->is_text())
        {
            if(!in_line(child) || child->is_replaced() || !gather(child, prose)) return false;
            continue;
        }

        std::string text;
        child->get_text(text);
        text = squeezed(text);
        prose.marked |= parts_links(text);
        if(text.empty() || !child->get_render_item())
        {
            prose.spaced = true;
            continue;
        }

        position p = child->get_placement();
        prose.lines.back().push_back({float(p.x), float(p.x + p.width), first_cell(float(p.y), CH), prose.spaced});
        prose.spaced = false;
    }

    return true;
}

struct Width
{
    // Of the longer row as laid out, and of the longer when broken evenly.
    float now, even;
};

// Nothing for a line on more than two rows, or one read from the right.
std::optional<Width> width_of(const Line& line)
{
    if(line.empty()) return Width{0, 0};
    // Each piece's ends as if the line stood on one row.
    std::vector<std::pair<float, float>> ends;
    float from = line.front().left, before = 0, longest = 0;
    int rows = 1;
    for(size_t i = 0; i < line.size(); i++)
    {
        const Piece& p = line[i];
        if(i > 0 && p.row != line[i - 1].row)
        {
            if(++rows > 2 || p.row < line[i - 1].row) return std::nullopt;
            before = ends.back().second + (p.spaced ? CW : 0);
            from = p.left;
        }
        else if(i > 0 && p.left < line[i - 1].right) return std::nullopt;
        ends.emplace_back(before + p.left - from, before + p.right - from);
        longest = std::max(longest, p.right - from);
    }

    if(rows == 1) return Width{longest, longest};
    float even = longest;
    for(size_t i = 1; i < line.size(); i++)
        if(line[i].spaced) even = std::min(even, std::max(ends[i - 1].second, ends.back().second - ends[i].first));
    return Width{longest, even};
}

// The words of a centred block of nothing but words; none when it is another.
Prose centred(const element::ptr& el)
{
    const css_properties& css = el->css();
    Prose prose, none;
    if(css.get_text_align() != text_align_center || in_line(el)) return none;
    if(css.get_white_space() != white_space_normal || !el->get_render_item()) return none;
    // A row of a menu would start with its mark.
    return gather(el, prose) && !(prose.linked && prose.marked) ? prose : none;
}

// The longest row of `prose` now, and when each line is broken evenly;
// nothing to leave it.
std::optional<Width> evened(const Prose& prose)
{
    Width widest{0, 0};
    for(auto& line : prose.lines)
    {
        std::optional<Width> own = width_of(line);
        if(!own) return std::nullopt;
        widest = {std::max(widest.now, own->now), std::max(widest.even, own->even)};
    }

    return widest.even < widest.now ? std::optional(widest) : std::nullopt;
}

size_t rows_of(const Prose& prose)
{
    std::set<int> rows;
    for(auto& line : prose.lines)
        for(auto& piece : line) rows.insert(piece.row);
    return rows.size();
}

void walk(const element::ptr& el, std::vector<Evened>& out)
{
    if(unseen(el) || el->is_text()) return;
    const Prose prose = centred(el);
    const auto* lines = dynamic_cast<const render_item_inline_context*>(el->get_render_item().get());
    const std::optional<Width> longest = evened(prose);
    if(lines && longest)
    {
        const pixel_t width = el->get_placement().width;
        const float spare = std::floor((float(width) - longest->even) / CW) * CW;
        el->css().line_inset = {width, std::max(spare, 0.f), lines->max_line_width()};
        out.push_back({el, rows_of(prose), float(el->get_placement().height)});
    }

    for(auto& child : el->children()) walk(child, out);
}
} // namespace

std::vector<Evened> even_lines(const element::ptr& root)
{
    std::vector<Evened> evened;
    walk(root, evened);
    return evened;
}

bool restore_grown(const std::vector<Evened>& evened)
{
    bool any = false;
    for(auto& [el, rows, height] : evened)
        if(rows_of(centred(el)) > rows || float(el->get_placement().height) > height)
        {
            el->css().line_inset = {};
            any = true;
        }

    return any;
}
} // namespace cg
