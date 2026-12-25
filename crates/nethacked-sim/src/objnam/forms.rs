//! The other name forms: `yname`, `aobjnam` and the simple names (E3), with
//! what C's functions do to the object they name. `_observe` marks a name
//! that observes it, as C's `xname` does; the simple names never do.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::{self, NameFn, Whose};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// Who has the object and which artifact it is, for `objnam`'s forms.
    pub fn whose(&self, id: ItemId) -> Whose {
        let Some(item) = self.arena.items.get(id) else {
            return Whose::default();
        };
        let artifact = item
            .artifact_id
            .as_deref()
            .and_then(|art| self.ruleset.artifacts.iter().find(|a| a.id == art))
            .map(|a| a.item);
        Whose {
            carried: item.location == ItemLocation::CarriedBy(self.player_id),
            quest_artifact: artifact.is_some_and(|a| a >= K::ART_ORB_OF_DETECTION),
            overworld_eyes: artifact == Some(K::ART_EYES_OF_THE_OVERWORLD)
                && !self.undiscovered_artifact("ART_EYES_OF_THE_OVERWORLD"),
        }
    }

    /// C `aobjnam(otmp, verb)`: "3 daggers are".
    // C: objnam.c aobjnam
    pub fn aobjnam_observe(&mut self, id: ItemId, verb: Option<&str>) -> String {
        let view = self.cxname_view(id);
        objnam::aobjnam(&view, self.whose(id), verb, self.locale)
    }

    /// C `yobjnam(obj, verb)`: "your 3 daggers are".
    // C: objnam.c yobjnam
    pub fn yobjnam_observe(&mut self, id: ItemId, verb: Option<&str>) -> String {
        let view = self.cxname_view(id);
        let view = self.owned_view(view, id);
        objnam::yobjnam(&view, self.whose(id), verb, self.locale)
    }

    /// C `Yobjnam2(obj, verb)`: "Your 3 daggers are".
    // C: objnam.c Yobjnam2
    pub fn yobjnam2_observe(&mut self, id: ItemId, verb: Option<&str>) -> String {
        let view = self.cxname_view(id);
        let view = self.owned_view(view, id);
        objnam::yobjnam2(&view, self.whose(id), verb, self.locale)
    }

    /// C `Tobjnam(otmp, verb)`: "The daggers are".
    // C: objnam.c Tobjnam
    pub fn tobjnam_observe(&mut self, id: ItemId, verb: Option<&str>) -> String {
        let view = self.observed_view(id);
        objnam::tobjnam(&view, self.whose(id), verb, self.locale)
    }

    /// C `yname(obj)`: "your daggers" or "the daggers".
    // C: objnam.c yname
    pub fn yname_observe(&mut self, id: ItemId) -> String {
        let view = self.cxname_view(id);
        let view = self.owned_view(view, id);
        objnam::yname(&view, self.whose(id), self.locale)
    }

    /// C `Yname2(obj)`: "Your daggers".
    // C: objnam.c Yname2
    pub fn yname2_observe(&mut self, id: ItemId) -> String {
        let view = self.cxname_view(id);
        let view = self.owned_view(view, id);
        objnam::yname2(&view, self.whose(id), self.locale)
    }

    /// `Yname2(glob)` of `shrink_glob`, which is told of one partly eaten.
    // C: part of mkobj.c shrink_glob
    pub(crate) fn glob_yname2(&mut self, id: ItemId) -> String {
        let mut view = self.cxname_view(id);
        view.partly_eaten_hack = view.eaten;
        let view = self.owned_view(view, id);
        objnam::yname2(&view, self.whose(id), self.locale)
    }

    /// C `ysimple_name(obj)`: "your potion".
    // C: objnam.c ysimple_name
    pub fn ysimple_name(&mut self, id: ItemId) -> String {
        let view = self.obj_view_unobserved(id);
        let view = self.with_owner(view, id);
        objnam::ysimple_name(&view, self.whose(id), self.locale)
    }

    /// C `Ysimple_name2(obj)`: "Your potion".
    // C: objnam.c Ysimple_name2
    pub fn ysimple_name2(&mut self, id: ItemId) -> String {
        let view = self.obj_view_unobserved(id);
        let view = self.with_owner(view, id);
        objnam::ysimple_name2(&view, self.whose(id), self.locale)
    }

    /// C `simpleonames(obj)`: "scroll" or "scrolls".
    // C: objnam.c simpleonames
    pub fn simpleonames(&self, id: ItemId) -> String {
        objnam::simpleonames(&self.obj_view_unobserved(id), self.locale)
    }

    /// C `ansimpleoname(obj)`: "a scroll", "scrolls" or "the Bell of Opening".
    // C: objnam.c ansimpleoname
    pub fn ansimpleoname(&self, id: ItemId) -> String {
        objnam::ansimpleoname(&self.obj_view_unobserved(id), self.locale)
    }

    /// C `thesimpleoname(obj)`: "the scroll" or "the scrolls".
    // C: objnam.c thesimpleoname
    pub fn thesimpleoname(&self, id: ItemId) -> String {
        objnam::thesimpleoname(&self.obj_view_unobserved(id), self.locale)
    }

    /// C `actualoname(obj)`: the simple name of the discovered type.
    // C: objnam.c actualoname
    pub fn actualoname(&self, id: ItemId) -> String {
        objnam::actualoname(&self.obj_view_unobserved(id), self.locale)
    }

    /// C `bare_artifactname(obj)`: the artifact's name; `xname` of any other
    /// object, which observes it.
    // C: objnam.c bare_artifactname
    pub fn bare_artifactname_observe(&mut self, id: ItemId) -> String {
        let mut view = self.obj_view_unobserved(id);
        if !view.artifact {
            view = self.observed_view(id);
        }
        objnam::bare_artifactname(&view, self.locale)
    }

    /// C `singular(otmp, func)`: the name by `func` of one of the stack;
    /// where C passes `xname`, pass `&objnam::cxname`.
    // C: objnam.c singular
    pub fn singular_observe(&mut self, id: ItemId, func: NameFn<'_>) -> String {
        let (view, locale) = (self.cxname_view(id), self.locale);
        self.priced(view, |v| objnam::singular(v, func, locale))
    }

    /// C `safe_qbuf(qbuf, qprefix, qsuffix, obj, func, altfunc, lastR)`: a
    /// question about `id` in at most 127 characters. `func` is one that
    /// observes, as at every call of C; a form that needs `Whose` is a closure
    /// over [`Self::whose`]. C's `yname` does not observe a corpse and this
    /// does, which changes no name: the type of a corpse is always known.
    // C: objnam.c safe_qbuf
    pub fn safe_qbuf_observe(
        &mut self,
        qprefix: &str,
        qsuffix: &str,
        id: ItemId,
        func: NameFn<'_>,
        altfunc: Option<NameFn<'_>>,
        last_r: &str,
    ) -> String {
        let view = self.observed_view(id);
        let locale = self.locale;
        self.priced(view, |v| {
            objnam::safe_qbuf(qprefix, qsuffix, v, func, altfunc, last_r, locale)
        })
    }
}
