// The words a mail shows right before and right after each image.
#ifndef CG_WORDS_AROUND_H
#define CG_WORDS_AROUND_H

#include <litehtml.h>

#include <map>
#include <string>

namespace cg
{
// In reading order, whatever boxes hold the words: a caption in the next
// column of a fluid layout sits in another table than its picture.
class WordsAround
{
  public:
    void scan(const litehtml::element::ptr& root);
    // Whether the words just before `img` end with `alt`, or the words just
    // after it start with it. `alt` is folded.
    [[nodiscard]] bool say(const litehtml::element* img, const std::string& alt) const;

  private:
    void walk(const litehtml::element::ptr& el);

    std::string text;
    // Where in `text` each image sits.
    std::map<const litehtml::element*, size_t> at;
};
} // namespace cg

#endif
