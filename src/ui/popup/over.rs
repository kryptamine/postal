use std::mem;

use crate::{
    ui::list::inbox_view::InboxView, ui::popup::layer::Layer, ui::popup::layer_kind::Kind,
    ui::state::showing::Showing,
};

/// What is open over the panes, the top last: at most one layer of each
/// kind, stacked by `Layer::rank` whatever order they opened in.
#[derive(Default)]
pub struct Over(Vec<Layer>);

impl Over {
    /// Opens `layer` in its place, in place of one of its kind.
    pub fn open(&mut self, layer: impl Into<Layer>) {
        let layer = layer.into();
        self.0
            .retain(|open| mem::discriminant(open) != mem::discriminant(&layer));
        let at = self.0.partition_point(|open| open.rank() < layer.rank());
        self.0.insert(at, layer);
    }

    /// The open layers, the bottom first.
    pub fn layers(&mut self) -> impl Iterator<Item = &mut Layer> {
        self.0.iter_mut()
    }

    /// The layer taking the keys; `None` leaves them to the panes.
    pub fn top(&self) -> Option<&Layer> {
        self.0.last()
    }

    /// The top layer that is no popup.
    pub fn under_popups(&self) -> Option<&Layer> {
        self.0.iter().rfind(|layer| !layer.is_popup())
    }

    pub fn top_mut(&mut self) -> Option<&mut Layer> {
        self.0.last_mut()
    }

    pub fn close_top(&mut self) {
        self.0.pop();
    }

    pub fn hinting(&self) -> bool {
        self.top().is_some_and(|top| top.hinted_on().is_some())
    }

    /// Ends Hint mode, as a key that is no label does.
    pub fn cancel_hints(&mut self) {
        self.0.pop_if(|top| top.hinted_on().is_some());
    }

    pub fn resized(&mut self) {
        self.0.retain(Layer::outlives_resize);
    }

    /// Closes each layer whose labels sit on Messages `view` no longer shows.
    pub fn drop_unshown(&mut self, view: &InboxView, showing: &Showing) {
        self.0
            .retain(|layer| layer.hinted_on().is_none_or(|on| on.holds(view, showing)));
    }

    pub fn holds_dwell(&self) -> bool {
        self.0.iter().any(Layer::holds_dwell)
    }

    pub fn get<K: Kind>(&self) -> Option<&K> {
        self.0.iter().find_map(K::of)
    }

    pub fn get_mut<K: Kind>(&mut self) -> Option<&mut K> {
        self.0.iter_mut().find_map(K::of_mut)
    }

    pub fn is_open<K: Kind>(&self) -> bool {
        self.get::<K>().is_some()
    }

    pub fn take<K: Kind>(&mut self) -> Option<K> {
        let at = self.0.iter().position(|layer| K::of(layer).is_some())?;
        K::into_kind(self.0.remove(at))
    }
}
