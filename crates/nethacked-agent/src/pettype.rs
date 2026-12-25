//! The starting pet of a new game through the API (C `options.c optfn_pettype`).

use nethacked_data::{CharacterConfig, PetType};

use nethacked_sim::CharacterChoice;

use crate::commands::{choose_character, config_of};

/// C `optfn_pettype`: the first letter picks the starting pet. `None` keeps
/// C's default; `random` and `*` are C's `'\0'`, the same draw.
// C: options.c optfn_pettype
pub fn parse_pettype(pet: Option<&str>) -> Result<PetType, String> {
    let Some(pet) = pet else {
        return Ok(PetType::Any);
    };
    match pet.to_lowercase().chars().next() {
        Some('d') => Ok(PetType::Dog),
        Some('c' | 'f') => Ok(PetType::Cat),
        Some('h' | 'q') => Ok(PetType::Horse),
        Some('n') => Ok(PetType::None),
        Some('r' | '*') | None => Ok(PetType::Any),
        _ => Err(format!(
            "unknown pettype '{pet}'; expected one of: dog, cat, horse, none, random"
        )),
    }
}

/// [`parse_character`](crate::parse_character) and the pet, from the fields a client sends: `field`
/// gives the text of `role`, `race`, `gender`, `alignment` and `pettype`. `seed` draws
/// what is `random`.
pub fn parse_new_game<'a>(
    seed: u64,
    name: Option<&str>,
    field: impl Fn(&str) -> Option<&'a str>,
) -> Result<CharacterConfig, String> {
    config_of(&choose_new_game(seed, name, field)?)
}

/// [`parse_new_game`] as the finished choice, for
/// [`AgentSession::new_with_choice`](crate::AgentSession::new_with_choice): the game goes on with
/// the stream that drew what is `random`.
pub fn choose_new_game<'a>(
    seed: u64,
    name: Option<&str>,
    field: impl Fn(&str) -> Option<&'a str>,
) -> Result<CharacterChoice, String> {
    let mut choice = choose_character(
        seed,
        name,
        field("role"),
        field("race"),
        field("gender"),
        field("alignment"),
    )?;
    choice.pettype = parse_pettype(field("pettype"))?;
    Ok(choice)
}
