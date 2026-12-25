//! The lines of a hero whose form eats its way through (hack.c
//! `still_chewing`).

use nethacked_types::Locale;

use crate::Messages;

/// What she chews on, in the order C asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChewTarget {
    Boulder,
    Tree,
    Rock,
    Bars,
    Door,
}

/// What she has eaten through (`digtxt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChewDone {
    Boulder,
    Wall,
    Tree,
    /// The bars, where she stands (`here`) or before her.
    Bars {
        here: bool,
    },
    SecretDoor,
    Door,
    Rock,
}

impl Messages {
    /// C `still_chewing`: it cannot be dug.
    pub fn hurt_your_teeth(on: ChewTarget, locale: Locale) -> &'static str {
        match (locale, on) {
            (Locale::En, ChewTarget::Bars) => "You hurt your teeth on the bars.",
            (Locale::En, ChewTarget::Tree) => "You hurt your teeth on the tree.",
            (Locale::En, _) => "You hurt your teeth on the hard stone.",
            (Locale::Uk, ChewTarget::Bars) => "Ви ламаєте зуби об ґрати.",
            (Locale::Uk, ChewTarget::Tree) => "Ви ламаєте зуби об дерево.",
            (Locale::Uk, _) => "Ви ламаєте зуби об твердий камінь.",
        }
    }

    /// C `still_chewing`: the first bite.
    pub fn start_chewing(on: ChewTarget, locale: Locale) -> &'static str {
        use ChewTarget as T;
        match (locale, on) {
            (Locale::En, T::Boulder) => "You start chewing on a boulder.",
            (Locale::En, T::Tree) => "You start chewing on a tree.",
            (Locale::En, T::Rock) => "You start chewing a hole in the rock.",
            (Locale::En, T::Bars) => "You start chewing on a bar.",
            (Locale::En, T::Door) => "You start chewing a hole in the door.",
            (Locale::Uk, T::Boulder) => "Ви починаєте гризти валун.",
            (Locale::Uk, T::Tree) => "Ви починаєте гризти дерево.",
            (Locale::Uk, T::Rock) => "Ви починаєте прогризати діру в скелі.",
            (Locale::Uk, T::Bars) => "Ви починаєте гризти прут.",
            (Locale::Uk, T::Door) => "Ви починаєте прогризати діру в дверях.",
        }
    }

    /// C `still_chewing`: the bites after it.
    pub fn continue_chewing(on: ChewTarget, locale: Locale) -> &'static str {
        use ChewTarget as T;
        match (locale, on) {
            (Locale::En, T::Boulder) => "You continue chewing on the boulder.",
            (Locale::En, T::Tree) => "You continue chewing on the tree.",
            (Locale::En, T::Rock) => "You continue chewing on the rock.",
            (Locale::En, T::Bars) => "You continue chewing on the bars.",
            (Locale::En, T::Door) => "You continue chewing on the door.",
            (Locale::Uk, T::Boulder) => "Ви далі гризете валун.",
            (Locale::Uk, T::Tree) => "Ви далі гризете дерево.",
            (Locale::Uk, T::Rock) => "Ви далі гризете скелю.",
            (Locale::Uk, T::Bars) => "Ви далі гризете ґрати.",
            (Locale::Uk, T::Door) => "Ви далі гризете двері.",
        }
    }

    /// C `still_chewing`: she is through.
    pub fn chewed_through(what: ChewDone, locale: Locale) -> &'static str {
        use ChewDone as D;
        match (locale, what) {
            (Locale::En, D::Boulder) => "You eat the boulder.",
            (Locale::En, D::Wall) => "You chew a hole in the wall.",
            (Locale::En, D::Tree) => "You chew through the tree.",
            (Locale::En, D::Bars { here: true }) => "You devour the iron bars.",
            (Locale::En, D::Bars { here: false }) => "You eat through the bars.",
            (Locale::En, D::SecretDoor) => "You chew through the secret door.",
            (Locale::En, D::Door) => "You chew through the door.",
            (Locale::En, D::Rock) => "You chew a passage through the rock.",
            (Locale::Uk, D::Boulder) => "Ви з'їдаєте валун.",
            (Locale::Uk, D::Wall) => "Ви прогризаєте діру в стіні.",
            (Locale::Uk, D::Tree) => "Ви перегризаєте дерево.",
            (Locale::Uk, D::Bars { here: true }) => "Ви пожираєте залізні ґрати.",
            (Locale::Uk, D::Bars { here: false }) => "Ви прогризаєте ґрати.",
            (Locale::Uk, D::SecretDoor) => "Ви прогризаєте потаємні двері.",
            (Locale::Uk, D::Door) => "Ви прогризаєте двері.",
            (Locale::Uk, D::Rock) => "Ви прогризаєте прохід у скелі.",
        }
    }

    /// C `still_chewing`: metal she has no room for.
    pub fn too_full_for_bars(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are too full to eat the bars.",
            Locale::Uk => "Ви надто ситі, щоб їсти ґрати.",
        }
    }

    /// C `doeat` (eat.c:2855) of iron bars that are not finished.
    pub fn pause_to_swallow(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You pause to swallow.",
            Locale::Uk => "Ви робите паузу, щоб проковтнути.",
        }
    }
}
