//! M5a N1: a monster's name (do_name.c) from its facts. The lines of C that
//! the names table does not reach, and Ukrainian.

use nethacked_i18n::monnam::{
    self, mon_nam, mon_nam_too, monverbself, x_monnam, Article, Holy, Keeper, MonsterView, Sex,
    AUGMENT_IT, SUPPRESS_HALLUCINATION, SUPPRESS_INVISIBLE, SUPPRESS_MAPPEARANCE, SUPPRESS_NAME,
};
use nethacked_i18n::Messages;
use nethacked_types::Locale::{self, En, Uk};

fn seen(name: &str) -> MonsterView {
    MonsterView {
        name: name.into(),
        spotted: true,
        ..MonsterView::default()
    }
}

/// do_name.c:914-938: "Asidonhopo", and an unusual shopkeeper's looks.
#[test]
fn a_shopkeeper_goes_by_his_name() {
    let mut view = seen("shopkeeper");
    let keeper = |usual| {
        Some(Keeper {
            name: "Asidonhopo".into(),
            usual,
        })
    };
    view.keeper = keeper(true);
    let ask = |view: &MonsterView, adjective, suppress, locale: Locale| {
        x_monnam(view, Article::The, adjective, suppress, false, locale)
    };
    assert_eq!(mon_nam(&view, En), "Asidonhopo");
    assert_eq!(monnam::a_monnam(&view, Uk), "Asidonhopo");
    assert_eq!(ask(&view, Some("angry"), 0, En), "the angry Asidonhopo");
    assert_eq!(ask(&view, Some("angry"), 0, Uk), "Asidonhopo (сердите)");
    // the adjective counts with "the" only
    let a = x_monnam(&view, Article::A, Some("angry"), 0, false, En);
    assert_eq!(a, "Asidonhopo");
    view.invisible = true;
    let invisible = "Asidonhopo the invisible shopkeeper";
    assert_eq!(mon_nam(&view, En), invisible);
    assert_eq!(mon_nam(&view, Uk), "Asidonhopo (крамар, невидиме)");
    assert_eq!(ask(&view, None, SUPPRESS_INVISIBLE, En), "Asidonhopo");
    view.invisible = false;
    view.name = "blue dragon".into();
    view.keeper = keeper(false);
    assert_eq!(mon_nam(&view, En), "Asidonhopo the blue dragon");
    // a hallucinating hero does not see a shopkeeper (do_name.c:861, 919), unless she
    // asks for his true name or the game is over (do_name.c:846-847)
    view.hallucinating = true;
    assert!(!mon_nam(&view, En).contains("Asidonhopo"));
    let true_name = ask(&view, None, SUPPRESS_HALLUCINATION, En);
    assert_eq!(true_name, "Asidonhopo the blue dragon");
    view.game_over = true;
    assert_eq!(mon_nam(&view, En), "Asidonhopo the blue dragon");
    view.hallucinating = false;
    view.game_over = false;
    // one who poses as a monster is that monster
    view.disguise = Some("jackal".into());
    assert_eq!(mon_nam(&view, En), "the jackal");
    let true_look = ask(&view, None, SUPPRESS_MAPPEARANCE, En);
    assert_eq!(true_look, "Asidonhopo the blue dragon");
}

/// do_name.c:889-911 and priest.c `priestname`: the god, no given name, no
/// saddle; "high", and a guardian Angel, in both languages.
#[test]
fn a_priest_is_named_with_his_god() {
    let mut view = seen("priest");
    view.holy = Some(Holy {
        ispriest: true,
        aligned_priest: true,
        god: "Tyr".into(),
        ..Holy::default()
    });
    view.given_name = Some("Bob".into());
    view.saddled = true;
    assert_eq!(mon_nam(&view, En), "the priest of Tyr");
    view.sex = Sex::Female;
    assert_eq!(mon_nam(&view, En), "the priestess of Tyr");
    assert_eq!(monnam::l_monnam(&view, Uk), "жриця Tyr");
    view.invisible = true;
    assert_eq!(monnam::l_monnam(&view, En), "invisible priestess of Tyr");
}

/// priest.c `priestname`: `EMIN(mon)->renegade` and a tame Angel.
#[test]
fn a_minion_is_named_with_its_god() {
    let mut view = seen("Angel");
    view.holy = Some(Holy {
        god: "Crom".into(),
        ..Holy::default()
    });
    assert_eq!(mon_nam(&view, En), "the Angel of Crom");
    assert_eq!(monnam::a_monnam(&view, En), "an Angel of Crom");
    view.tame = true;
    assert_eq!(mon_nam(&view, En), "the guardian Angel of Crom");
    view.tame = false;
    view.holy.as_mut().unwrap().renegade = true;
    assert_eq!(monnam::a_monnam(&view, En), "a renegade Angel of Crom");
}

/// do_name.c:1195-1215 and :1234-1246.
#[test]
fn a_monster_does_something_to_itself() {
    let mut view = seen("newt");
    assert_eq!(mon_nam_too(&view, false, En), "the newt");
    assert_eq!(mon_nam_too(&view, true, En), "itself");
    view.gendered = true;
    view.sex = Sex::Male;
    assert_eq!(mon_nam_too(&view, true, En), "himself");
    view.sex = Sex::Female;
    assert_eq!(mon_nam_too(&view, true, En), "herself");
    assert_eq!(mon_nam_too(&view, true, Uk), "себе");
    view.spotted = false;
    assert_eq!(mon_nam_too(&view, true, En), "itself");

    let line = |who, other, sex| monverbself(who, "hit", other, sex);
    assert_eq!(line("The newt", None, Sex::Neuter), "The newt hits itself");
    let with = line("Fido", Some("hard"), Sex::Male);
    assert_eq!(with, "Fido hits hard himself");
    assert_eq!(
        line("The newt", Some(""), Sex::Group),
        "The newts hit themselves"
    );
    // the comment in C wants "they", its code writes "them"
    assert_eq!(line("It", None, Sex::Group), "Them hit themselves");
    assert_eq!(line("it", None, Sex::Group), "them hit themselves");
}

#[test]
fn a_hidden_monster_in_ukrainian() {
    let mut view = seen("jackal");
    view.spotted = false;
    let some = |view: &MonsterView| x_monnam(view, Article::The, None, AUGMENT_IT, false, Uk);
    assert_eq!(mon_nam(&view, Uk), "щось");
    assert_eq!(some(&view), "щось");
    view.someone = true;
    assert_eq!(some(&view), "хтось");
    assert_eq!(mon_nam(&view, Uk), "щось");
    assert_eq!(monnam::m_monnam(&view, Uk), "шакал");
}

#[test]
fn the_states_of_a_monster_in_ukrainian() {
    let mut view = seen("pony");
    view.saddled = true;
    view.invisible = true;
    assert_eq!(mon_nam(&view, Uk), "поні (невидиме) (осідлане)");
    view.given_name = Some("Зірка".into());
    assert_eq!(mon_nam(&view, Uk), "Зірка (невидиме)");
    let poor = x_monnam(&view, Article::The, Some("poor"), 0, false, Uk);
    assert_eq!(poor, "бідолаха Зірка (невидиме) (осідлане)");
    let nameless = x_monnam(&view, Article::A, None, SUPPRESS_NAME, true, Uk);
    assert_eq!(nameless, "поні (невидиме) (осідлане)");
    view.saddled = false;
    assert_eq!(monnam::l_monnam(&view, Uk), "поні на ім'я Зірка (невидиме)");
    view.ghost = true;
    view.name = "ghost".into();
    view.invisible = false;
    assert_eq!(mon_nam(&view, Uk), "привид на ім'я Зірка");
}

/// Every adjective C gives `x_monnam` has a Ukrainian word.
#[test]
fn no_line_stays_half_translated() {
    let view = seen("newt");
    let adjectives = [
        "poor",
        "peaceful",
        "angry",
        "blinded",
        "blind",
        "immobile",
        "beautiful",
        "seemingly dead",
        "bite-covered",
        "falling",
        "hurtling",
        "plain",
        "sleeping",
    ];
    for adjective in adjectives {
        let text = monnam::adjmonnam_cap(&view, adjective, Uk);
        assert!(!text.is_ascii(), "{text}");
        assert!(!text.contains(|c: char| c.is_ascii_alphabetic()), "{text}");
    }
    for looks in [
        "sublime",
        "splendorous",
        "cute",
        "plain",
        "homely",
        "ugly",
        "hideous",
    ] {
        let text = Messages::creature_cannot_be_renamed(looks, "Ані", Uk);
        assert!(!text.contains(|c: char| c.is_ascii_alphabetic()), "{text}");
    }
}

#[test]
fn pronouns_have_both_languages() {
    for sex in [Sex::Male, Sex::Female, Sex::Neuter, Sex::Group] {
        for word in [Sex::he, Sex::him, Sex::his, Sex::himself] {
            assert!(word(sex, En).is_ascii());
            assert!(!word(sex, Uk).is_ascii());
        }
    }
}

/// mon.c:3507 and hack.c:2169, the two names that only one line of C forms.
#[test]
fn the_killed_and_the_swapped() {
    let kitten = MonsterView {
        name: "kitten".into(),
        spotted: true,
        tame: true,
        saddled: true,
        ..MonsterView::default()
    };
    let mut tom = kitten.clone();
    tom.given_name = Some("Tom".into());
    let mut gnome = kitten.clone();
    (gnome.name, gnome.tame, gnome.saddled) = ("gnome".into(), false, false);
    let mut unseen = tom.clone();
    unseen.spotted = false;
    for (view, killed, swapped) in [
        (&kitten, "the poor saddled kitten", "your saddled kitten"),
        (&tom, "poor Tom", "Tom"),
        (&gnome, "the gnome", "the peaceful gnome"),
        (&unseen, "it", "Tom"),
    ] {
        assert_eq!(monnam::victim_nam(view, Locale::En), killed);
        assert_eq!(monnam::swapped_nam(view, true, Locale::En), swapped);
        for text in [
            monnam::victim_nam(view, Locale::Uk),
            monnam::swapped_nam(view, true, Locale::Uk),
        ] {
            let text = text.replace("Tom", "");
            assert!(!text.contains(|c: char| c.is_ascii_alphabetic()), "{text}");
        }
    }
}
