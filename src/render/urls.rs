use std::ops::Range;

const BRACKETS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

/// Each `http` or `https` URL in `text`, in order.
pub fn urls(text: &str) -> impl Iterator<Item = &str> {
    places(text).filter_map(|place| text.get(place))
}

/// Where each URL of `text` is, in bytes.
pub fn places(text: &str) -> impl Iterator<Item = Range<usize>> {
    let ends = |c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '“' | '”' | '«' | '»');
    let mut end = 0;
    text.split_inclusive(ends).filter_map(move |token| {
        let start = end;
        end += token.len();
        let token = token.trim_end_matches(ends);
        let scheme = [token.find("https://"), token.find("http://")];
        let at = scheme.into_iter().flatten().min()?;
        let url = closed(token.get(at..)?);
        Some(start + at..start + at + url.len())
    })
}

/// `url` without the punctuation and the brackets of the sentence around it:
/// a closing bracket stays where the URL opens it.
fn closed(mut url: &str) -> &str {
    loop {
        let trimmed = url.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '’']);
        let count = |bracket: char| trimmed.matches(bracket).count();
        let unopened = BRACKETS
            .iter()
            .find(|&&(open, close)| trimmed.ends_with(close) && count(close) > count(open));
        let Some(&(_, close)) = unopened else {
            return trimmed;
        };

        url = trimmed.strip_suffix(close).unwrap_or(trimmed);
    }
}
