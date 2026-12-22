//! The adjectives of a monster's name in Ukrainian.

/// An adjective C gives `x_monnam`, with a Ukrainian `name`: "бідолаха" before
/// it, the rest behind it in brackets.
pub(super) fn with_state_uk(name: &str, adjective: &str) -> String {
    let state = match adjective {
        "poor" => return format!("бідолаха {name}"),
        "angry" => "сердите",
        "beautiful" => "прекрасне",
        "big" => "велике",
        "bite-covered" => "покусане",
        "blind" | "blinded" => "засліплене",
        "guardian" => "охоронець",
        "falling" => "що падає",
        "hurtling" => "що летить",
        "immobile" => "нерухоме",
        "invisible" => "невидиме",
        "peaceful" => "мирне",
        "plain" => "непоказне",
        "renegade" => "відступник",
        "saddled" => "осідлане",
        "seemingly dead" => "на вигляд мертве",
        "sleeping" => "спить",
        other => other,
    };
    format!("{name} ({state})")
}
