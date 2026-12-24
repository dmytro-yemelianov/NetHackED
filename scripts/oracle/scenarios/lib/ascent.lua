-- O1 (M6c): the hero carries the Amulet, a cursed potion of gain level and a
-- ring of conflict; she stays where the game began
nh.debug_flags({ mongen = MONGEN, hunger = false, overwrite_stairs = true });
u.uhpmax = 9000; u.uhp = 9000;
u.clear_inventory();
u.giveobj(obj.new("Amulet of Yendor"));
u.giveobj(obj.new("cursed potion of gain level"));
u.giveobj(obj.new("uncursed ring of conflict"));
