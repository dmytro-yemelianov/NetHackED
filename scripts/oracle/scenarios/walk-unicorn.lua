-- walk-unicorn: a white, a black and a gray unicorn awake in a lit room with the hero (a neutral Valkyrie);
-- unicorns keep out of line with her and teleport away (is_unicorn in m_move)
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
u.uhp = 600; u.uhpmax = 600;
des.monster({ id = "white unicorn", x = 20, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "black unicorn", x = 20, y = 7, peaceful = 0, asleep = 0 });
des.monster({ id = "gray unicorn", x = 22, y = 5, peaceful = 0, asleep = 0 });
