#include "font_sizes.h"

#include "dom.h"
#include "hidden.h"
#include "text.h"
#include "word_cells.h"

#include <algorithm>
#include <map>
#include <set>
#include <string>
#include <vector>

using namespace litehtml;

namespace cg
{
namespace
{
const float BODY_PX = 13;
// This share of the body's size or smaller is the small print.
const float SMALL_PRINT = 0.85f;
// This share of the body's size and this many px or larger is a heading:
// an h3 at 18 px over a 16 px body is not.
const float TITLE = 1.4f;
const float TITLE_PX = 18;
// A mail with fewer rows of the body's words has no body to set the small
// print off from.
const int BODY_ROWS = 3;
const size_t HEADING_ROWS = 2;

void letters(const element::ptr& el, std::map<float, size_t>& count)
{
    if(unseen(el)) return;
    if(el->is_text())
    {
        std::string text;
        el->get_text(text);
        if(size_t n = squeezed(text).size()) count[float(el->css().get_font_metrics().font_size)] += n;
        return;
    }
    for(auto& child : el->children()) letters(child, count);
}

// Words of one size that follow one another, in whatever boxes.
struct Run
{
    float size;
    // And the spaces between them, which an underline draws.
    std::vector<element::ptr> words;
    std::set<int> rows;
    // The boxes its first and last words lie in.
    Box first, last;
};

// `spaces`: those since the last word.
void runs(const element::ptr& el, std::vector<Run>& out, std::vector<element::ptr>& spaces)
{
    if(unseen(el)) return;
    for(auto& child : el->children()) runs(child, out, spaces);
    if(!el->is_text()) return;
    std::string text;
    el->get_text(text);
    if(squeezed(text).empty()) return spaces.push_back(el);
    const std::vector<Box> cells = word_cells(el);
    if(cells.empty() || cells.front().r1 < cells.front().r0 || cells.front().c1 < cells.front().c0) return;
    const Box box = cells_of(block_of(el)->get_placement());
    auto size = float(el->css().get_font_metrics().font_size);
    if(out.empty() || out.back().size != size) out.push_back({size, {}, {}, box, box});
    else out.back().words.insert(out.back().words.end(), spaces.begin(), spaces.end());
    spaces.clear();
    out.back().words.push_back(el);
    out.back().rows.insert(cells.front().r0);
    out.back().last = box;
}

bool share_columns(const Box& a, const Box& b) { return std::max(a.c0, b.c0) <= std::min(a.c1, b.c1); }

// `run` stands over `under`, the words after it, on rows of its own: `before`,
// null at the start of the mail, may end on them only in another column.
bool heads(const Run& run, const Run& under, const Run* before)
{
    if(run.size < std::max(under.size * TITLE, TITLE_PX) || run.rows.size() > HEADING_ROWS) return false;
    if(*under.rows.begin() <= *run.rows.rbegin() ||
       !(share_columns(run.first, under.first) || share_columns(run.last, under.first)))
        return false;
    return !before || !before->rows.count(*run.rows.begin()) || !share_columns(before->last, run.first);
}

// A word of the mail's, or a space: not the name of a picture.
bool own_text(const cg_cell& c) { return (c.flags & CG_TEXT) && !(c.flags & (CG_ALT | CG_BORDER)); }

bool worded(const cg_cell& c) { return own_text(c) && !is(c, " "); }

bool body_word(const cg_cell& c) { return worded(c) && !(c.flags & CG_SMALL) && c.link == 0; }
} // namespace

float body_size(const element::ptr& root)
{
    std::map<float, size_t> count;
    letters(root, count);
    auto most = [](auto& a, auto& b) { return a.second < b.second; };
    auto from = count.lower_bound(BODY_PX) == count.end() ? count.begin() : count.lower_bound(BODY_PX);
    return from == count.end() ? 0 : std::max_element(from, count.end(), most)->first;
}

uint32_t size_flags(float size, float body)
{
    if(body <= 0) return 0;
    if(size <= body * SMALL_PRINT) return CG_SMALL;
    return size >= std::max(body * TITLE, TITLE_PX) ? CG_TITLE : 0;
}

void mark_headings(const element::ptr& root, Grid& grid)
{
    std::vector<Run> all;
    std::vector<element::ptr> spaces;
    runs(root, all, spaces);
    for(size_t i = 0; i + 1 < all.size(); i++)
        if(heads(all[i], all[i + 1], i ? &all[i - 1] : nullptr))
            for(auto& word : all[i].words)
                each_cell(grid, word, [](cg_cell& c) {
                    if(own_text(c)) c.flags |= CG_TITLE;
                });
}

void keep_small_print(Grid& grid)
{
    int rows = grid.rows();
    auto row_has = [&grid](int r, bool (*test)(const cg_cell&)) {
        auto row = grid.drawn.begin() + std::ptrdiff_t(r) * grid.cols;
        return std::any_of(row, row + grid.cols, test);
    };
    std::vector<int> body;
    for(int r = 0; r < rows; r++)
        if(row_has(r, body_word)) body.push_back(r);
    int start = rows;
    if(int(body.size()) >= BODY_ROWS)
        for(int r = body.back() + 1; r < rows && start == rows; r++)
            if(!row_has(r - 1, worded)) start = r;
    for(int i = 0; i < start * grid.cols; i++) grid.drawn[size_t(i)].flags &= ~uint32_t(CG_SMALL);
}
} // namespace cg
