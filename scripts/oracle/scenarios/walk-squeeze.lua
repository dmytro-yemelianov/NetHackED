-- walk-squeeze: a tight diagonal gap (two rock corners) between two halves of a room; a dwarf lord carrying plate mail, a mattock and iron shoes (over 600 weight),
-- a hill giant (too big) and a gnome try to get through it to the hero (cant_squeeze_thru, stuff_prevents_passage, bigmonst)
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
des.terrain(15,5,"-");des.terrain(15,6,"-");des.terrain(15,3,"-");des.terrain(15,4,"-");des.terrain(15,7,"-");des.terrain(15,5,".");
des.terrain(14,5,"-");des.terrain(16,5,"-");des.terrain(14,4,".");des.terrain(16,6,".");
des.monster({ id = "dwarf lord", x = 20, y = 4, peaceful = 0, asleep = 0, inventory = function() des.object({ id = "plate mail" }); des.object({ id = "dwarvish mattock" }); des.object({ id = "iron shoes" }); des.object({ id = "pick-axe" }); des.object({ id = "long sword" }); des.object({ id = "two-handed sword" }); des.object({ id = "iron chain" }); des.object({ id = "iron chain" }); des.object({ id = "iron chain" }); des.object({ id = "iron chain" }); des.object({ id = "iron chain" }); end });
des.monster({ id = "hill giant", x = 20, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 21, y = 5, peaceful = 0, asleep = 0 });
