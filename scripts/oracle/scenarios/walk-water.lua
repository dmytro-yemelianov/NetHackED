-- walk-water: a pool and a lava pool in the room; a giant eel and a newt (swimmers), a bat and a fire vortex (flyers over water and lava),
-- a jackal and a hill orc (neither): which squares mfndpos allows them (m_in_air, is_pool, is_lava)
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
for x = 14, 17 do for y = 4, 6 do des.terrain(x, y, "}"); end end
for x = 20, 23 do for y = 4, 6 do des.terrain(x, y, "L"); end end
des.monster({ id = "giant eel", x = 15, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 14, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "bat", x = 12, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "fire vortex", x = 19, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 24, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 24, y = 7, peaceful = 0, asleep = 0 });
