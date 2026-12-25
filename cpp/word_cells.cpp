#include "word_cells.h"

using namespace litehtml;

namespace cg
{
namespace
{
void gather(const element::ptr& el, std::vector<Box>& out)
{
    for(auto& child : el->children()) gather(child, out);
    if(!el->children().empty() || !el->get_render_item()) return;
    position p = el->get_placement();
    if(float(p.width) <= 0 || float(p.height) <= 0) return;
    // As litehtml does before it draws.
    p.round();
    out.push_back(cells_of(p));
}
} // namespace

std::vector<Box> word_cells(const element::ptr& el)
{
    std::vector<Box> out;
    gather(el, out);
    return out;
}

bool each_cell(Grid& grid, const element::ptr& el, const std::function<void(cg_cell&)>& f)
{
    const std::vector<Box> words = word_cells(el);
    for(auto& word : words)
        for(int r = word.r0; r <= word.r1 && r < grid.rows(); r++)
            for(int c = word.c0; c <= word.c1; c++)
                if(cg_cell* cell = grid.at(r, c)) f(*cell);
    return !words.empty();
}
} // namespace cg
