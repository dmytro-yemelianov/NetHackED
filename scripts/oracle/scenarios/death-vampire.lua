-- death-vampire: two vampires and two vampire lords with 2 hit points shift to bat and fog forms and are killed in them (vamprises, mondead of a shapeshifter)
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
des.monster({ id = "vampire", x = 9, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "vampire lord", x = 9, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "vampire", x = 9, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "vampire lord", x = 10, y = 5, peaceful = 0, asleep = 0 });
