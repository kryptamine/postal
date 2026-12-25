// A litehtml container that lays HTML mail out on the terminal cell grid.
// Every glyph is one cell of 8x16 CSS px, so CSS boxes land on cells; images
// are never fetched. See docs/adr/0006-rendered-view-engine.md.
#include "cell_grid.h"

#include "alignment.h"
#include "badges.h"
#include "borders.h"
#include "button_gaps.h"
#include "buttons.h"
#include "cell_gaps.h"
#include "cell_widths.h"
#include "colour.h"
#include "content_floors.h"
#include "contents.h"
#include "dom.h"
#include "emptied_fluid_columns.h"
#include "even_lines.h"
#include "float_gaps.h"
#include "floated_cells.h"
#include "fluid_rows.h"
#include "font_sizes.h"
#include "form_controls.h"
#include "geometry.h"
#include "grid.h"
#include "hidden.h"
#include "icon_bars.h"
#include "image_labels.h"
#include "loosen.h"
#include "picture_boxes.h"
#include "regrouped_cells.h"
#include "row_borders.h"
#include "row_gaps.h"
#include "row_heights.h"
#include "shared_rules.h"
#include "snap.h"
#include "stacking.h"
#include "superscripts.h"
#include "swatches.h"
#include "text.h"
#include "titles.h"
#include "word_breaks.h"
#include "word_cells.h"
#include "wraps.h"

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

const Box ANYWHERE{INT32_MIN, INT32_MAX, INT32_MIN, INT32_MAX};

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
    ImageLabels images;
    // A glyph fell past the last column, where the grid has no cell.
    bool lost_text = false;
    // A side of a box was past the pane, where its words were not.
    bool lost_border = false;
    Try how;
    // What the choice of a layout asks, before centred lines are evened: they
    // span fewer columns, and may part from the words beside them.
    // `columns_shown`: from the first the mail shows something in to the last.
    int columns_shown = 0;
    std::vector<std::string> words_shown;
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

    // The cells every box of the chain leaves to draw in.
    static Box clip_box(const clipping* chain)
    {
        Box box = ANYWHERE;
        clipping::apply(chain, [&box](const clipping& c) {
            Box one = cells_of(c.pos());
            if(!c.clips_x()) one.c0 = ANYWHERE.c0, one.c1 = ANYWHERE.c1;
            if(!c.clips_y()) one.r0 = ANYWHERE.r0, one.r1 = ANYWHERE.r1;
            box = box.within(one);
        });
        return box;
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
    void put(int row, int col, const char* text, std::optional<web_color> ink, uint32_t flags, const Box& clip,
             int last = INT32_MAX)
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
            if(c && clip.holds(row, col) && !over_word)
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
        put(first_cell(opt.pos.y, CH), first_cell(opt.pos.x, CW), text, opt.color, flags, clip_box(opt.clip));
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
        put(row, first_cell(m.pos.x, CW), glyph, m.color, 0, clip_box(clip));
    }

    // Images are never fetched: each one left shows its label, in the box
    // `ImageLabels` sized for it.
    uint_ptr load_image(const std::string&, const std::string&, bool) override { return 0; }

    // Only an image sized by a share of its cell takes this width: the cell
    // gets the label's, and where there is room a column between two labels.
    void get_image_size(uint_ptr image, size& sz) override
    {
        const std::string* label = images.of(image);
        float own = label ? float(cells(label->c_str())) : 0;
        if(own <= 0)
        {
            sz = {0, 0};
            return;
        }

        float natural = own + (how.loose ? 0.0f : 1.0f);
        sz.width = natural * CW;
        // litehtml scales the height with the width: cut to its label's own
        // columns the image must still be a whole row, or its row goes.
        // `render_image.cpp` takes the width by itself, so this is no wider.
        sz.height = CH * natural / own;
    }

    void draw_image(uint_ptr, const background_layer& layer, uint_ptr image, const clipping* clip) override
    {
        const std::string* label = images.of(image);
        if(!label) return;
        auto [r0, r1, c0, c1] = cells_of(layer.border_box);
        if(r1 < r0 || c1 < c0) return;
        std::string alt = fit(*label, c1 - c0 + 1);
        int len = cells(alt.c_str());
        Box inside = clip_box(clip).within(cells_of(layer.clip_box));
        put((r0 + r1) / 2, std::max(c0, (c0 + c1 + 1 - len) / 2), alt.c_str(), std::nullopt, CG_ALT, inside, c1);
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
        Box fill{r0, r1, std::max(c0, 0), std::min(c1, cols - 1)};
        if(!layer.is_root) fill = fill.within(clip_box(clip)).within(cells_of(layer.clip_box));
        for(int r = fill.r0; r <= fill.r1; r++)
            for(int c = fill.c0; c <= fill.c1; c++)
                if(cg_cell* cell = at(r, c))
                {
                    uint32_t keep_round = (cell->bg & CG_BG_ROUND) && alike(rgb(color), cell->bg) ? CG_BG_ROUND : 0;
                    uint32_t under = cell->bg & 0x01FFFFFFu, own = over(cell->bg, color);
                    // In the colour already under it a small box is no control.
                    uint32_t keep_panel = under == own ? cell->bg & CG_BG_PANEL : 0;
                    cell->bg = own | panel | keep_round | keep_panel;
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
        frames.push_back({{r0, r1, c0, c1}, b, clip_box(clip)});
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

    // On the row of the control's words, which the marker is centred on.
    void put_marker(const char* glyph, const position& pos, const web_color& color, const clipping* clip)
    {
        float top = float(pos.y) + (float(pos.height) - CH) / 2;
        put(first_cell(top, CH), first_cell(pos.x, CW), glyph, color, 0, clip_box(clip));
    }

    void draw_combobox_marker(uint_ptr, const position& pos, const web_color& color, const clipping* clip) override
    {
        put_marker("▾", pos, color, clip);
    }
    void draw_checkbox_marker(uint_ptr, const position& pos, const web_color& color, const clipping* clip) override
    {
        put_marker("✓", pos, color, clip);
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

    // A box of text to write in is as high as its words: litehtml's control
    // scrolls to the last of them, and `rows` leaves blank rows.
    element::ptr create_element(const char* tag, const string_map&, const document::ptr& doc) override
    {
        return std::strcmp(tag, "textarea") == 0 ? std::make_shared<html_tag>(doc) : nullptr;
    }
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

// Blocks in a browser that litehtml's sheet leaves inline. Added to that sheet:
// `user_css` would win over a mail's own `display: none`.
const char* const block_css = "address, main, details, summary, dialog, search { display: block; }";

// A border is a whole cell, so the box's background stops inside it, and
// HTML-hidden elements take no room.
const char* const user_css = "* { background-clip: padding-box !important; }"
                             "[hidden], template, noscript { display: none !important; }"
                             "textarea { white-space: pre-wrap; }";
} // namespace

struct cg_grid
{
    grid_container container;
    std::vector<std::string> hrefs;

    cg_grid(int cols, Try how) : container(cols, how) {}

    void mark_links(const element::ptr& el)
    {
        if(tag_is(el, "a"))
            if(const char* href = el->get_attr("href"); href && *href)
            {
                auto id = uint32_t(hrefs.size() + 1);
                if(each_cell(container, el, [id](cg_cell& c) { c.link = id; })) hrefs.emplace_back(href);
                return;
            }
        for(auto& child : el->children()) mark_links(child);
    }

    void mark_code(const element::ptr& el)
    {
        if(el->is_comment() || el->css().get_display() == display_none) return;
        if(tag_is(el, "code") || tag_is(el, "pre") || tag_is(el, "kbd") || tag_is(el, "samp"))
        {
            each_cell(container, el, [](cg_cell& c) {
                if(c.flags & CG_TEXT) c.flags |= CG_CODE;
            });
            return;
        }

        for(auto& child : el->children()) mark_code(child);
    }
};

namespace
{
// Returns the widths it began with, which give the same columns again.
CellWidths lay_out(const document::ptr& doc, float width)
{
    CellWidths asked(doc->root());
    // The boxes were built from the styles before a pass changed them.
    doc->rebuild_render_tree();
    doc->render(width);
    return asked;
}

void paint(const document::ptr& doc, grid_container& container)
{
    float width = float(container.cols) * CW;
    container.wipe();
    // Wider than the pane: litehtml skips a box wholly outside the clip, and
    // text there must be drawn to count as lost.
    position clip(0, 0, std::max(width, float(doc->width())), doc->height());
    doc->draw(0, 0, 0, &clip);
    container.lost_border |= apply_borders(container, container.frames, container.content_box());
}

// Returns the widths its last layout began with.
CellWidths draw(const document::ptr& doc, grid_container& container, const std::vector<Button>& buttons)
{
    float width = float(container.cols) * CW;
    LabelWidths& labels = container.images.widths();
    CellWidths asked = lay_out(doc, width);
    if(widen_to_content(doc->root_render())) asked = lay_out(doc, width);
    if(labels.let_out_spilt()) asked = lay_out(doc, width);
    bool spilt = labels.shrink_spilt();
    if(left_align_paragraphs(doc->root()) || spilt) asked = lay_out(doc, width);
    if(settle_row_gaps(doc->root())) asked = lay_out(doc, width);
    if(part_buttons(doc->root(), buttons)) asked = lay_out(doc, width);
    paint(doc, container);
    return asked;
}

void even_out(const document::ptr& doc, grid_container& container, const CellWidths& asked)
{
    const std::vector<Evened> evened = even_lines(doc->root());
    if(evened.empty()) return;
    const float width = float(container.cols) * CW;
    asked.restore();
    lay_out(doc, width);
    if(restore_grown(evened))
    {
        asked.restore();
        lay_out(doc, width);
    }

    paint(doc, container);
}

// The words a layout shows, sorted; each a run of text cells in a row.
std::vector<std::string> words_shown(const Grid& grid)
{
    std::vector<std::string> words;
    std::string word;
    for(size_t i = 0; i < grid.drawn.size(); i++)
    {
        const cg_cell& c = grid.drawn[i];
        bool letter = (c.flags & CG_TEXT) && c.glyph[0] && !is(c, " ");
        if(letter) word += c.glyph;
        if((!letter || (i + 1) % size_t(grid.cols) == 0) && !word.empty())
            words.push_back(std::move(word)), word.clear();
    }

    std::sort(words.begin(), words.end());
    return words;
}

std::unique_ptr<cg_grid> rendered(const char* html, size_t len, int32_t cols, Try how)
{
    bool loose = how.loose;
    auto grid = std::make_unique<cg_grid>(cols, how);
    grid_container& container = grid->container;
    auto doc = document::createFromString(estring(std::string(html, len), encoding::utf_8), &container,
                                          std::string(master_css) + block_css, user_css);
    if(!doc) return nullptr;
    hide_invisible(doc->root());
    container.images.label(doc->root(), cols);
    drop_icon_bars(doc->root(), container.images.icons());
    const auto pane = float(cols) * CW;
    std::vector<Button> buttons;
    {
        Contents contents(doc->root());
        // First: the boxes of a gone picture hide the column round it.
        give_up_fluid_columns(doc->root(), container.images.pictures(), contents, pane);
        fit_picture_boxes(container.images.pictures(), contents);
        fit_backdrops(doc->root(), contents);
        left_align_lone(doc->root(), contents);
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
    limit_controls(doc->root());
    std::optional<FluidRows> columns;
    // Not in a mail that spilt: a column holds no word longer than itself.
    if(!loose) columns.emplace(doc->root(), pane);
    borders_to_cells(doc->root());
    snap_tree(doc->root());
    if(columns) columns->fit_in_cells(doc->root(), pane);
    share_rules(doc->root());
    // After the snap: a cell under half a row asks for no height.
    rows_as_high_as_cells(doc->root());
    container.body = body_size(doc->root());
    if(loose) loosen(doc->root(), swatches);
    CellWidths asked = draw(doc, container, buttons);
    if(loose && container.spilt() && stack_spilt_tables(doc->root(), float(cols) * CW))
        asked = draw(doc, container, buttons);
    if(loose && container.spilt() && cut_labels(doc->root())) asked = draw(doc, container, buttons);
    const Box shown = container.content_box();
    container.columns_shown = std::max(shown.c1 - shown.c0 + 1, 0);
    container.words_shown = words_shown(container);
    even_out(doc, container, asked);
    shape_buttons(buttons, container);
    grid->mark_links(doc->root());
    grid->mark_code(doc->root());
    mark_wraps(doc->root(), container);
    mark_headings(doc->root(), container);
    keep_small_print(container);
    return grid;
}

// A mail's mobile styles fix widths for a phone, `width: 320px`, and in a
// pane just under their breakpoint its words stood in a column under two
// thirds of it.
bool for_a_phone(const cg_grid& grid)
{
    int shown = grid.container.columns_shown, cols = grid.container.cols;
    return float(cols) * CW <= PHONE_PX && shown > 0 && shown * 3 < cols * 2;
}

// The desktop layout shows every word the phone one does and more:
// words two columns glue together, or one moves, are not the same words.
bool fuller(const cg_grid& wide, const cg_grid& phone)
{
    const std::vector<std::string>&more = wide.container.words_shown, &less = phone.container.words_shown;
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
    bool wider = for_a_phone(*grid) && wide->container.columns_shown > grid->container.columns_shown;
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
