// A litehtml container that lays HTML mail out on the terminal cell grid.
// Every glyph is one cell of 8x16 CSS px, so CSS boxes land on cells; images
// are never fetched. See docs/adr/0006-rendered-view-engine.md.
#include "cell_grid.h"

#include "alignment.h"
#include "badges.h"
#include "borders.h"
#include "buttons.h"
#include "cell_gaps.h"
#include "colour.h"
#include "content_floors.h"
#include "contents.h"
#include "dom.h"
#include "float_gaps.h"
#include "floated_cells.h"
#include "font_sizes.h"
#include "geometry.h"
#include "grid.h"
#include "hidden.h"
#include "icon_bars.h"
#include "image_labels.h"
#include "loosen.h"
#include "picture_boxes.h"
#include "regrouped_cells.h"
#include "row_heights.h"
#include "shared_rules.h"
#include "snap.h"
#include "stacking.h"
#include "superscripts.h"
#include "swatches.h"
#include "text.h"
#include "titles.h"
#include "word_breaks.h"

#include <litehtml.h>

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <vector>

using namespace litehtml;
using namespace cg;

namespace
{
struct Font
{
    bool zero = false, bold = false, italic = false, underline = false, strike = false;
    float size = 0;
};

// The screen width media queries get for a mail's desktop layout.
const float DESKTOP_PX = 1024;
// Mail sets its mobile breakpoint at 600 to 640 px: a wider pane gets the
// desktop layout already.
const float PHONE_PX = 640;
// The bytes of words a desktop layout shows past the phone one to be
// taken for it: a word or two of a menu.
const size_t MORE_GLYPHS = 8;

// The ways a mail is laid out, tried in turn. See
// docs/adr/0006-rendered-view-engine.md.
struct Try
{
    // Again after text spilt past the pane: long words break, fixed widths go.
    bool loose = false;
    // Media queries answered as on a desktop screen, for a layout set for a phone.
    bool desktop = false;
};

void append_glyph(cg_cell& c, const char* g, size_t n)
{
    size_t len = std::strlen(c.glyph);
    if(len + n < sizeof c.glyph)
    {
        std::memcpy(c.glyph + len, g, n);
        c.glyph[len + n] = 0;
    }
}

class grid_container : public document_container, public Grid
{
  public:
    std::vector<Frame> frames;
    // Each image's src, at its id less one: litehtml takes no id of 0.
    std::vector<std::string> sources;
    ImageLabels images;
    // A glyph fell past the last column, where the grid has no cell.
    bool lost_text = false;
    // A side of a box was past the pane, where its words were not.
    bool lost_border = false;
    Try how;
    // The size the mail's body is set in (`body_size`).
    float body = 0;

    grid_container(int cols, Try how) : Grid(cols), how(how) {}

    // Something drawn fell past the pane. Only lost text makes a layout
    // unfit to show; a lost border is still worth a looser try.
    [[nodiscard]] bool spilt() const { return lost_text || lost_border; }

    void split_text(const char* text, const std::function<void(const char*)>& on_word,
                    const std::function<void(const char*)>& on_space) override
    {
        // Long words are parsed in pieces a line may break between.
        if(!how.loose) return document_container::split_text(text, on_word, on_space);
        auto in_pieces = [&on_word](const char* word) {
            for(auto& piece : breakable(word)) on_word(piece.c_str());
        };
        document_container::split_text(text, in_pieces, on_space);
    }

    void wipe()
    {
        drawn.clear();
        frames.clear();
        lost_text = false;
        lost_border = false;
    }

    // The boxes to draw inside. One that clips a single axis reaches as far
    // as the other goes.
    static std::vector<position> clip_boxes(const clipping* chain)
    {
        static constexpr float FAR = 1e9;
        std::vector<position> boxes;
        clipping::apply(chain, [&boxes](const clipping& c) {
            position p = c.pos();
            if(!c.clips_x()) p.x = -FAR, p.width = 2 * FAR;
            if(!c.clips_y()) p.y = -FAR, p.height = 2 * FAR;
            boxes.push_back(p);
        });
        return boxes;
    }

    static bool visible(int row, int col, const std::vector<position>& clips)
    {
        return std::all_of(clips.begin(), clips.end(), [&](const position& p) { return centre_in(row, col, p); });
    }

    // A font under 4px takes no room, which keeps the `font-size:0` trick of
    // MJML and Outlook layouts working. Large text is bold instead of larger.
    uint_ptr create_font(const font_description& d, const document*, font_metrics* fm) override
    {
        auto f = new Font;
        f->zero = float(d.size) < 4.f;
        f->bold = d.weight >= 600 || float(d.size) >= 20.f;
        f->italic = d.style == font_style_italic;
        f->underline = (d.decoration_line & text_decoration_line_underline) != 0;
        f->strike = (d.decoration_line & text_decoration_line_line_through) != 0;
        f->size = float(d.size);
        if(fm)
        {
            float h = f->zero ? 0 : CH;
            fm->font_size = d.size;
            fm->height = h;
            fm->ascent = h * 0.75f;
            fm->descent = h * 0.25f;
            fm->x_height = h * 0.5f;
            fm->ch_width = f->zero ? 0 : CW;
            fm->sub_shift = 0;
            fm->super_shift = 0;
        }
        return reinterpret_cast<uint_ptr>(f);
    }

    void delete_font(uint_ptr f) override { delete reinterpret_cast<Font*>(f); }

    pixel_t text_width(const char* text, uint_ptr font) override
    {
        return reinterpret_cast<Font*>(font)->zero ? 0 : float(cells(text)) * CW;
    }

    // No `ink` leaves the glyph in the terminal's own colour.
    void put(int row, int col, const char* text, std::optional<web_color> ink, uint32_t flags,
             const std::vector<position>& clips, int last = INT32_MAX)
    {
        for(const char* s = text; *s && col <= last;)
        {
            const char* start = s;
            auto [cp, w] = next_cluster(s);
            if(w == 0)
            {
                if(cg_cell* prev = at(row, col - 1); prev && (prev->flags & CG_TEXT))
                    append_glyph(*prev, start, size_t(s - start));
                continue;
            }

            if(w > 1 && col + w > cols)
            {
                lost_text = true;
                col += w;
                continue;
            }

            cg_cell* c = at(row, col);
            if(!c && col >= cols && cp != ' ' && cp != 0xA0) lost_text = true;
            bool blank = cp == ' ' || cp == 0xA0 || cp == 0x2007;
            // A space between two floats is laid over the first one's words.
            bool over_word = blank && c && (c->flags & CG_TEXT) && !is(*c, " ");
            if(c && visible(row, col, clips) && !over_word)
            {
                clear_glyph_across(row, col);
                clear_glyph_across(row, col + w);
                if(cp == 0xA0 || cp == 0x2007) set_glyph(*c, " ", 1);
                else set_glyph(*c, start, size_t(s - start));
                c->fg = ink ? over(c->bg, *ink) : 0;
                c->flags = CG_TEXT | flags;
                for(int t = 1; t < w; t++)
                    if(cg_cell* tail = at(row, col + t))
                    {
                        tail->flags = CG_TEXT | CG_WIDE_TAIL;
                        tail->bg = c->bg;
                    }
            }
            col += w;
        }
    }

    void draw_text(uint_ptr, const char* text, const draw_text_opt& opt) override
    {
        auto f = reinterpret_cast<Font*>(opt.font);
        if(f->zero || opt.color.alpha == 0) return;
        uint32_t flags = (f->bold ? CG_BOLD : 0) | (f->italic ? CG_ITALIC : 0) | (f->underline ? CG_UNDERLINE : 0) |
                         (f->strike ? CG_STRIKE : 0) | size_flags(f->size, body);
        put(first_cell(opt.pos.y, CH), first_cell(opt.pos.x, CW), text, opt.color, flags, clip_boxes(opt.clip));
    }

    [[nodiscard]] pixel_t pt_to_px(float pt) const override { return pt * 96 / 72; }
    [[nodiscard]] pixel_t get_default_font_size() const override { return 16; }
    [[nodiscard]] const char* get_default_font_name() const override { return "monospace"; }

    void draw_list_marker(uint_ptr, const list_marker& m, const clipping* clip) override
    {
        const char* glyph = m.marker_type == list_style_type_circle   ? "◦"
                            : m.marker_type == list_style_type_square ? "▪"
                                                                      : "•";
        int row = int(std::floor((float(m.pos.y) + float(m.pos.height) / 2) / CH));
        put(row, first_cell(m.pos.x, CW), glyph, m.color, 0, clip_boxes(clip));
    }

    // Images are never fetched: each one left shows its label, in the box
    // `ImageLabels` sized for it.
    uint_ptr load_image(const std::string& src, const std::string&, bool) override
    {
        // Only a label's src is looked up; a `data:` one can be megabytes.
        sources.push_back(images.of(src) ? src : std::string());
        return sources.size();
    }

    [[nodiscard]] const std::string* label_of(uint_ptr image) const
    {
        return image >= 1 && image <= sources.size() ? images.of(sources[image - 1]) : nullptr;
    }

    // Only an image sized by a share of its cell takes this width: the cell
    // gets the label's, and where there is room a column between two labels.
    void get_image_size(uint_ptr image, size& sz) override
    {
        const std::string* label = label_of(image);
        float own = label ? float(cells(label->c_str())) : 0;
        if(own <= 0)
        {
            sz = {0, 0};
            return;
        }

        float natural = own + (how.loose ? 0.0f : 1.0f);
        sz.width = natural * CW;
        // As wide as its label, an image of `height: auto` is one row high.
        sz.height = CH * natural / own;
    }

    void draw_image(uint_ptr, const background_layer& layer, uint_ptr image, const clipping* clip) override
    {
        const std::string* label = label_of(image);
        if(!label) return;
        auto [r0, r1, c0, c1] = cells_of(layer.border_box);
        if(r1 < r0 || c1 < c0) return;
        std::string alt = fit(*label, c1 - c0 + 1);
        int len = cells(alt.c_str());
        std::vector<position> clips = clip_boxes(clip);
        clips.push_back(layer.clip_box);
        put((r0 + r1) / 2, std::max(c0, (c0 + c1 + 1 - len) / 2), alt.c_str(), std::nullopt, CG_ALT, clips, c1);
    }

    void draw_solid_fill(uint_ptr, const background_layer& layer, const web_color& color, const clipping* clip) override
    {
        if(color.alpha == 0) return;
        auto [r0, r1, c0, c1] = cells_of(layer.border_box);
        if(layer.is_root)
        {
            c0 = 0;
            c1 = cols - 1;
        }

        // A button or a badge is short and narrow; a section is neither.
        uint32_t panel = layer.is_root || r1 - r0 >= 3 || (c1 - c0 + 1) * 2 >= cols ? CG_BG_PANEL : 0;
        const border_radiuses& radius = layer.border_radius;
        if(rounded(radius.top_left_x, radius.top_left_y) && rounded(radius.bottom_right_x, radius.bottom_right_y))
            panel |= CG_BG_ROUND;
        std::vector<position> clips = clip_boxes(clip);
        clips.push_back(layer.clip_box);
        for(int r = r0; r <= r1; r++)
            for(int c = std::max(c0, 0); c <= std::min(c1, cols - 1); c++)
                if(cg_cell* cell = at(r, c); cell && (layer.is_root || visible(r, c, clips)))
                {
                    uint32_t keep_round = (cell->bg & CG_BG_ROUND) && alike(rgb(color), cell->bg) ? CG_BG_ROUND : 0;
                    cell->bg = over(cell->bg, color) | panel | keep_round;
                }
    }

    // A gradient is filled with its first colour.
    void draw_linear_gradient(uint_ptr hdc, const background_layer& l, const background_layer::linear_gradient& g,
                              const clipping* clip) override
    {
        if(!g.color_points.empty()) draw_solid_fill(hdc, l, g.color_points.front().color, clip);
    }
    void draw_radial_gradient(uint_ptr hdc, const background_layer& l, const background_layer::radial_gradient& g,
                              const clipping* clip) override
    {
        if(!g.color_points.empty()) draw_solid_fill(hdc, l, g.color_points.front().color, clip);
    }
    void draw_conic_gradient(uint_ptr hdc, const background_layer& l, const background_layer::conic_gradient& g,
                             const clipping* clip) override
    {
        if(!g.color_points.empty()) draw_solid_fill(hdc, l, g.color_points.front().color, clip);
    }

    // Borders are drawn after the text, so they can step off a line of text
    // rather than cross it.
    void draw_borders(uint_ptr, const borders& b, const position& pos, bool, const clipping* clip) override
    {
        auto [r0, r1, c0, c1] = cells_of(pos);
        if(r1 < r0) r0 = r1 = int(std::floor(float(pos.y) / CH));
        if(c1 < c0) c0 = c1 = int(std::floor(float(pos.x) / CW));
        frames.push_back({{r0, r1, c0, c1}, b, clip_boxes(clip)});
    }

    // The cells every glyph of the mail's lies within, before any border is
    // drawn.
    [[nodiscard]] Box content_box() const
    {
        Box box{INT32_MAX, -1, INT32_MAX, -1};
        for(int i = 0; i < int(drawn.size()); i++)
            if(!is(drawn[size_t(i)], " "))
            {
                box.r0 = std::min(box.r0, i / cols), box.r1 = std::max(box.r1, i / cols);
                box.c0 = std::min(box.c0, i % cols), box.c1 = std::max(box.c1, i % cols);
            }
        return box;
    }

    void draw_combobox_marker(uint_ptr, const position& pos, const web_color& color, const clipping* clip) override
    {
        put(first_cell(pos.y, CH), first_cell(pos.x, CW), "▾", color, 0, clip_boxes(clip));
    }
    void draw_checkbox_marker(uint_ptr, const position& pos, const web_color& color, const clipping* clip) override
    {
        put(first_cell(pos.y, CH), first_cell(pos.x, CW), "✓", color, 0, clip_boxes(clip));
    }

    void get_viewport(position& vp) const override { vp = position(0, 0, float(cols) * CW, 1000 * CH); }

    void get_media_features(media_features& m) const override
    {
        m.type = media_type_screen;
        m.width = how.desktop ? DESKTOP_PX : float(cols) * CW;
        m.height = 1000 * CH;
        m.device_width = m.width;
        m.device_height = m.height;
        m.color = 8;
        m.monochrome = 0;
        m.color_index = 0;
        m.resolution = 96;
    }

    void transform_text(std::string& text, text_transform tt) override
    {
        if(tt == text_transform_uppercase) transform_case(text, Case::upper);
        else if(tt == text_transform_lowercase) transform_case(text, Case::lower);
        else if(tt == text_transform_capitalize) transform_case(text, Case::capitalize);
    }

    element::ptr create_element(const char*, const string_map&, const document::ptr&) override { return nullptr; }
    void get_language(std::string& l, std::string& c) const override
    {
        l = "en";
        c = "";
    }
    void link(const document::ptr&, const element::ptr&) override {}
    void set_caption(const char*) override {}
    void set_base_url(const char*) override {}
    void on_anchor_click(const char*, const element::ptr&) override {}
    void on_mouse_event(const element::ptr&, mouse_event) override {}
    void set_cursor(const char*) override {}
    void import_css(std::string&, const std::string&, std::string&) override {}
};

// A border is a whole cell, so the box's background stops inside it, and
// HTML-hidden elements take no room.
const char* const user_css = "* { background-clip: padding-box !important; }"
                             "[hidden], template, noscript { display: none !important; }";
} // namespace

struct cg_grid
{
    grid_container container;
    std::vector<std::string> hrefs;

    cg_grid(int cols, Try how) : container(cols, how) {}

    // Calls `f` on each drawn cell of `el`'s leaf boxes: its words, or the
    // box of an image inside it. False when it has none.
    template <class F> bool each_cell(const element::ptr& el, F f)
    {
        std::vector<position> boxes;
        leaf_boxes(el, boxes);
        for(auto& p : boxes)
        {
            auto [r0, r1, c0, c1] = cells_of(p);
            for(int r = r0; r <= r1 && r < container.rows(); r++)
                for(int c = c0; c <= c1; c++)
                    if(cg_cell* cell = container.at(r, c)) f(*cell);
        }

        return !boxes.empty();
    }

    void mark_links(const element::ptr& el)
    {
        if(tag_is(el, "a"))
            if(const char* href = el->get_attr("href"); href && *href)
            {
                auto id = uint32_t(hrefs.size() + 1);
                if(each_cell(el, [id](cg_cell& c) { c.link = id; })) hrefs.emplace_back(href);
                return;
            }
        for(auto& child : el->children()) mark_links(child);
    }

    void mark_code(const element::ptr& el)
    {
        if(el->is_comment() || el->css().get_display() == display_none) return;
        if(tag_is(el, "code") || tag_is(el, "pre") || tag_is(el, "kbd") || tag_is(el, "samp"))
        {
            each_cell(el, [](cg_cell& c) {
                if(c.flags & CG_TEXT) c.flags |= CG_CODE;
            });
            return;
        }

        for(auto& child : el->children()) mark_code(child);
    }
};

namespace
{
// The boxes were built from the styles before a pass changed them.
void lay_out(const document::ptr& doc, float width)
{
    doc->rebuild_render_tree();
    doc->render(width);
}

void draw(const document::ptr& doc, grid_container& container)
{
    float width = float(container.cols) * CW;
    LabelWidths& labels = container.images.widths();
    lay_out(doc, width);
    if(widen_to_content(doc->root_render())) lay_out(doc, width);
    if(labels.let_out_spilt()) lay_out(doc, width);
    bool spilt = labels.shrink_spilt();
    if(left_align_paragraphs(doc->root()) || spilt) lay_out(doc, width);
    container.wipe();
    // Wider than the pane: litehtml skips a box wholly outside the clip, and
    // text there must be drawn to count as lost.
    position clip(0, 0, std::max(width, float(doc->width())), doc->height());
    doc->draw(0, 0, 0, &clip);
    container.lost_border |= apply_borders(container, container.frames, container.content_box());
}

std::unique_ptr<cg_grid> rendered(const char* html, size_t len, int32_t cols, Try how)
{
    bool loose = how.loose;
    auto grid = std::make_unique<cg_grid>(cols, how);
    grid_container& container = grid->container;
    auto doc =
        document::createFromString(estring(std::string(html, len), encoding::utf_8), &container, master_css, user_css);
    if(!doc) return nullptr;
    hide_invisible(doc->root());
    container.images.label(doc->root(), cols);
    drop_icon_bars(doc->root(), container.images.icons());
    std::vector<element::ptr> buttons;
    {
        Contents contents(doc->root());
        fit_picture_boxes(container.images.pictures(), contents);
        fit_backdrops(doc->root(), contents);
        unfill_badges(doc->root(), contents);
        buttons = flatten_buttons(doc->root(), contents);
        unframe_titles(doc->root(), contents);
    }
    // Before the spread sets a list's centred words left: its blocks stay.
    align_blocks(doc->root());
    left_align_spread(doc->root());
    unfloat_cells(doc->root());
    block_regrouped_cells(doc->root());
    // Before the digits are raised: a cell of raised digits keeps no gap.
    // Before the swatches are squared: one is told by the px the mail set.
    gap_cells(doc->root());
    const std::vector<element::ptr> swatches = square_swatches(doc->root());
    gap_floats(doc->root());
    raise_digits(doc->root());
    snap_tree(doc->root());
    share_rules(doc->root());
    // After the snap: a cell under half a row asks for no height.
    rows_as_high_as_cells(doc->root());
    container.body = body_size(doc->root());
    if(loose) loosen(doc->root(), swatches);
    draw(doc, container);
    if(loose && container.spilt() && stack_spilt_tables(doc->root(), float(cols) * CW)) draw(doc, container);
    if(loose && container.spilt() && cut_labels(doc->root())) draw(doc, container);
    shape_buttons(buttons, container);
    grid->mark_links(doc->root());
    grid->mark_code(doc->root());
    keep_small_print(container);
    return grid;
}

// From the first column the mail shows something in to the last.
int columns_shown(const cg_grid& grid)
{
    Box box = grid.container.content_box();
    return box.c1 < box.c0 ? 0 : box.c1 - box.c0 + 1;
}

// A mail's mobile styles fix widths for a phone, `width: 320px`, and in a
// pane just under their breakpoint its words stood in a column under two
// thirds of it.
bool for_a_phone(const cg_grid& grid)
{
    int shown = columns_shown(grid), cols = grid.container.cols;
    return float(cols) * CW <= PHONE_PX && shown > 0 && shown * 3 < cols * 2;
}

// The words a layout shows, sorted; each a run of text cells in a row.
std::vector<std::string> words_shown(const cg_grid& grid)
{
    const grid_container& g = grid.container;
    std::vector<std::string> words;
    std::string word;
    for(size_t i = 0; i < g.drawn.size(); i++)
    {
        const cg_cell& c = g.drawn[i];
        bool letter = (c.flags & CG_TEXT) && c.glyph[0] && !is(c, " ");
        if(letter) word += c.glyph;
        if((!letter || (i + 1) % size_t(g.cols) == 0) && !word.empty()) words.push_back(std::move(word)), word.clear();
    }

    std::sort(words.begin(), words.end());
    return words;
}

// The desktop layout shows every word the phone one does and more:
// words two columns glue together, or one moves, are not the same words.
bool fuller(const cg_grid& wide, const cg_grid& phone)
{
    std::vector<std::string> more = words_shown(wide), less = words_shown(phone);
    if(!std::includes(more.begin(), more.end(), less.begin(), less.end())) return false;
    size_t glyphs = 0;
    for(auto& w : more) glyphs += w.size();
    for(auto& w : less) glyphs -= w.size();
    return glyphs >= MORE_GLYPHS;
}

// A layout as on a desktop screen, loosened when it spills past the pane.
std::unique_ptr<cg_grid> on_a_desktop(const char* html, size_t len, int32_t cols)
{
    auto wide = rendered(html, len, cols, {.desktop = true});
    if(wide && wide->container.spilt()) wide = rendered(html, len, cols, {.loose = true, .desktop = true});
    return wide && !wide->container.lost_text ? std::move(wide) : nullptr;
}

std::unique_ptr<cg_grid> laid_out(const char* html, size_t len, int32_t cols)
{
    auto grid = rendered(html, len, cols, {});
    if(!grid) return nullptr;
    if(grid->container.spilt()) return rendered(html, len, cols, {.loose = true});
    if(float(cols) * CW > PHONE_PX) return grid;
    auto wide = on_a_desktop(html, len, cols);
    if(!wide) return grid;
    // A phone layout hides what the picture beside it says: a step's title,
    // a link of the menu. The desktop one shows it.
    bool wider = for_a_phone(*grid) && columns_shown(*wide) > columns_shown(*grid);
    return wider || fuller(*wide, *grid) ? std::move(wide) : std::move(grid);
}
} // namespace

extern "C" cg_grid* cg_render(const char* html, size_t len, int32_t cols)
{
    try
    {
        return laid_out(html, len, cols).release();
    } catch(...)
    {
        return nullptr;
    }
}

extern "C" void cg_free(cg_grid* grid) { delete grid; }

extern "C" const cg_cell* cg_cells(const cg_grid* grid, size_t* rows)
{
    *rows = size_t(grid->container.rows());
    return grid->container.drawn.data();
}

extern "C" int32_t cg_fits(const cg_grid* grid) { return grid->container.lost_text ? 0 : 1; }

extern "C" const char* cg_href(const cg_grid* grid, uint32_t link)
{
    return link >= 1 && link <= grid->hrefs.size() ? grid->hrefs[link - 1].c_str() : nullptr;
}
