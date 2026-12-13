-- walk-aggress: zombies and a ghoul-free room: a gnome zombie, a human zombie and an elf zombie among gnomes, dwarves, elves and a hobbit, and a purple worm next to a shrieker
-- (mm_aggression, mm_2way_aggression, zombie_maker, zombie_form, m_move_aggress, mattackm)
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
u.uhp = 1500; u.uhpmax = 1500;
des.monster({ id = "gnome zombie", x = 20, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "human zombie", x = 20, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "elf zombie", x = 22, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 18, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 18, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "hobbit", x = 18, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "Woodland-elf", x = 16, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "purple worm", x = 24, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "shrieker", x = 24, y = 7, peaceful = 0, asleep = 0 });
