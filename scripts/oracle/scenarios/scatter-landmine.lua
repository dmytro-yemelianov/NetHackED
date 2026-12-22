-- scatter-landmine: the hero sets off a land mine with things lying on it
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.trap({ type = "land mine", x = 11, y = 5, victim = false });
for i = 1, 5 do des.object("dagger", 11, 5); end
des.object("potion of healing", 11, 5);
des.object("scroll of light", 11, 5);

