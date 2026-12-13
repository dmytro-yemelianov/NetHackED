-- items-eat-mimic: the dog eats mimic corpses (quickmimic), a lizard corpse and a floating eye corpse (m_consume_obj, mon_givit)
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
des.object({ id = "corpse", x = 9, y = 5, montype = "small mimic" });
des.object({ id = "corpse", x = 9, y = 4, montype = "large mimic" });
des.object({ id = "corpse", x = 9, y = 6, montype = "giant mimic" });
des.object({ id = "corpse", x = 10, y = 5, montype = "lizard" });
des.object({ id = "corpse", x = 10, y = 4, montype = "floating eye" });
des.object({ id = "corpse", x = 10, y = 6, montype = "tengu" });
des.object({ id = "corpse", x = 11, y = 5, montype = "quantum mechanic" });
des.object({ id = "corpse", x = 11, y = 4, montype = "fire ant" });
des.object({ id = "corpse", x = 11, y = 6, montype = "winter wolf cub" });
des.object({ id = "corpse", x = 12, y = 5, montype = "blue jelly" });
des.object({ id = "corpse", x = 12, y = 4, montype = "energy vortex" });
des.object({ id = "corpse", x = 12, y = 6, montype = "killer bee" });
