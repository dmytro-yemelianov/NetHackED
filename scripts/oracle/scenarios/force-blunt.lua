-- force-blunt: the hero forces a box with a mace and breaks what is in it
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
u.clear_inventory();
u.giveobj(obj.new("uncursed mace"));
des.object({ id = "large box", x = 10, y = 5, locked = true, trapped = false, contents = function() des.object("potion of healing"); des.object("potion of healing"); des.object("dagger"); end });

