-- pet-beg: a tame little dog and a tame kitten, hungry beyond weak, in the dark room out of the hero's sight but in line with her: they beg (dog_hunger, beg, domonnoise, whimper)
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
des.region({ region = {1,1,19,5}, lit = 0, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "little dog", x = 15, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "kitten", x = 15, y = 3, peaceful = 0, asleep = 0 });

