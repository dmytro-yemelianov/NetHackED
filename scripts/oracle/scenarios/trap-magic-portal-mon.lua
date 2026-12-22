-- trap-magic-portal-mon: a hill orc walks over a magic portal trap to the hero
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(8,5,".");des.terrain(9,5,".");des.terrain(10,5,".");des.terrain(11,5,".");des.terrain(12,5,".");des.terrain(13,5,".");des.terrain(14,5,".");des.terrain(15,5,".");des.terrain(16,5,".");des.terrain(17,5,".");des.terrain(18,5,".");des.terrain(19,5,".");des.terrain(20,5,".");
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });des.levregion({ region = {13,5,13,5}, region_islev = true, type = "portal", name = "2" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.monster({ id = "hill orc", x = 16, y = 5, peaceful = 0, asleep = 0 });

