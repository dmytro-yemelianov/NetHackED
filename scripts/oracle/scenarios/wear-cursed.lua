-- wear-cursed: hero at (10,5) on a lit floor with a cursed +0 orcish helm
-- (a helmet whose look is not shuffled).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.giveobj(obj.new("cursed +0 orcish helm"));
