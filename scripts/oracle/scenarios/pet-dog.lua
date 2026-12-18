-- pet-dog: a lit room of 25 by 7 (x 6 to 30, y 3 to 9) with food and objects
-- on the floor and three hostile monsters at its east end; the hero stands at
-- (8,6). The little dog of the start (@pet dog) is with her.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------------
|.........................|
|.........................|
|.........................|
|.........................|
|.........................|
|.........................|
|.........................|
---------------------------]] });
des.region({ region = {1,1,25,7}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,6,8,6}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.object({ id = "tripe ration", x = 12, y = 4, buc = "uncursed" });
des.object({ id = "apple", x = 15, y = 8, buc = "uncursed" });
des.object({ id = "food ration", x = 18, y = 5, buc = "uncursed" });
des.object({ id = "dagger", x = 14, y = 6, buc = "cursed" });
des.object({ id = "scroll of identify", x = 10, y = 8, buc = "uncursed" });
des.object({ id = "tin", x = 20, y = 7, buc = "uncursed" });
des.monster({ id = "jackal", x = 28, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 28, y = 8, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 29, y = 6, peaceful = 0, asleep = 0 });
