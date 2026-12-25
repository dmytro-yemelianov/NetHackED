//! The choice of a character by keys (role.c `genl_player_setup`).

use super::*;
use nethacked_data::{Gender, RaceId, RoleId};

fn chooser(name: &str) -> Chooser {
    Chooser::new(7, name, PetType::Any, Default::default(), Locale::En)
}

fn keys(chooser: &mut Chooser, keys: &str) -> ChooserStep {
    keys.chars().fold(chooser.step(), |_, k| chooser.key(k))
}

fn letters(chooser: &Chooser) -> String {
    let lines = chooser.view().expect("asked").lines;
    lines.iter().filter_map(|l| l.key).collect()
}

/// Every question is asked in turn, with C's letters, and only what fits is offered.
#[test]
fn a_game_asks_role_race_gender_and_alignment() {
    let mut c = chooser("Ann");
    assert!(c.view().unwrap().prompt.contains("Shall I pick"));
    assert_eq!(keys(&mut c, "n"), ChooserStep::Asking);
    assert_eq!(c.view().unwrap().prompt, "Pick a role or profession");
    assert!(letters(&c).starts_with("abchkmprRstvw"), "{}", letters(&c));
    keys(&mut c, "w");
    assert_eq!(c.view().unwrap().prompt, "Pick a race or species");
    assert!(letters(&c).starts_with("hego*"), "{}", letters(&c));
    keys(&mut c, "e");
    keys(&mut c, "f");
    assert!(c.view().unwrap().prompt.starts_with("Is this ok?"));
    assert_eq!(keys(&mut c, "\n"), ChooserStep::Done);
    let config = c.choice.config().expect("all picked");
    assert_eq!(config.gender, Gender::Female);
    let session = c.into_session(Ruleset::vanilla(), RulesetRef::vanilla());
    let session = session.unwrap().unwrap();
    let world = session.world();
    assert_eq!(world.role_id, Some(RoleId::Wizard));
    assert_eq!(world.hero_race, RaceId::Elf);
}

/// `a` takes it all at random and starts; `q` and Escape leave.
#[test]
fn it_can_all_be_left_to_chance_or_left() {
    let mut c = chooser("Ann");
    assert_eq!(keys(&mut c, "a"), ChooserStep::Done);
    assert_eq!(keys(&mut chooser("Ann"), "q"), ChooserStep::Quit);
    assert_eq!(keys(&mut chooser("Ann"), "n\x1b"), ChooserStep::Quit);
}

/// A name's suffixes pick without a question, as C's `-u Name-Rol` does.
#[test]
fn a_name_with_suffixes_asks_nothing() {
    let mut c = chooser("Ann-Val-Dwa-Fem-Law");
    assert_eq!(c.step(), ChooserStep::Done);
    assert_eq!((c.name(), c.view()), ("Ann", None));
    assert!(c.take_messages().is_empty());
}

/// The filter's rows are ticked by letter and taken with Enter; what is filtered is not offered.
#[test]
fn the_filter_ticks_rows_and_leaves_them_out() {
    let mut c = chooser("Ann");
    keys(&mut c, "n~");
    assert!(c.view().unwrap().pick_any);
    keys(&mut c, "a");
    assert!(c
        .view()
        .unwrap()
        .lines
        .iter()
        .any(|l| l.key == Some('a') && l.on));
    keys(&mut c, "\n");
    assert!(letters(&c).starts_with("bchkm"), "{}", letters(&c));
}

/// The capital of a race, a gender or an alignment picks its row, unseen; a role has none.
// C: role.c setup_racemenu, setup_gendmenu, setup_algnmenu
#[test]
fn a_capital_is_an_unseen_accelerator_but_not_of_roles() {
    let mut c = chooser("Ann");
    keys(&mut c, "nW");
    assert_eq!(c.view().unwrap().prompt, "Pick a role or profession");
    keys(&mut c, "vH");
    assert!(letters(&c).starts_with("ln*"), "{}", letters(&c));
    keys(&mut c, "N");
    assert!(c.view().unwrap().prompt.starts_with("Is this ok?"));
    let mut dwarf = chooser("Ann");
    keys(&mut dwarf, "nvD");
    assert!(dwarf.view().unwrap().prompt.starts_with("Is this ok?"));
    let mut wizard = chooser("Ann");
    keys(&mut wizard, "nweF");
    keys(&mut wizard, "\n");
    assert_eq!(wizard.choice.config().unwrap().gender, Gender::Female);
}

/// Each row of the filter's menu is the word C gives `setrolefilter`, and each word names it.
// C: role.c reset_role_filtering
#[test]
fn every_row_of_the_filter_is_filtered_out() {
    let mut c = chooser("Ann");
    keys(&mut c, "n~.\n");
    let f = &c.choice.picks.filter;
    let counts = (
        f.roles.len(),
        f.races.len(),
        f.genders.len(),
        f.aligns.len(),
    );
    assert_eq!(counts, (13, 5, 2, 3));
}
