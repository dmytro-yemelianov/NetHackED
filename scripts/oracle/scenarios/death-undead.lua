-- death-undead: the hero kills a ring of eight kinds of zombie and then eight kinds of mummy, each with 1 hit point: they leave corpses of what they were (xkilled, corpse_chance, undead_to_corpse, zombie_form, mondead)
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
des.monster({ id = "kobold zombie", x = 7, y = 4, peaceful = 0, asleep = 1 });
des.monster({ id = "gnome zombie", x = 8, y = 4, peaceful = 0, asleep = 1 });
des.monster({ id = "orc zombie", x = 9, y = 4, peaceful = 0, asleep = 1 });
des.monster({ id = "dwarf zombie", x = 7, y = 5, peaceful = 0, asleep = 1 });
des.monster({ id = "elf zombie", x = 9, y = 5, peaceful = 0, asleep = 1 });
des.monster({ id = "human zombie", x = 7, y = 6, peaceful = 0, asleep = 1 });
des.monster({ id = "ettin zombie", x = 8, y = 6, peaceful = 0, asleep = 1 });
des.monster({ id = "giant zombie", x = 9, y = 6, peaceful = 0, asleep = 1 });

