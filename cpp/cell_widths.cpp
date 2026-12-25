#include "cell_widths.h"

using namespace litehtml;

namespace cg
{
namespace
{
// Whatever its tag: a mail lays out a `div` as a cell too.
void keep(const element::ptr& el, std::vector<std::pair<element::ptr, css_length>>& kept)
{
    if(el->css().get_display() == display_table_cell) kept.emplace_back(el, el->css().get_width());
    for(auto& child : el->children()) keep(child, kept);
}
} // namespace

CellWidths::CellWidths(const element::ptr& root) { keep(root, kept); }

void CellWidths::restore() const
{
    for(auto& [cell, width] : kept) cell->css().set_width(width);
}
} // namespace cg
