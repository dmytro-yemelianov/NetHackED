//! The 80x21 map as text: the characters of the one screen.

use nethacked_sim::SimulationWorld;

/// The map as `ROWNO` lines of `COLNO` characters: [`crate::Screen::to_text`]
/// of what the hero perceives and remembers.
pub fn render_ascii_map(world: &SimulationWorld) -> String {
    crate::screen::screen_of(world).to_text()
}
