//! The name of a monster the hero notices as it comes into view.

use nethacked_types::Locale;

use super::{no_saddle, x_monnam, Article, MonsterView};

/// C `notice_mon`'s name of the monster (hack.c:1720): "your kitten", "a
/// peaceful gnome", "Fido"; a hallucinating hero does not know her pet.
// C: part of `notice_mon` (hack.c)
pub fn noticed_nam(view: &MonsterView, peaceful: bool, locale: Locale) -> String {
    let article = match (
        view.tame && !view.hallucinating,
        &view.given_name,
        view.proper_name,
    ) {
        (true, ..) => Article::Your,
        (false, None, false) => Article::A,
        _ => Article::None,
    };
    let adjective = (peaceful && !view.tame).then_some("peaceful");
    x_monnam(view, article, adjective, no_saddle(view), false, locale)
}
