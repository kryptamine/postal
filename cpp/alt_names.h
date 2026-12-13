// What an image's alt names, and what of that a reader is shown.
#ifndef CG_ALT_NAMES_H
#define CG_ALT_NAMES_H

#include <string>

namespace cg
{
// `alt` without the noun at its end that only calls it a picture:
// `Messaging icon` and `MessagingIcon` name `Messaging`, `Some Image` nothing.
std::string alt_name(const std::string& alt);
// Six words or more, a squeezed alt describes the picture rather than
// naming it: "An audience sits in a dark auditorium".
bool description(const std::string& alt);
// What of `alt`, an alt_name, names its picture; `sole` when the picture
// is all its link shows. A file's name names nothing a reader knows, and
// only says what a link's own picture opens.
std::string shown_alt(const std::string& alt, bool sole, bool icon);
} // namespace cg

#endif
