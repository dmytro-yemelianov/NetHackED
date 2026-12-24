/-
  NetMechanics.Endgame: Formalized Castle Drawbridge and the Planes.
  Models the Castle drawbridge mechanics (raising, lowering, crushing)
  and the five elemental and astral planes.
-/

import NetMechanics.Grid

namespace NetMechanics

/-- State of the Castle drawbridge -/
inductive DrawbridgeState where
  | Open       -- Lowered over moat, walkable
  | Closed     -- Raised portcullis, impassable wall
  | Destroyed  -- Collapsed into moat
deriving Repr, DecidableEq

/-- Accessibility of the drawbridge tile based on state -/
def isDrawbridgePassable : DrawbridgeState → Bool
  | DrawbridgeState.Open => true
  | DrawbridgeState.Closed => false
  | DrawbridgeState.Destroyed => false

/-- Result of operating a drawbridge -/
inductive DrawbridgeTransition where
  | Lowered
  | Raised (crushedDamage : Nat)
  | DestroyedAndFellInMoat
deriving Repr, DecidableEq

/-- Operating a drawbridge with an occupant -/
def toggleDrawbridge (current : DrawbridgeState) (hasOccupant : Bool) : DrawbridgeState × DrawbridgeTransition :=
  match current with
  | DrawbridgeState.Closed =>
    (DrawbridgeState.Open, DrawbridgeTransition.Lowered)
  | DrawbridgeState.Open =>
    let damage := if hasOccupant then 9999 else 0
    (DrawbridgeState.Closed, DrawbridgeTransition.Raised damage)
  | DrawbridgeState.Destroyed =>
    (DrawbridgeState.Destroyed, DrawbridgeTransition.DestroyedAndFellInMoat)

/-- Theorem: Lowered drawbridge is always passable -/
theorem open_drawbridge_is_passable :
  isDrawbridgePassable DrawbridgeState.Open = true := by
  rfl

/-- Theorem: Raised drawbridge is impassable -/
theorem closed_drawbridge_is_impassable :
  isDrawbridgePassable DrawbridgeState.Closed = false := by
  rfl

/-- Theorem: Raising a drawbridge with an occupant delivers fatal crushing damage -/
theorem raise_crushes_occupant_fatal (hasOccupant : Bool) (h : hasOccupant = true) :
  (toggleDrawbridge DrawbridgeState.Open hasOccupant).2 = DrawbridgeTransition.Raised 9999 := by
  dsimp [toggleDrawbridge]
  rw [h]
  rfl

/-- The Planes leading to the Astral Plane -/
inductive EndgamePlane where
  | Earth
  | Air
  | Fire
  | Water
  | Astral
deriving Repr, DecidableEq

/-- Progression through the endgame planes -/
def nextPlane : EndgamePlane → Option EndgamePlane
  | EndgamePlane.Earth => some EndgamePlane.Air
  | EndgamePlane.Air => some EndgamePlane.Fire
  | EndgamePlane.Fire => some EndgamePlane.Water
  | EndgamePlane.Water => some EndgamePlane.Astral
  | EndgamePlane.Astral => none

end NetMechanics
