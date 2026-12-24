use ratatui::{Frame, Terminal, layout::Rect};
use tokio::time::Instant;
use unicode_width::UnicodeWidthStr;

use crate::{
    compose::accounts::Accounts,
    ui::error::Error,
    ui::frame::hint_line::{HintLine, Hints},
    ui::frame::layout,
    ui::frame::theme::Theme,
    ui::highlight::paint::paint,
    ui::list::completion_menu::CompletionMenu,
    ui::list::inbox_view::InboxView,
    ui::list::message_list::MessageList,
    ui::list::search::Search,
    ui::popup::help_popup::HelpPopup,
    ui::popup::layer::Layer,
    ui::preview::attachment_hints::AttachmentHints,
    ui::preview::link_hints::LinkHints,
    ui::preview::preview_pane::PreviewPane,
    ui::preview::previews::Previews,
    ui::preview::thread_pane::ThreadPane,
    ui::scene::Scene,
    ui::state::mode::Mode,
    ui::state::screen::Screen,
    ui::state::ui::Ui,
    ui::terminal::terminal_backend::TerminalBackend,
};

pub fn draw(
    terminal: &mut Terminal<TerminalBackend>,
    theme: &Theme,
    accounts: Accounts,
    ui: &mut Ui,
    previews: &Previews,
) -> Result<(), Error> {
    let Ui { view, screen } = ui;
    terminal
        .draw(|frame| {
            let panes = layout::split(frame.area(), screen.showing.mode());
            if let Some(list) = panes.list {
                frame.render_stateful_widget(MessageList { theme }, list, view);
            }

            if let (Some(pane), Some(reading)) = (panes.preview, screen.showing.reading_mut()) {
                let widget = ThreadPane {
                    theme,
                    view,
                    previews,
                    hints: screen.over.get::<LinkHints>(),
                    attachment_hints: screen.over.get::<AttachmentHints>(),
                };

                frame.render_stateful_widget(widget, pane, reading);
            } else if let Some(pane) = panes.preview {
                let body = previews.selected(view, layout::text_area(pane).width);
                let widget = PreviewPane {
                    theme,
                    body,
                    hints: screen.over.get::<LinkHints>(),
                    attachment_hints: screen.over.get::<AttachmentHints>(),
                };

                frame.render_stateful_widget(widget, pane, view);
            }

            for layer in screen.over.layers() {
                layer.draw(frame, theme, accounts, panes.body);
            }

            let scene = Scene {
                theme,
                accounts,
                view,
                screen,
                previews,
                panes: &panes,
            };

            paint(frame.buffer_mut(), &scene);
            let keys = screen.keys();
            let hint_line = hint_line(theme, accounts, view, screen, keys);
            let mut cursor = None;
            frame.render_stateful_widget(hint_line, panes.hint, &mut cursor);
            if let Some(cursor) = cursor {
                frame.set_cursor_position(cursor);
            }

            if let Some(menu) = menu(theme, view, keys, panes.hint) {
                frame.render_widget(menu, frame.area());
            }

            help(frame, theme, panes.body, screen);
        })
        .map_err(Error::Terminal)?;
    Ok(())
}

fn hint_line<'a>(
    theme: &'a Theme,
    accounts: Accounts<'a>,
    view: &'a InboxView,
    screen: &'a Screen,
    keys: Mode,
) -> HintLine<'a> {
    let (status, account) = screen.status();
    let now = Instant::now();
    HintLine {
        theme,
        toast: screen.toast.as_ref(),
        status,
        account: account.map(|account| accounts.email(account).as_str()),
        fresh: screen.fresh(now),
        outbox: screen.outbox(),
        hints: hints(screen, keys),
        query: view
            .search()
            .map(Search::query)
            .filter(|_| !matches!(keys, Mode::Draft | Mode::LocalDrafts | Mode::Queued)),
        parsed: view.search().map(Search::parsed),
        capped: view.search().is_some_and(Search::capped),
        indexing: screen.index_progress(),
        picks: if keys == Mode::List {
            view.count_picked()
        } else {
            0
        },
        now,
    }
}

/// The hint line's keys: none under `?`, whose popup names its own, else
/// those of the layer on top or of the mode.
fn hints(screen: &Screen, keys: Mode) -> Hints {
    if screen.help.is_some() {
        return Hints::Fixed(&[]);
    }

    screen
        .over
        .top()
        .and_then(Layer::hints)
        .map_or(Hints::Keys(keys), Hints::Fixed)
}

/// The Search's suggestions over the hint line `hint`, from the word they
/// complete, while `keys` type the Query.
pub fn menu<'a>(
    theme: &'a Theme,
    view: &'a InboxView,
    keys: Mode,
    hint: Rect,
) -> Option<CompletionMenu<'a>> {
    let search = view.search().filter(|_| keys.typing())?;
    let completion = search.completion();
    let typed = search.query().get(..completion.at()).unwrap_or_default();
    let typed = u16::try_from(typed.width()).unwrap_or(u16::MAX);
    Some(CompletionMenu {
        theme,
        completion,
        // The hint line's margin and the `/` before the Query.
        x: hint.x.saturating_add(2).saturating_add(typed),
        above: hint.y,
    })
}

/// The `?` popup in `body`, over any layer.
fn help(frame: &mut Frame, theme: &Theme, body: Rect, screen: &mut Screen) {
    let (mode, signed_out) = (screen.keys(), screen.to_sign_in().is_some());
    if let Some(help) = &mut screen.help {
        let popup = HelpPopup {
            theme,
            mode,
            signed_out,
        };

        frame.render_stateful_widget(popup, body, help);
        if let Some(cursor) = help.cursor {
            frame.set_cursor_position(cursor);
        }
    }
}
