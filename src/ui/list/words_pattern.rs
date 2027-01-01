use nucleo_matcher::{
    Matcher, Utf32String,
    pattern::{Atom, AtomKind, CaseMatching, Normalization, Pattern},
};

/// The Query's ranked `words` as nucleo matches them.
pub fn pattern(words: &str, case: CaseMatching) -> Pattern {
    // `Pattern::new` takes `\` for an escape, and doubles it in a word that
    // is not ASCII, which then misses its own name.
    let words = words.split(' ').filter(|word| !word.is_empty());
    let atoms = words.map(|w| Atom::new(w, case, Normalization::Smart, AtomKind::Fuzzy, false));
    let mut pattern = Pattern::default();
    pattern.atoms = atoms.collect();
    pattern
}

/// Whether `pattern` matches `haystack`; a pattern of no words matches all.
pub fn scores(pattern: &Pattern, haystack: &Utf32String, matcher: &mut Matcher) -> bool {
    pattern.atoms.is_empty() || pattern.score(haystack.slice(..), matcher).is_some()
}
