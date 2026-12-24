use mail_parser::Message;

/// The last field `name` of `message` as sent: folds and encoded words kept.
pub fn raw_header<'a>(message: &'a Message<'_>, name: &str) -> Option<&'a str> {
    let field = message.headers().get(name)?;
    Some(str::from_utf8(field.raw_value()).unwrap())
}
