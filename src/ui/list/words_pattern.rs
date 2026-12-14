use nucleo_matcher::{
    Matcher, Utf32String,
    pattern::{AtomKind, CaseMatching, Normalization, Pattern},
};

/// The Query's ranked `words` as nucleo matches them.
pub fn pattern(words: &str, case: CaseMatching) -> Pattern {
    // `Pattern::new` takes no fzf syntax; `parse` and `reparse` would.
    Pattern::new(words, case, Normalization::Smart, AtomKind::Fuzzy)
}

/// Whether `pattern` matches `haystack`; a pattern of no words matches all.
pub fn scores(pattern: &Pattern, haystack: &Utf32String, matcher: &mut Matcher) -> bool {
    pattern.atoms.is_empty() || pattern.score(haystack.slice(..), matcher).is_some()
}
