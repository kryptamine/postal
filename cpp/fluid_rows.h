// The rows of columns a mail sized in px, which must fit in cells too.
#ifndef CG_FLUID_ROWS_H
#define CG_FLUID_ROWS_H

#include <litehtml.h>

#include <map>
#include <vector>

namespace cg
{
class FluidRows
{
  public:
    // Before the snap. The space between two columns goes, and one with
    // no padding between keeps a column of its own width clear.
    FluidRows(const litehtml::element::ptr& root, float pane);
    // After the snap: what whole cells of padding and border added to a
    // row comes out of its last column.
    void fit_in_cells(const litehtml::element::ptr& root, float pane) const;

  private:
    void collect(const litehtml::element::ptr& box, float around, float pane);
    void fit(const litehtml::element::ptr& box, float around, float pane) const;

    // By the box they stand in, each row the elements of its columns.
    std::map<const litehtml::element*, std::vector<std::vector<litehtml::element::ptr>>> rows;
};
} // namespace cg

#endif
