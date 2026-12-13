-- pet-abuse: a cell of three squares (x 6 to 8, y 4) with the hero on the middle
-- one and the little dog of the start on one of the others: `F` `l` or `F` `h` can only hit
-- the dog.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 3, map = [[
-----
|...|
-----]] });
des.region({ region = {1,1,3,1}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {7,4,7,4}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
