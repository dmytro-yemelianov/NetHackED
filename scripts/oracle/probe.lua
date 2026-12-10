-- Oracle kit probe: report the hero's state as one message for record.py.
-- Attributes, experience points, luck and encumbrance come from ^X, which
-- record.py sends right after this file.
nh.pline(string.format(
  "probe hp=%d hpmax=%d pw=%d pwmax=%d xl=%d dlvl=%d depth=%d nutrition=%d moves=%d uluck=%d",
  u.uhp, u.uhpmax, u.uen, u.uenmax, u.ulevel, u.dlevel, u.depth, u.uhunger,
  u.moves, u.uluck));
