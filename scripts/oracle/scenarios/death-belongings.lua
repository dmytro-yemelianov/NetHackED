-- death-belongings: a lit room (x 6 to 22, y 3 to 7); the hero (Valkyrie,
-- long sword) at (8,5); a dwarf with a pack (mattock, iron helm, iron shoes,
-- a pick-axe, gold), a hill orc with armor and a bag of gems (a sack), and a
-- jackal come for her; they stand next to her (east, north-east, south-east).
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
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 300; u.uhpmax = 300;
des.monster({ id = "dwarf", x = 9, y = 5, peaceful = 0, asleep = 0,
  inventory = function() des.object({ id = "dwarvish mattock" }); des.object({ id = "dwarvish iron helm" }); des.object({ id = "iron shoes" }); des.object({ id = "pick-axe" }); des.gold({ amount = 25 }); end });
des.monster({ id = "hill orc", x = 9, y = 4, peaceful = 0, asleep = 0,
  inventory = function() des.object({ id = "orcish helm" }); des.object({ id = "orcish shield" }); des.object({ id = "sack" }); des.object({ id = "ruby" }); end });
des.monster({ id = "jackal", x = 9, y = 6, peaceful = 0, asleep = 0 });
