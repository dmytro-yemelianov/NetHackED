-- rest-long: hero at (10,5) on a lit floor with 900 nutrition. Hunger is
-- on; monster generation is off (C still draws its rn2(70) every turn).
nh.debug_flags({ mongen = false, hunger = true, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhunger = 900;
