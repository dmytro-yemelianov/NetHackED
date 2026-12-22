-- water-drown: the ice under the hero melts in the middle of a lake: no square to crawl to
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.terrain(9,4,"}");des.terrain(9,5,"}");des.terrain(9,6,"}");des.terrain(10,4,"}");des.terrain(10,6,"}");des.terrain(11,4,"}");des.terrain(11,5,"}");des.terrain(11,6,"}");
des.terrain(10,5,"I");
nh.start_timer_at(10,5,"melt-ice",4);

