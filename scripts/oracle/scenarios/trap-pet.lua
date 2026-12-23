-- trap-pet: a little dog walks about pits, boards and arrow traps beside the hero
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.trap({ type = "board", x = 9, y = 4, victim = false });
des.trap({ type = "pit", x = 11, y = 4, victim = false });
des.trap({ type = "arrow", x = 9, y = 6, victim = false });
des.trap({ type = "board", x = 11, y = 6, victim = false });
des.trap({ type = "pit", x = 12, y = 5, victim = false });
des.trap({ type = "dart", x = 8, y = 5, victim = false });

