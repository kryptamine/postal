// Whether the mail says in words what an image's alt says.
#ifndef CG_SAID_ALREADY_H
#define CG_SAID_ALREADY_H

#include "mail_words.h"

#include <litehtml.h>

#include <string>

namespace cg
{
// `alt` is in the text nearest `img`, or the words beside it in reading
// order say it, or it is a title the mail shows anywhere. Every comparison
// is of folded text, so case does not count.
bool said_already(const litehtml::element::ptr& img, const std::string& alt, const MailWords& words);
} // namespace cg

#endif
