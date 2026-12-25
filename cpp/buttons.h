// Buttons found and laid out one row high before the snap, and given one
// shape after the draw.
#ifndef CG_BUTTONS_H
#define CG_BUTTONS_H

#include "contents.h"
#include "grid.h"

#include <litehtml.h>

#include <vector>

namespace cg
{
struct Button
{
    litehtml::element::ptr el;
    // The outermost box in the fill its label lies on that shows nothing
    // else. Inside `el` where that is a band round a button in white.
    litehtml::element::ptr shell;
    // A fill on words in their line, with no padding over or under them.
    bool marked_words;
};

// Every button under `root` loses its padding, height and borders: its
// label is its one row. One drawn as a border alone gets a fill in the
// border's colour, so every button has one shape. Returns the buttons.
std::vector<Button> flatten_buttons(const litehtml::element::ptr& root, const Contents& contents);
// After the draw: each of `buttons` is its label in bold with two cells of
// its fill at each side, whatever width and padding the mail gave it, on
// the label's rows alone, however high its row stretched it.
void shape_buttons(const std::vector<Button>& buttons, Grid& grid);
} // namespace cg

#endif
