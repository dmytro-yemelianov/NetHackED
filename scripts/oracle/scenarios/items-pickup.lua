-- items-pickup: a lit room (x 6 to 22, y 3 to 7); the hero stands at (18,5).
-- A hostile dwarf at (8,5) has gold, three gems, a dagger and a food ration
-- lying in its way east.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-------------------
|.................|
|.................|
|.................|
|.................|
|.................|
-------------------]] });
des.region({ region = {1,1,17,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {18,5,18,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 120; u.uhpmax = 120;
des.gold({ x = 10, y = 5, amount = 40 });
des.object({ id = "ruby", x = 11, y = 5, buc = "uncursed" });
des.object({ id = "worthless piece of white glass", x = 11, y = 4, buc = "uncursed" });
des.object({ id = "emerald", x = 12, y = 5, buc = "uncursed" });
des.object({ id = "dagger", x = 13, y = 5, buc = "uncursed", spe = 0 });
des.object({ id = "food ration", x = 14, y = 6, buc = "uncursed" });
des.monster({ id = "dwarf", x = 8, y = 5, peaceful = 0, asleep = 0 });
