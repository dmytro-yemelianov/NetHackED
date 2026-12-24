//! The Ukrainian descriptions of the commands at the square underfoot.

/// [`command_help_uk`] for what is done to or at the square underfoot.
pub(super) fn command_help_uk_underfoot(name: &str) -> Option<&'static str> {
    Some(match name {
        "quaff" => "випити щось",
        "dip" => "занурити предмет у щось",
        "sit" => "сісти",
        "force" => "зламати замок",
        "loot" => "відкрити скриню чи торбу під ногами",
        "teleport" => "телепортуватися по рівню",
        _ => return None,
    })
}
