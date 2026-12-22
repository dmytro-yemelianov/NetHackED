-- rb-empty: a rolling boulder trap whose path was blocked releases no boulder
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(3,4," ");des.terrain(4,4," ");des.terrain(5,4," ");des.terrain(6,4," ");des.terrain(7,4," ");des.terrain(8,4," ");des.terrain(9,4," ");des.terrain(10,4," ");des.terrain(11,4," ");des.terrain(12,4," ");des.terrain(13,4," ");des.terrain(14,4," ");des.terrain(15,4," ");des.terrain(16,4," ");des.terrain(17,4," ");des.terrain(18,4," ");des.terrain(19,4," ");des.terrain(20,4," ");des.terrain(21,4," ");des.terrain(22,4," ");
des.terrain(3,6," ");des.terrain(4,6," ");des.terrain(5,6," ");des.terrain(6,6," ");des.terrain(7,6," ");des.terrain(8,6," ");des.terrain(9,6," ");des.terrain(10,6," ");des.terrain(11,6," ");des.terrain(12,6," ");des.terrain(13,6," ");des.terrain(14,6," ");des.terrain(15,6," ");des.terrain(16,6," ");des.terrain(17,6," ");des.terrain(18,6," ");des.terrain(19,6," ");des.terrain(20,6," ");des.terrain(21,6," ");des.terrain(22,6," ");
des.terrain(3,5,".");des.terrain(4,5,".");des.terrain(5,5,".");des.terrain(6,5,".");des.terrain(7,5,".");des.terrain(8,5,".");des.terrain(9,5,".");des.terrain(10,5,".");des.terrain(11,5,".");des.terrain(12,5,".");des.terrain(13,5,".");des.terrain(14,5,".");des.terrain(15,5,".");des.terrain(16,5,".");des.terrain(17,5,".");des.terrain(18,5,".");des.terrain(19,5,".");des.terrain(20,5,".");des.terrain(21,5,".");des.terrain(22,5,".");
des.terrain(8,4,"|");des.terrain(8,6,"|");
des.door("closed", 8, 5);
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.trap({ type = "rolling boulder", x = 11, y = 5, launchfrom = { 18, 5 }, victim = false });

