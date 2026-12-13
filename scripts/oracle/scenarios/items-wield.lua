-- items-wield: a lit room (x 6 to 22, y 3 to 7); the hero stands at (18,5).
-- A hostile hill orc and a hostile dwarf at the west end each carry weapons
-- they do not wield yet: they take one in hand as they come for her.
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
des.monster({ id = "hill orc", x = 8, y = 4, peaceful = 0, asleep = 0,
  inventory = function() des.object({ id = "orcish dagger" }); des.object({ id = "scimitar" }); end });
des.monster({ id = "dwarf", x = 8, y = 6, peaceful = 0, asleep = 0,
  inventory = function() des.object({ id = "dwarvish mattock" }); des.object({ id = "axe" }); des.object({ id = "dwarvish iron helm" }); end });
