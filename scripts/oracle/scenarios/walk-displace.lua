-- walk-displace: a displacer beast swaps places with the jackals and gnomes in its way to the hero (should_displace, undesirable_disp, mdisplacem), a trap it knows lies behind one of them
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
des.trap("pit", 17, 5);
des.monster({ id = "displacer beast", x = 22, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 19, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 19, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 19, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 18, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "newt", x = 20, y = 5, peaceful = 0, asleep = 0 });
