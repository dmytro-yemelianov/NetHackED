-- items-meat-corpse: a ghoul, a baby purple worm and a piranha-free room: they eat corpses on the floor (meatcorpse, m_consume_obj, mon_givit);
-- corpses of a lizard, a floating eye, a newt, a wraith, a green slime, a cockatrice, a small mimic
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
des.teleport_region({ region = {24,5,24,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.object({ id = "corpse", x = 10, y = 5, montype = "newt" });
des.object({ id = "corpse", x = 11, y = 4, montype = "lizard" });
des.object({ id = "corpse", x = 12, y = 5, montype = "floating eye" });
des.object({ id = "corpse", x = 13, y = 6, montype = "wraith" });
des.object({ id = "corpse", x = 14, y = 5, montype = "cockatrice" });
des.object({ id = "corpse", x = 15, y = 4, montype = "small mimic" });
des.object({ id = "corpse", x = 16, y = 5, montype = "acid blob" });
des.object({ id = "corpse", x = 17, y = 5, montype = "green slime" });
des.object({ id = "corpse", montype = "troll", x = 18, y = 4 });
des.object({ id = "corpse", montype = "lizard", x = 19, y = 5 });
des.monster({ id = "ghoul", x = 8, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "baby purple worm", x = 8, y = 6, peaceful = 0, asleep = 0 });
