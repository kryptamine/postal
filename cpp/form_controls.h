// The controls of a form in a mail, kept to a size worth reading past.
#ifndef CG_FORM_CONTROLS_H
#define CG_FORM_CONTROLS_H

#include <litehtml.h>

namespace cg
{
// A list to choose from is a few rows high, a field no wider than its box and
// a text to write in as large as its words, whatever they ask for.
void limit_controls(const litehtml::element::ptr& root);
} // namespace cg

#endif
