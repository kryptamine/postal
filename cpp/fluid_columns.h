// The columns of a fluid layout: inline-blocks or floats of set width that
// stand in a row. See docs/adr/0006-rendered-view-engine.md.
#ifndef CG_FLUID_COLUMNS_H
#define CG_FLUID_COLUMNS_H

#include <litehtml.h>

#include <optional>
#include <vector>

namespace cg
{
struct Column
{
    litehtml::element::ptr el;
    // What it takes of its row in px, padding, borders and margins included.
    float outer;
    bool floated;
};

using Row = std::vector<Column>;

// The px of padding and borders at both sides.
float inner_sides(const litehtml::css_properties& css);
// The px `el` gives its content in a box of `around` px.
float room_in(const litehtml::element::ptr& el, float around);
// `el` as a column in a box of `room` px, if it is one.
std::optional<Column> column(const litehtml::element::ptr& el, float room);
// The columns under `box` that follow one another, on one row or several.
std::vector<Row> runs_in(const litehtml::element::ptr& box, float room);
// Those runs as `room` px break them into rows.
std::vector<Row> rows_in(const litehtml::element::ptr& box, float room);
float width_of(const Row& row);
} // namespace cg

#endif
