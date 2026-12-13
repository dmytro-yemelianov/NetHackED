-- walk-hallu: the hero quaffs a potion of hallucination with monsters about: their names in the messages are random (rndmonnam, bogusmon, x_monnam)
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
u.giveobj(obj.new("uncursed potion of hallucination"));
des.monster({ id = "jackal", x = 10, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 10, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome lord", x = 11, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 12, y = 5, peaceful = 0, asleep = 0 });
