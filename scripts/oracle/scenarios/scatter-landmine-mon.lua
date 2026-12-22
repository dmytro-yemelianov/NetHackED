-- scatter-landmine-mon: a hill orc sets off a land mine with things lying on it
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.trap({ type = "land mine", x = 13, y = 5, victim = false });
for i = 1, 5 do des.object("dagger", 13, 5); end
des.object("potion of healing", 13, 5);
des.terrain(8,5,".");des.terrain(9,5,".");des.terrain(10,5,".");des.terrain(11,5,".");des.terrain(12,5,".");des.terrain(13,5,".");des.terrain(14,5,".");des.terrain(15,5,".");des.terrain(16,5,".");des.terrain(17,5,".");des.terrain(18,5,".");des.terrain(19,5,".");des.terrain(20,5,".");
des.monster({ id = "hill orc", x = 16, y = 5, peaceful = 0, asleep = 0 });

