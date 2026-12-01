use mail_parser::parsers::MessageStream;

/// Decodes RFC 2047 encoded words; undecodable bytes are kept lossily.
/// Folds are unfolded and any other control character becomes a space,
/// so a header always fits one row.
pub fn decode(raw: &[u8]) -> String {
    // mail-parser unfolds a fold but ends the field at any other break: a
    // space after each such break makes it a fold too.
    let mut line = Vec::with_capacity(raw.len() + 2);
    for (at, &byte) in raw.iter().enumerate() {
        line.push(byte);
        if byte == b'\n' && !matches!(raw.get(at + 1), Some(b' ' | b'\t')) {
            line.push(b' ');
        }
    }

    line.extend_from_slice(b"\r\n");
    let field = MessageStream::new(&line).parse_unstructured();
    field
        .as_text()
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The value of the field `name` in the header block `header`, its case
/// ignored, as sent: folds kept.
pub fn field<'a>(header: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let mut rest = header;
    while !rest.is_empty() {
        // A field ends at a line break not followed by a fold.
        let mut end = 0;
        let end = loop {
            match rest[end..].windows(2).position(|pair| pair == b"\r\n") {
                Some(at)
                    if rest
                        .get(end + at + 2)
                        .is_some_and(|b| matches!(b, b' ' | b'\t')) =>
                {
                    end += at + 2;
                }
                Some(at) => break end + at,
                None => break rest.len(),
            }
        };

        let (line, next) = (&rest[..end], rest.get(end + 2..).unwrap_or_default());
        if let Some(colon) = line.iter().position(|&b| b == b':')
            && line[..colon]
                .trim_ascii()
                .eq_ignore_ascii_case(name.as_bytes())
        {
            return Some(&line[colon + 1..]);
        }

        rest = next;
    }

    None
}
