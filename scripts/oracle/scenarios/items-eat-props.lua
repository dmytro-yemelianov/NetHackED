-- items-eat-props: a ghoul and a baby purple worm eat corpses that convey properties (mon_givit, mon_give_prop): fire ant, winter wolf cub, blue jelly, energy vortex, killer bee, quantum mechanic, tengu, floating eye, nurse, stalker, disenchanter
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
des.object({ id = "corpse", x = 10, y = 4, montype = "fire ant" });
des.object({ id = "corpse", x = 11, y = 5, montype = "winter wolf cub" });
des.object({ id = "corpse", x = 12, y = 6, montype = "blue jelly" });
des.object({ id = "corpse", x = 13, y = 4, montype = "energy vortex" });
des.object({ id = "corpse", x = 14, y = 5, montype = "killer bee" });
des.object({ id = "corpse", x = 15, y = 6, montype = "quantum mechanic" });
des.object({ id = "corpse", x = 16, y = 4, montype = "tengu" });
des.object({ id = "corpse", x = 17, y = 5, montype = "floating eye" });
des.object({ id = "corpse", x = 18, y = 6, montype = "nurse" });
des.object({ id = "corpse", x = 19, y = 4, montype = "stalker" });
des.object({ id = "corpse", x = 20, y = 5, montype = "disenchanter" });
des.object({ id = "corpse", x = 21, y = 6, montype = "chickatrice" });
des.monster({ id = "ghoul", x = 8, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "baby purple worm", x = 8, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "ghoul", x = 9, y = 5, peaceful = 0, asleep = 0 });
