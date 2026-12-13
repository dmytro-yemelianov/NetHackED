-- items-eat: the little dog of the start with food of every sort on the floor:
-- tripe, a corpse of a newt (dead), a food ration, an apple, a lichen corpse,
-- a tin; dog_eat, dogfood
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-------------------
|.................|
|.................|
|.................|
|.................|
|.................|
-------------------]] });
des.region({ region = {1,1,17,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.object({ id = "tripe ration", x = 10, y = 5, buc = "uncursed" });
des.object({ id = "corpse", montype = "newt", x = 11, y = 4 });
des.object({ id = "food ration", x = 12, y = 5, buc = "uncursed" });
des.object({ id = "apple", x = 13, y = 6, buc = "uncursed" });
des.object({ id = "corpse", montype = "lichen", x = 14, y = 4 });
des.object({ id = "tin", x = 15, y = 5, buc = "uncursed" });
