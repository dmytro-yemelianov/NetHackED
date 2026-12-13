-- walk-lamp: the hero carries a lit oil lamp in a dark room; monsters come for her; the light source lights squares around her (do_light_sources, do_clear_area)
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
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
u.giveobj(obj.new("uncursed oil lamp"));
des.monster({ id = "jackal", x = 20, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 20, y = 7, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome lord", x = 22, y = 5, peaceful = 0, asleep = 0 });
