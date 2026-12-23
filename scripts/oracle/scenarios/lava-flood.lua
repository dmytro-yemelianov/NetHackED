-- lava-flood: a fire resistant hero digs a pit beside lava with things at her feet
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
u.giveobj(obj.new("uncursed ring of fire resistance"));
u.giveobj(obj.new("blessed +3 pick-axe"));
des.terrain(11,5,"L");
des.object("scroll of identify", 10, 5);
des.object("potion of healing", 10, 5);

