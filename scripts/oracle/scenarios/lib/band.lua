-- O1 (M6c): a lit room with a hero at (10,7), a snake, a water nymph, a
-- soldier and a jackal asleep or awake about her; the file that includes this
-- sets OBJ (the instrument, the last thing she carries).
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----------------------
|.....................|
|.....................|
|.....................|
|.....................|
|.....................|
|.....................|
|.....................|
|.....................|
-----------------------]] });
des.region({ region = {1,1,21,8}, lit = 1, type = "ordinary" });
des.teleport_region({ region = {10,7,10,7}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
u.clear_inventory();
des.monster({ id = "snake", x = 13, y = 7, peaceful = 0, asleep = 0 });
des.monster({ id = "water nymph", x = 7, y = 4, peaceful = 0, asleep = 1 });
des.monster({ id = "soldier", x = 16, y = 4, peaceful = 0, asleep = 1 });
des.monster({ id = "jackal", x = 9, y = 5, peaceful = 0, asleep = 1 });
u.giveobj(obj.new(OBJ));
