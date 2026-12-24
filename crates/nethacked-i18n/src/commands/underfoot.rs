//! The Ukrainian descriptions of the commands at the square underfoot.

/// [`command_help_uk`] for what is done to or at the square underfoot.
pub(super) fn command_help_uk_underfoot(name: &str) -> Option<&'static str> {
    Some(match name {
        "fight" => "префікс: бити, навіть якщо ви не бачите монстра",
        "quaff" => "випити щось",
        "dip" => "занурити предмет у щось",
        "sit" => "сісти",
        "force" => "зламати замок",
        "loot" => "відкрити скриню чи торбу під ногами",
        "tip" => "висипати вміст торби чи скрині",
        "teleport" => "телепортуватися по рівню",
        _ => return None,
    })
}

/// The rest of [`super::getobj_verb_uk`]: the words for what is done with a
/// thing over a container or a pool.
pub(super) fn getobj_verb_uk_underfoot(verb: &str) -> Option<&'static str> {
    Some(match verb {
        "dip" => "занурити",
        "throw" => "кинути",
        "stash" => "покласти всередину",
        "tip" => "висипати",
        _ => return None,
    })
}
