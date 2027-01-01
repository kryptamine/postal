use crate::domain::{
    folder_name::{FolderName, INBOX},
    modified_utf7,
};

/// Under which Gmail lists its own Folders, by the language of the Account.
const OWN: [&str; 2] = ["[Gmail]", "[Google Mail]"];

/// The Folder of a Label on Gmail, which the server names as the Label.
#[derive(Clone, PartialEq, Eq)]
pub struct LabelFolder {
    folder: FolderName,
    name: String,
}

impl LabelFolder {
    /// `None` for Gmail's own Folders, which are no Labels.
    pub fn of(folder: FolderName) -> Option<Self> {
        let listed = folder.as_str();
        let root = family(listed);
        if listed.eq_ignore_ascii_case(INBOX) || OWN.contains(&root) {
            return None;
        }

        let name = modified_utf7::decode(listed).replace(char::is_control, " ");
        Some(Self { folder, name })
    }

    /// The Label to make of a typed `name`; `None` when it cannot be one.
    pub fn typed(name: &str) -> Option<Self> {
        let name = name.trim();
        // `\Inbox` stands for Gmail's own Label, and a part left empty is
        // a sub-label still being typed.
        if name.starts_with('\\')
            || name.contains(char::is_control)
            || name.split('/').any(|part| part.trim().is_empty())
        {
            return None;
        }

        Self::of(modified_utf7::encode(name).into())
    }

    pub fn same_but_case(&self, other: &Self) -> bool {
        same_but_case(&self.name, &other.name)
    }

    pub const fn folder(&self) -> &FolderName {
        &self.folder
    }

    /// The Label as people read it, a control character a space.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Whether the Label `name` is `wanted`, named in full in any case, or a
/// sub-label of it.
pub fn is_under(name: &str, wanted: &str) -> bool {
    // `Payments/` is on its way to a sub-label.
    let wanted = wanted.trim_end_matches('/').to_lowercase();
    let lower = name.to_lowercase();
    let rest = lower.strip_prefix(&wanted);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The top-level name of the Label `name`.
pub fn family(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

/// Without allocating, as every frame asks it.
pub fn same_but_case(a: &str, b: &str) -> bool {
    let lower = |name| str::chars(name).flat_map(char::to_lowercase);
    lower(a).eq(lower(b))
}
