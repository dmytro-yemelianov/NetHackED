-- trap-rolling-boulder-mon: a hill orc walks over a rolling boulder trap to the hero
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(2,5,".");des.terrain(3,5,".");des.terrain(4,5,".");des.terrain(5,5,".");des.terrain(6,5,".");des.terrain(7,5,".");des.terrain(8,5,".");des.terrain(9,5,".");des.terrain(10,5,".");des.terrain(11,5,".");des.terrain(12,5,".");des.terrain(13,5,".");des.terrain(14,5,".");des.terrain(15,5,".");des.terrain(16,5,".");des.terrain(17,5,".");des.terrain(18,5,".");des.terrain(19,5,".");des.terrain(20,5,".");des.terrain(21,5,".");des.terrain(22,5,".");des.terrain(23,5,".");des.terrain(24,5,".");des.terrain(25,5,".");des.terrain(26,5,".");des.terrain(27,5,".");des.terrain(28,5,".");des.terrain(29,5,".");des.terrain(30,5,".");
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.trap({ type = "rolling boulder", x = 13, y = 5, victim = false });
des.monster({ id = "hill orc", x = 16, y = 5, peaceful = 0, asleep = 0 });

