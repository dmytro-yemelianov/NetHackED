-- rest-burdened: hero at (10,5) on a lit floor at half her hit points, no
-- power, carrying two heavy iron balls (Burdened).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = math.floor(u.uhpmax / 2);
u.uen = 0;
u.giveobj(obj.new("heavy iron ball"));
u.giveobj(obj.new("heavy iron ball"));
