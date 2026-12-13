//! What stands for a monster's name (C mondata.c `gender`, `pronoun_gender`;
//! do_name.c `mon_nam_too`, `monverbself`; role.c `genders[]`).

use nethacked_types::Locale;

use super::{mon_nam, MonsterView};
use crate::capitalize_first;
use crate::grammar::{makeplural, vtense};

/// An entry of C's `genders[]` (role.c:688).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sex {
    Male,
    Female,
    #[default]
    Neuter,
    /// "they": what a hallucinating hero may see.
    Group,
}

impl Sex {
    /// C `genders[].he`.
    pub fn he(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Sex::Male) => "he",
            (Locale::En, Sex::Female) => "she",
            (Locale::En, Sex::Neuter) => "it",
            (Locale::En, Sex::Group) => "they",
            (Locale::Uk, Sex::Male) => "він",
            (Locale::Uk, Sex::Female) => "вона",
            (Locale::Uk, Sex::Neuter) => "воно",
            (Locale::Uk, Sex::Group) => "вони",
        }
    }

    /// C `genders[].him`.
    pub fn him(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Sex::Male) => "him",
            (Locale::En, Sex::Female) => "her",
            (Locale::En, Sex::Neuter) => "it",
            (Locale::En, Sex::Group) => "them",
            (Locale::Uk, Sex::Male | Sex::Neuter) => "його",
            (Locale::Uk, Sex::Female) => "її",
            (Locale::Uk, Sex::Group) => "їх",
        }
    }

    /// C `genders[].his`.
    pub fn his(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Sex::Male) => "his",
            (Locale::En, Sex::Female) => "her",
            (Locale::En, Sex::Neuter) => "its",
            (Locale::En, Sex::Group) => "their",
            (Locale::Uk, Sex::Male | Sex::Neuter) => "його",
            (Locale::Uk, Sex::Female) => "її",
            (Locale::Uk, Sex::Group) => "їхнє",
        }
    }

    /// "himself": C's words in `mon_nam_too`.
    pub fn himself(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, Sex::Male) => "himself",
            (Locale::En, Sex::Female) => "herself",
            (Locale::En, Sex::Neuter) => "itself",
            (Locale::En, Sex::Group) => "themselves",
            (Locale::Uk, _) => "себе",
        }
    }
}

/// C `gender(mon)`.
// C: mondata.c gender
pub fn gender(view: &MonsterView) -> Sex {
    view.sex
}

/// C `pronoun_gender(mon, flags)`: [`gender`], but a monster that is not
/// spotted and a lower animal are "it". `no_it` is C's `PRONOUN_NO_IT`: not
/// because it is unseen.
// C: mondata.c pronoun_gender
pub fn pronoun_gender(view: &MonsterView, no_it: bool) -> Sex {
    // not modelled: PRONOUN_HALLU, rn2(4) of a hallucinating hero (M8)
    if (no_it || view.spotted) && view.gendered {
        gender(view)
    } else {
        Sex::Neuter
    }
}

/// C `mon_nam_too(mon, other_mon)`: the monster's name, or "himself" when the
/// `same` monster is both.
// C: do_name.c mon_nam_too
pub fn mon_nam_too(view: &MonsterView, same: bool, locale: Locale) -> String {
    match same {
        true => pronoun_gender(view, false).himself(locale).into(),
        false => mon_nam(view, locale),
    }
}

/// C `monverbself(mon, monnamtext, verb, othertext)`: "Fido hits itself",
/// `verb` in the plural. English only: a Ukrainian sentence is its caller's,
/// with [`Sex::himself`].
// C: do_name.c monverbself
pub fn monverbself(monnamtext: &str, verb: &str, othertext: Option<&str>, sex: Sex) -> String {
    let selfbuf = sex.himself(Locale::En);
    let verbs = vtense(Some(selfbuf), verb);
    let mut who = String::from(monnamtext);
    if verbs == verb {
        // it stayed plural
        who = makeplural(&who);
        if who.eq_ignore_ascii_case(Sex::Group.he(Locale::En)) {
            // C puts "them" here, though its comment wants "they"
            let them = Sex::Group.him(Locale::En);
            who = match who.starts_with('T') {
                true => capitalize_first(them),
                false => them.into(),
            };
        }
    }
    let other = othertext.filter(|o| !o.is_empty());
    let words = [Some(who.as_str()), Some(&verbs), other, Some(selfbuf)];
    let words: Vec<&str> = words.into_iter().flatten().collect();
    words.join(" ")
}
