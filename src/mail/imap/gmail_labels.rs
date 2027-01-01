use async_imap::imap_proto::AttributeValue;

use super::quoted::unescaped;
use crate::domain::{folder_name::FolderName, label_folder::LabelFolder, labels::Labels};

/// The Labels of a Message fetched from `folder`, whose own Label
/// `X-GM-LABELS` leaves out; none when the server did not send the item.
pub fn read(attributes: &[AttributeValue<'_>], folder: &FolderName) -> Labels {
    let mut labels = Labels::default();
    let listed = attributes.iter().find_map(|a| match a {
        AttributeValue::GmailLabels(listed) => Some(listed),
        _ => None,
    });
    let Some(listed) = listed else {
        return labels;
    };

    // Gmail's own start with a backslash, as `\Inbox`.
    let listed = listed.iter().filter(|name| !name.starts_with('\\'));
    let named = listed.map(|name| FolderName::from(&*unescaped(name)));
    for label in named.chain([folder.clone()]).filter_map(LabelFolder::of) {
        labels.add(label.name());
    }

    labels
}
