-- items-wear-magic: monsters wear cloaks of invisibility, displacement and magic resistance, gauntlets of power, levitation boots (not cursed), an amulet of reflection,
-- a shield of reflection, elven boots and speed boots: what update_mon_extrinsics and mon_set_minvis make of them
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
des.object({ id = "cloak of invisibility", x = 10, y = 4 });
des.object({ id = "cloak of displacement", x = 11, y = 5 });
des.object({ id = "cloak of magic resistance", x = 12, y = 6 });
des.object({ id = "gauntlets of power", x = 13, y = 4 });
des.object({ id = "levitation boots", x = 14, y = 5 });
des.object({ id = "amulet of reflection", x = 15, y = 6 });
des.object({ id = "helmet", x = 16, y = 4 });
des.object({ id = "elven boots", x = 17, y = 5 });
des.object({ id = "dwarvish iron helm", x = 18, y = 6 });
des.object({ id = "shield of reflection", x = 19, y = 4 });
des.object({ id = "gauntlets of fumbling", x = 20, y = 5, buc = "cursed" });
des.object({ id = "speed boots", x = 21, y = 6, buc = "uncursed" });
des.object({ id = "amulet of life saving", x = 22, y = 4 });
des.monster({ id = "hobbit", x = 8, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome lord", x = 8, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 9, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 9, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "Woodland-elf", x = 9, y = 7, peaceful = 0, asleep = 0 });
