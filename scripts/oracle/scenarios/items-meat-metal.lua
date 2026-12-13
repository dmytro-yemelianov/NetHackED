-- items-meat-metal: a rock mole and a rust monster eat the metal objects lying in their way (meatmetal, m_consume_obj), a gnome ignores them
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
des.teleport_region({ region = {24,5,24,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.object({ id = "dagger", x = 10, y = 4, buc = "uncursed" });
des.object({ id = "iron chain", x = 11, y = 5 });
des.object({ id = "tin opener", x = 12, y = 4 });
des.object({ id = "long sword", x = 13, y = 6, buc = "cursed" });
des.object({ id = "gold piece", x = 14, y = 5 });
des.object({ id = "iron shoes", x = 15, y = 5 });
des.object({ id = "food ration", x = 16, y = 5 });
des.object({ id = "silver dagger", x = 17, y = 6 });
des.monster({ id = "rock mole", x = 8, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "rust monster", x = 8, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 8, y = 5, peaceful = 0, asleep = 0 });
