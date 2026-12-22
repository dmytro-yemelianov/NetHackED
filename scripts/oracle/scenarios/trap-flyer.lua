-- trap-flyer: the hero, wearing an amulet of flying, walks over a pit, a trap door and a bear trap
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
u.giveobj(obj.new("uncursed amulet of flying"));
des.trap({ type = "pit", x = 12, y = 5, seen = true, victim = false });
des.trap({ type = "trap door", x = 13, y = 5, seen = true, victim = false });
des.trap({ type = "bear", x = 14, y = 5, seen = true, victim = false });

