// Centred lines broken evenly: the second of two was whatever did not fit,
// often one short word alone.
#ifndef CG_EVEN_LINES_H
#define CG_EVEN_LINES_H

#include <litehtml.h>

#include <vector>

namespace cg
{
struct Evened
{
    litehtml::element::ptr el;
    // Before: the rows its words stood on, and its height in px. A break its
    // last line had no room for adds a row with no word.
    size_t rows;
    float height;
};

// After layout: a centred block of nothing but words, none of whose lines
// wraps onto more than two, gets less room for them, until each two are of
// about one length. The layout must run again when any is returned.
std::vector<Evened> even_lines(const litehtml::element::ptr& root);
// Gives its room back to each block that grew; true when one did.
bool restore_grown(const std::vector<Evened>& evened);
} // namespace cg

#endif
