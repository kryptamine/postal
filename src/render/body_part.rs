use std::borrow::Cow;

use mail_parser::{Message, MessagePart, PartKind};

/// The `text/plain` part `message` opens with; `None` when its text body
/// is HTML or media.
pub fn text<'a>(message: &'a Message<'_>) -> Option<Cow<'a, str>> {
    let part = own(message.text_body().next()?, "plain");
    matches!(part.kind(), PartKind::Text).then(|| part.text())?
}

/// The HTML part of `message`; `None` when text stands in for it.
pub fn html<'a>(message: &'a Message<'_>) -> Option<Cow<'a, str>> {
    let part = own(message.html_body().next()?, "html");
    matches!(part.kind(), PartKind::Html).then(|| part.text())?
}

/// `part`, or the `text/<subtype>` one it stands in for: mail-parser takes a
/// named part of a `multipart/alternative` for an attachment, as RFC 8621 says.
fn own<'a>(part: MessagePart<'a>, subtype: &str) -> MessagePart<'a> {
    part.parent()
        .filter(|parent| parent.is_content_type("multipart", "alternative"))
        .and_then(|parent| {
            let mut parts = parent.children();
            parts.find(|part| part.is_content_type("text", subtype))
        })
        .unwrap_or(part)
}
