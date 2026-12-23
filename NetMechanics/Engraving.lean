/-
  NetHack Mechanics Formalized in Lean 4: Engravings & Elbereth Wards
  Formalizing engraving mediums and ward repulsion predicates
  from NetHack (engrave.c, monmove.c). The wear of a text (`wipe_engr_at`,
  `wipeout_text`) works on its characters and is not modelled here.
-/

namespace NetMechanics

/-- Medium used to create an engraving on the floor -/
inductive EngravingMedium where
  | Burned    -- Wand of fire, lightning, magic missile
  | Carved    -- Hard rock with edged blade/athame
  | Marked    -- Chalk or blood
  | Dust      -- Finger in dust
deriving Repr, DecidableEq

/-- Floor engraving record -/
structure Engraving where
  text : String
  medium : EngravingMedium
deriving Repr, DecidableEq

/--
  NetHack 5.0 C `onscary` (`monmove.c:240-302`) monster exemptions for a written
  Elbereth: `@`-class monsters (`mlet == S_HUMAN`, :260; this covers shopkeepers,
  temple priests and watchmen), minotaurs (:301), shopkeepers and vault guards
  (`isshk || isgd`, :299) and the Riders (:251-252).
-/
def onscaryExempt (isSHuman isMinotaur isShopkeeperOrGuard isRider : Bool) : Bool :=
  isSHuman || isMinotaur || isShopkeeperOrGuard || isRider

theorem human_onscary_exempt (m shk r : Bool) :
  onscaryExempt true m shk r = true := rfl

theorem shopkeeper_onscary_exempt (h m r : Bool) :
  onscaryExempt h m true r = true := by
  cases h <;> cases m <;> rfl

/--
  Elbereth ward active predicate:
  An engraving wards against a monster if:
  1. The text is exactly "Elbereth"
  2. The monster is NOT blind (can see the runes)
  3. The monster is NOT unique (`unique_corpstat`, monmove.c:260; covers Rodney)
  4. The monster is NOT peaceful (peacefuls don't fear Elbereth)
  5. The monster is NOT exempt (`onscaryExempt`)
-/
def isElberethWardActive (eng : Option Engraving) (monsterBlind : Bool) (monsterUnique : Bool)
    (monsterPeaceful : Bool) (monsterExempt : Bool) : Bool :=
  match eng with
  | none => false
  | some e =>
    if monsterBlind || monsterUnique || monsterPeaceful || monsterExempt then
      false
    else
      e.text == "Elbereth"

/--
  Theorem: Blind monsters are never repelled by Elbereth.
  Monsters unable to see the floor do not perceive the ward.
-/
theorem blind_monster_ignores_elbereth (eng : Option Engraving) (cov pfc ex : Bool) :
  isElberethWardActive eng true cov pfc ex = false := by
  cases eng <;> rfl

/--
  Theorem: Unique monsters ignore Elbereth (`unique_corpstat`, monmove.c:260).
  Uniques "have ascended their base monster instincts".
-/
theorem unique_monster_ignores_elbereth (eng : Option Engraving) (blind pfc ex : Bool) :
  isElberethWardActive eng blind true pfc ex = false := by
  cases eng with
  | none => rfl
  | some e => cases blind <;> rfl

/--
  Theorem: Peaceful monsters ignore Elbereth (monmove.c:300).
-/
theorem peaceful_monster_ignores_elbereth (eng : Option Engraving) (blind cov ex : Bool) :
  isElberethWardActive eng blind cov true ex = false := by
  cases eng with
  | none => rfl
  | some e => cases blind <;> cases cov <;> rfl

/--
  Theorem: Exempt monsters (`@` class, minotaurs, shopkeepers/guards, Riders) ignore Elbereth (monmove.c:251-301).
-/
theorem exempt_monster_ignores_elbereth (eng : Option Engraving) (blind cov pfc : Bool) :
  isElberethWardActive eng blind cov pfc true = false := by
  cases eng with
  | none => rfl
  | some e => cases blind <;> cases cov <;> cases pfc <;> rfl

/--
  Theorem: Non-Elbereth text never grants ward protection.
-/
theorem arbitrary_text_not_warding (txt : String) (med : EngravingMedium)
  (h : (txt == "Elbereth") = false) (blind cov pfc ex : Bool) :
  isElberethWardActive (some { text := txt, medium := med }) blind cov pfc ex = false := by
  cases blind <;> cases cov <;> cases pfc <;> cases ex
  · simp [isElberethWardActive, h]
  all_goals rfl

end NetMechanics
