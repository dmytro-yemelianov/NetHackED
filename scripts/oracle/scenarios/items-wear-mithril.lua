-- items-wear-mithril: a hobbit and a gnome lord and a dwarf come over armor on the floor: an elven mithril-coat, a cursed dwarvish iron helm, a dwarvish cloak over
-- a plate mail, speed boots, a cursed pair of levitation boots (m_dowear_type, which_armor, mon_adjust_speed, update_mon_extrinsics)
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
des.teleport_region({ region = {24,5,24,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.object({ id = "elven mithril-coat", x = 10, y = 5, buc = "uncursed" });
des.object({ id = "dwarvish iron helm", x = 11, y = 4, buc = "cursed" });
des.object({ id = "plate mail", x = 12, y = 5, buc = "uncursed" });
des.object({ id = "dwarvish cloak", x = 13, y = 6, buc = "uncursed" });
des.object({ id = "speed boots", x = 14, y = 5, buc = "uncursed" });
des.object({ id = "levitation boots", x = 15, y = 4, buc = "cursed" });
des.object({ id = "small shield", x = 16, y = 5, buc = "uncursed" });
des.object({ id = "leather gloves", x = 17, y = 6, buc = "uncursed" });
des.object({ id = "orcish helm", x = 18, y = 5, buc = "uncursed" });
des.object({ id = "elven cloak", x = 19, y = 4, buc = "uncursed" });
des.monster({ id = "hobbit", x = 8, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome lord", x = 8, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 8, y = 5, peaceful = 0, asleep = 0 });
