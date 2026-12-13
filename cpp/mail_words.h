// The words a mail shows, in reading order, and where each image sits in them.
#ifndef CG_MAIL_WORDS_H
#define CG_MAIL_WORDS_H

#include <litehtml.h>

#include <map>
#include <string>

namespace cg
{
// Reading order holds whatever boxes the words are in: a caption in the
// next column of a fluid layout sits in another table than its picture.
class MailWords
{
  public:
    MailWords() = default;
    explicit MailWords(const litehtml::element::ptr& root);
    // The words just before `img` end with `alt`, or those just after start
    // with it. `alt` is folded, as is everything asked of these words.
    [[nodiscard]] bool beside(const litehtml::element* img, const std::string& alt) const;
    // How many words the mail shows.
    [[nodiscard]] size_t count() const;
    // The mail shows `alt` anywhere.
    [[nodiscard]] bool show(const std::string& alt) const;

  private:
    void walk(const litehtml::element::ptr& el);

    std::string text;
    std::string all_folded;
    // Where in `text` each image sits.
    std::map<const litehtml::element*, size_t> at;
};
} // namespace cg

#endif
