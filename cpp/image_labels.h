// Images are never fetched, so each one goes, or shows as a label one row
// high: its alt, or the name of a link with nothing else to show. See
// docs/adr/0006-rendered-view-engine.md.
#ifndef CG_IMAGE_LABELS_H
#define CG_IMAGE_LABELS_H

#include "label_widths.h"
#include "mail_words.h"

#include <litehtml.h>

#include <map>
#include <set>
#include <string>
#include <vector>

namespace cg
{
class ImageLabels
{
  public:
    // Hides or sizes every image under `root` before layout, `cols` wide.
    void label(const litehtml::element::ptr& root, int cols);
    // The widths of the labels kept, to settle after a layout.
    LabelWidths& widths() { return label_widths; }
    // Images that say or open something, hidden or shown.
    [[nodiscard]] const std::vector<litehtml::element::ptr>& pictures() const { return pictured; }
    // Icons in a link, kept as labels or gone.
    [[nodiscard]] const std::set<const litehtml::element*>& icons() const { return linked_icons; }
    // The label of an image `label` kept, by the id it gave it.
    [[nodiscard]] const std::string* of(litehtml::uint_ptr image) const;

  private:
    void walk(const litehtml::element::ptr& el);
    void label_one(const litehtml::element::ptr& el);
    std::string text_for(const litehtml::element::ptr& el, bool icon, const litehtml::element::ptr& link, bool sole);
    [[nodiscard]] std::string named(const litehtml::element::ptr& img, const std::string& name, bool icon) const;

    // Each at its image's id less one: litehtml takes no id of 0.
    std::vector<std::string> labels;
    LabelWidths label_widths;
    MailWords mail_words;
    std::set<const litehtml::element*> redundant;
    std::vector<litehtml::element::ptr> pictured;
    std::set<const litehtml::element*> linked_icons;
    // The words the icons of a table all start their names with.
    std::map<const litehtml::element*, std::string> prefixes;
    // Images before the mail's first words or after its last.
    std::set<const litehtml::element*> logos;
    // The mail's pictures describe more than its text says.
    bool told_in_pictures = false;
    // The pages a picture link names already.
    std::set<std::string> labelled_hrefs;
};
} // namespace cg

#endif
