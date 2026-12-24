use termlens::Screen;

/// Nothing on screen is still under way: a busy machine shows those states
/// long enough for a snapshot to catch them.
pub fn settled(screen: &Screen) -> bool {
    let under_way = ["connecting…", "syncing ", "updating…", "Loading"];
    !under_way.iter().any(|text| screen.contains(text))
}
