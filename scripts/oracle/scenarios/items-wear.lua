-- items-wear: a lit room (x 6 to 22, y 3 to 7); the hero stands at its east
-- end (18,5). A hostile hill orc at (8,5) has an orcish helm, an orcish
-- shield and an orcish chain mail lying on the squares of its way east.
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
des.object({ id = "orcish helm", x = 10, y = 5, buc = "uncursed", spe = 0 });
des.object({ id = "orcish shield", x = 11, y = 5, buc = "uncursed", spe = 0 });
des.object({ id = "orcish chain mail", x = 12, y = 4, buc = "uncursed", spe = 0 });
des.monster({ id = "hill orc", x = 8, y = 5, peaceful = 0, asleep = 0 });
