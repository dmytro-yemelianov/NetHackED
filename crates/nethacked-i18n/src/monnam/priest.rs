//! The name of a priest or a minion (C priest.c `priestname`): "the priest
//! of Tyr", "the guardian Angel of Crom".

use nethacked_types::Locale;

use super::{with_state_uk, Article, MonsterView, Sex};
use crate::grammar::just_an;
use crate::tn;

/// What C's `priestname` reads of a priest or a minion besides the facts of
/// its [`MonsterView`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Holy {
    /// `ispriest`; a minion otherwise.
    pub ispriest: bool,
    /// An aligned cleric by its species.
    pub aligned_priest: bool,
    /// A high cleric by its species.
    pub high_priest: bool,
    /// A minion's `EMIN(mon)->renegade`.
    pub renegade: bool,
    /// C `halu_gname(mon_aligntyp(mon))`: its god.
    pub god: String,
    /// A high priest on the Astral Plane, not beside the hero, while the
    /// game lasts: his god is not told.
    pub concealed: bool,
}

/// C `priestname(mon, article, reveal_high_priest, pname)`: "the priest of
/// Tyr", "a high priestess of Moloch", "an invisible renegade Angel of Crom".
/// `do_hallu` is C's `Hallucination` and `invisible` its `minvis`, which
/// `x_monnam` may block.
// not modelled: rndmonnam, the random name of a hallucinating hero's minion,
// with its code for bogon_is_pname (M8)
// C: priest.c priestname
pub fn priestname(
    view: &MonsterView,
    holy: &Holy,
    article: Article,
    reveal_high_priest: bool,
    (do_hallu, invisible): (bool, bool),
    locale: Locale,
) -> String {
    let cleric = holy.ispriest || holy.aligned_priest || holy.high_priest;
    let what = match (cleric, do_hallu, view.sex) {
        (true, true, _) => "poohbah",
        (true, false, Sex::Female) => "priestess",
        (true, false, _) => "priest",
        (false, ..) => &view.name,
    };
    let high = (holy.ispriest || holy.aligned_priest) && holy.high_priest;
    let guardian =
        !(holy.ispriest || holy.aligned_priest) && view.tame && what.eq_ignore_ascii_case("Angel");
    let told = do_hallu || reveal_high_priest || !holy.concealed;
    let god = told.then_some(holy.god.as_str());
    if locale == Locale::Uk {
        let name = priest_uk(what, high, god);
        let states = [
            (invisible, "invisible"),
            (holy.renegade, "renegade"),
            (guardian, "guardian"),
        ];
        let states = states.into_iter().filter(|s| s.0);
        return states.fold(name, |name, (_, state)| with_state_uk(&name, state));
    }
    let adjectives = [
        (invisible, "invisible "),
        (holy.renegade, "renegade "),
        (high, if do_hallu { "grand " } else { "high " }),
        (guardian, "guardian "),
    ];
    let adjectives = adjectives.into_iter().filter(|a| a.0).map(|a| a.1);
    let mut pname = priest_article(article, holy, what, invisible).to_string();
    pname.extend(adjectives);
    pname.push_str(what);
    if let Some(god) = god {
        pname.push_str(&format!(" of {god}"));
    }
    pname
}

/// The article of `priestname`: "the " for `ARTICLE_THE` and `ARTICLE_YOUR`
/// and a high priest's `ARTICLE_A`; "an " before "Angel" and "invisible",
/// "a " before "renegade".
// C: priest.c priestname
fn priest_article(article: Article, holy: &Holy, what: &str, invisible: bool) -> &'static str {
    match article {
        Article::None => "",
        Article::The | Article::Your => "the ",
        Article::A if holy.high_priest => "the ",
        Article::A => {
            // bypass just_an(); it would yield "" due to treating capital A
            // as indicating a personal name
            let an = if what == "Angel" {
                "an "
            } else {
                just_an(what)
            };
            match an {
                "a " if invisible => "an ", // avoid "a invisible priest"
                "an " if holy.renegade && !invisible => "a ", // "an renegade Angel"
                an => an,
            }
        }
    }
}

/// "верховна жриця Moloch"; the god's name as the game's other lines have it.
fn priest_uk(what: &str, high: bool, god: Option<&str>) -> String {
    let what = match (what, high) {
        ("poohbah", true) => "найбільше цабе".into(),
        ("poohbah", false) => "велике цабе".into(),
        ("priestess", true) => "верховна жриця".into(),
        ("priestess", false) => "жриця".into(),
        ("priest", true) => "верховний жрець".into(),
        ("priest", false) => "жрець".into(),
        (other, _) => tn(other, Locale::Uk),
    };
    match god {
        Some(god) => format!("{what} {god}"),
        None => what,
    }
}
