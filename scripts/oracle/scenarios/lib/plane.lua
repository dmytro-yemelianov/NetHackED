-- O1 (M6c): the hero leaves level 1 for a Plane with the Amulet, a ring of
-- fire resistance and a dagger (the last thing she carries)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
u.uhpmax = 9000; u.uhp = 9000;
u.clear_inventory();
u.giveobj(obj.new("Amulet of Yendor"));
u.giveobj(obj.new("uncursed ring of fire resistance"));
u.giveobj(obj.new("uncursed dagger"));
