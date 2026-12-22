-- unt-grateful: the hero frees a hill orc from a bear trap and it is grateful
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.terrain(8,4," ");des.terrain(9,4," ");des.terrain(10,4," ");des.terrain(11,4," ");des.terrain(12,4," ");des.terrain(13,4," ");des.terrain(14,4," ");
des.terrain(8,6," ");des.terrain(9,6," ");des.terrain(10,6," ");des.terrain(11,6," ");des.terrain(12,6," ");des.terrain(13,6," ");des.terrain(14,6," ");
des.terrain(8,5,".");des.terrain(9,5,".");des.terrain(10,5,".");des.terrain(11,5,".");des.terrain(12,5,".");des.terrain(13,5,".");des.terrain(14,5,".");
des.terrain(70,18,".");des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
des.trap({ type = "bear", x = 11, y = 5, victim = false, seen = true, spider_on_web = false });
des.monster({ id = "hill orc", x = 12, y = 5, peaceful = 0, asleep = 0 });

