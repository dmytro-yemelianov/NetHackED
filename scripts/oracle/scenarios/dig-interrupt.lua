-- dig-interrupt: a hill orc interrupts the hero's digging; she digs on
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
u.clear_inventory();
u.giveobj(obj.new("blessed +3 pick-axe"));
des.terrain(11,4,"|");des.terrain(11,5,"|");des.terrain(11,6,"|");
des.terrain(8,5,".");des.terrain(9,5,".");
des.monster({ id = "newt", x = 9, y = 5, peaceful = 0, asleep = 0 });

