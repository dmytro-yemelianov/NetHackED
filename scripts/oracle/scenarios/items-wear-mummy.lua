-- items-wear-mummy: a human mummy and a gnome mummy with their wrapping, a kobold mummy and a ghoul without; more wrapping on the floor;
-- (m_dowear, mummy wrapping, can_wear_arm)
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
des.object({ id = "mummy wrapping", x = 11, y = 5 });
des.object({ id = "mummy wrapping", x = 13, y = 4, buc = "cursed" });
des.object({ id = "elven mithril-coat", x = 15, y = 5 });
des.object({ id = "dwarvish iron helm", x = 16, y = 5 });
des.monster({ id = "kobold mummy", x = 8, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome mummy", x = 8, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "human mummy", x = 8, y = 5, peaceful = 0, asleep = 0 });
