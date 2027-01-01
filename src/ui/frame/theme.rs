use ratatui::style::{Color, Modifier, Style};

use crate::{
    account::config::AvatarChoice,
    domain::label_hues::LabelHues,
    domain::message::Message,
    domain::per_account::{AccountId, PerAccount},
    render::icons::Icons,
    render::mail_colours::MailColours,
    render::mail_look::MailLook,
    render::marks::Marks,
    render::paint::Paint,
    render::rgb::Rgb,
    ui::frame::hues,
};

/// How much of its hue an avatar's tile takes over the terminal's background:
/// enough to tell senders apart, little enough to sit behind the text.
const AVATAR_TINT: f32 = 0.28;
/// More than an avatar's: a Label is known by its colour before its name.
const LABEL_TINT: f32 = 0.45;

/// The terminal's own palette: named ANSI colours and modifiers, no explicit
/// background, with the glyphs, the avatars and the colours the Accounts'
/// Labels were given. Muted text is `DIM`, since bright black vanishes in Solarized.
pub struct Theme {
    pub unread: Style,
    /// The Unread marker on a card.
    pub marker: Style,
    pub sender: Style,
    pub date: Style,
    pub subject: Style,
    /// A header label in the Preview: `From`, `Subject`, `Date`.
    pub field: Style,
    pub muted: Style,
    pub selected: Style,
    pub border: Style,
    /// The row selected in a popup list, and the Settings tab shown.
    pub chosen: Style,
    pub title: Style,
    /// A key on the hint line and in the `?` popup.
    pub key: Style,
    /// A hint mode label, apart from the blue links and selection.
    pub label: Style,
    pub warning: Style,
    pub error: Style,
    /// The characters a Query matched on a card; underlined under `NO_COLOR`.
    pub matched: Style,
    /// Over the text of a mail in a Highlight, whatever its colours.
    pub highlight: Style,
    strong: Style,
    emphasis: Style,
    pub link: Style,
    code: Style,
    underline: Style,
    strike: Style,
    /// Whether the rendered View keeps the mail's colours.
    coloured: bool,
    /// Mail colours moved onto this terminal's background.
    pub mail: MailColours,
    pub icons: Icons,
    pub avatars: AvatarChoice,
    /// As the Cache keeps them; of no Account until a session reads them.
    pub label_hues: PerAccount<LabelHues>,
}

impl Theme {
    /// A non-empty `NO_COLOR` drops every colour and keeps the modifiers,
    /// so the selection and Unread rows stay visible.
    pub fn from_env(background: Rgb, icons: Icons, avatars: AvatarChoice) -> Self {
        let coloured = std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
        let fg = |color| {
            if coloured {
                Style::new().fg(color)
            } else {
                Style::new()
            }
        };

        let bold = Style::new().add_modifier(Modifier::BOLD);
        let dim = Style::new().add_modifier(Modifier::DIM);
        Self {
            unread: bold,
            marker: fg(Color::Yellow),
            sender: fg(Color::Magenta),
            date: fg(Color::Cyan),
            subject: bold,
            field: fg(Color::Blue),
            muted: dim,
            selected: fg(Color::Blue).add_modifier(Modifier::REVERSED),
            border: dim,
            chosen: fg(Color::Yellow).add_modifier(Modifier::REVERSED | Modifier::BOLD),
            title: fg(Color::Blue).add_modifier(Modifier::BOLD),
            key: fg(Color::Yellow).add_modifier(Modifier::BOLD),
            label: fg(Color::Yellow).add_modifier(Modifier::REVERSED | Modifier::BOLD),
            warning: fg(Color::Yellow),
            error: fg(Color::Red),
            matched: if coloured {
                bold.fg(Color::Green)
            } else {
                bold.add_modifier(Modifier::UNDERLINED)
            },
            highlight: Style::new().add_modifier(Modifier::REVERSED),
            strong: bold,
            emphasis: Style::new().add_modifier(Modifier::ITALIC),
            link: fg(Color::Blue).add_modifier(Modifier::UNDERLINED),
            code: fg(Color::Yellow),
            underline: Style::new().add_modifier(Modifier::UNDERLINED),
            strike: Style::new().add_modifier(Modifier::CROSSED_OUT),
            coloured,
            mail: MailColours::new(background),
            icons,
            avatars,
            label_hues: PerAccount::default(),
        }
    }

    pub const fn mail_look(&self) -> MailLook {
        MailLook {
            colours: self.mail,
            icons: self.icons,
        }
    }

    /// An avatar's half blocks and initials in `hue`, on a card `selected`
    /// or not. Under `NO_COLOR` the tile is the card's text colour: the
    /// initials reverse the card, the half blocks keep it.
    pub fn avatar(&self, hue: Rgb, selected: bool) -> (Style, Style) {
        self.tile(hue, AVATAR_TINT, selected)
    }

    fn tile(&self, hue: Rgb, tint: f32, selected: bool) -> (Style, Style) {
        let face = Style::new().add_modifier(Modifier::BOLD);
        if !self.coloured {
            let face = if selected {
                face.remove_modifier(Modifier::REVERSED)
            } else {
                face.add_modifier(Modifier::REVERSED)
            };

            return (Style::new(), face);
        }

        let rgb = |Rgb { r, g, b }| Color::Rgb(r, g, b);
        let (tile, ink) = self.mail.tile(hue, tint);
        // The selection is a reversed named colour; the edges' blank half sits on it.
        let ground = if selected { self.selected.fg } else { None };
        let edge = Style::new()
            .fg(rgb(tile))
            .bg(ground.unwrap_or(Color::Reset));
        let face = face.fg(rgb(ink)).bg(rgb(tile));
        let own = |style: Style| style.remove_modifier(Modifier::REVERSED);
        (own(edge), own(face))
    }

    /// The `label` of `account`, on a card `selected` or not, as an
    /// avatar's initials. Grey until it is given a colour, never one to change.
    pub fn chip(&self, (account, label): (AccountId, &str), selected: bool) -> Style {
        let given = self.label_hues[account].given(label);
        let hue = given.map_or(hues::GREY, hues::label);
        self.tile(hue, LABEL_TINT, selected).1
    }

    pub const fn sender_of(&self, message: &Message) -> Style {
        if message.from_me {
            self.muted
        } else {
            self.sender
        }
    }

    /// The style of Preview text with `marks`; an image's alt text is muted.
    pub fn marked(&self, marks: Marks) -> Style {
        [
            (Marks::STRONG, self.strong),
            (Marks::EMPHASIS, self.emphasis),
            (Marks::LINK, self.link),
            (Marks::CODE, self.code),
            (Marks::ALT, self.muted),
            (Marks::UNDERLINE, self.underline),
            (Marks::BORDER, self.border),
            (Marks::MUTED, self.muted),
            (Marks::LABEL, self.field),
            (Marks::HEADING, self.title),
            (Marks::STRIKE, self.strike),
        ]
        .into_iter()
        .filter(|&(mark, _)| marks.has(mark))
        .fold(Style::new(), |style, (_, patch)| style.patch(patch))
    }

    /// `marked`, in the mail's colours too unless `NO_COLOR` is set.
    pub fn painted(&self, marks: Marks, paint: Paint) -> Style {
        let style = self.marked(marks);
        if !self.coloured {
            return style;
        }

        let rgb = |Rgb { r, g, b }| Color::Rgb(r, g, b);
        let style = paint.fg.map_or(style, |fg| style.fg(rgb(fg)));
        paint.bg.map_or(style, |bg| style.bg(rgb(bg)))
    }
}
