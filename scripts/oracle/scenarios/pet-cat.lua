-- pet-cat: a kitten for 300 turns in a room with food, a cursed dagger and a cursed tripe ration in its way and three hostile monsters;
-- the cat's moves (dog_goal, dog_move, cursed_object_at)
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
des.object({ id = "tripe ration", x = 12, y = 4, buc = "uncursed" });
des.object({ id = "dagger", x = 14, y = 6, buc = "cursed" });
des.object({ id = "tripe ration", x = 15, y = 5, buc = "cursed" });
des.object({ id = "food ration", x = 18, y = 5, buc = "uncursed" });
des.object({ id = "tin", x = 20, y = 7, buc = "uncursed" });
des.object({ id = "scroll of identify", x = 10, y = 7, buc = "uncursed" });
des.object({ id = "corpse", x = 16, y = 4, montype = "newt" });
des.monster({ id = "jackal", x = 24, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 24, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "sewer rat", x = 24, y = 5, peaceful = 0, asleep = 0 });
