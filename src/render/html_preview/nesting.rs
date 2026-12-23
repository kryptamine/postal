use std::rc::Rc;

use html2text::{Handle, RcDom};
use html5ever::interface::TreeSink;

use super::dom;

/// The levels of a DOM kept, as in Blink: what walks a tree calls itself
/// once a level, and a mail nested by the thousand ran it out of stack.
const DEEPEST: usize = 512;

/// Leaves of what nests too deep in `dom` only its words.
pub fn flatten(dom: &RcDom) {
    for node in overfull(dom) {
        let words = dom::text(&node);
        for child in dom::children(&node) {
            dom.remove_from_parent(&child);
        }

        dom::append_text(dom, &node, &words);
    }
}

/// The elements on the deepest level kept that hold elements of their own.
fn overfull(dom: &RcDom) -> Vec<Handle> {
    let mut level = vec![Rc::clone(&dom.document)];
    for _ in 0..DEEPEST {
        level = level.iter().flat_map(dom::children).collect();
    }

    level.retain(|node| dom::children(node).iter().any(|c| dom::name(c).is_some()));
    level
}
