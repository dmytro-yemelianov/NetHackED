-- ice-melt-object: ice with a scroll and a potion on it melts under the hero's eyes
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.terrain(11,5,"I");
des.object("scroll of identify", 11, 5);
des.object("potion of healing", 11, 5);
nh.start_timer_at(11,5,"melt-ice",4);

