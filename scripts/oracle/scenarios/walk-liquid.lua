-- walk-liquid: monsters made in water and lava: a jackal, a gnome and a hill orc in a pool (they drown), a fire ant and a newt in lava, a giant eel in a pool, a rust monster and an iron golem
-- in water, a flying bat over lava (minliquid, minliquid_core, m_in_air)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------
|...................|
|...................|
|...................|
|...................|
|...................|
---------------------]] });
des.region({ region = {1,1,19,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
for x = 14, 20 do for y = 3, 4 do des.terrain(x, y, "}"); end end
for x = 14, 20 do for y = 6, 7 do des.terrain(x, y, "L"); end end
des.monster({ id = "jackal", x = 14, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 15, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 16, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "giant eel", x = 17, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "rust monster", x = 18, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "iron golem", x = 19, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "fire ant", x = 14, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 15, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "bat", x = 16, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "fire vortex", x = 17, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 18, y = 7, peaceful = 0, asleep = 0 });
