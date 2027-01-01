use crate::domain::label_folder::{self, LabelFolder};

/// How many colours Labels are told apart by.
pub const COUNT: usize = 12;

/// The colours of one Account's Labels, each a place in the palette, by
/// top-level name.
#[derive(Default)]
pub struct LabelHues(Vec<(String, usize)>);

impl LabelHues {
    /// `None` for one the server has not listed: new to Postal, or hidden
    /// from IMAP in Gmail's settings.
    pub fn given(&self, label: &str) -> Option<usize> {
        let family = label_folder::family(label);
        let mut given = self.0.iter();
        let (_, hue) = given.find(|(name, _)| label_folder::same_but_case(name, family))?;
        Some(*hue)
    }

    /// Gives the top-level name of `label` the least used colour; `None` when
    /// it has one already.
    pub fn give<'a>(&mut self, label: &'a str) -> Option<(&'a str, usize)> {
        if self.given(label).is_some() {
            return None;
        }

        let (family, hue) = (label_folder::family(label), self.least_used());
        self.0.push((family.to_owned(), hue));
        Some((family, hue))
    }

    pub fn take_gone(&mut self, labels: &[LabelFolder]) -> Vec<String> {
        let gone = self.0.extract_if(.., |(name, _)| {
            let mut families = labels.iter().map(|l| label_folder::family(l.name()));
            !families.any(|family| label_folder::same_but_case(name, family))
        });
        gone.map(|(name, _)| name).collect()
    }

    /// The first of them, as the palette starts with the colours furthest apart.
    fn least_used(&self) -> usize {
        let used = |hue: &usize| self.0.iter().filter(|(_, given)| given == hue).count();
        (0..COUNT).min_by_key(used).unwrap_or_default()
    }
}

impl FromIterator<(String, usize)> for LabelHues {
    fn from_iter<I: IntoIterator<Item = (String, usize)>>(given: I) -> Self {
        Self(given.into_iter().collect())
    }
}
