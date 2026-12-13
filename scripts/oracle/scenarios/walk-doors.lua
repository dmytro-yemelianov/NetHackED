-- walk-doors: a lit room (x 6 to 14, y 3 to 7) with four doors in its east
-- wall (closed, locked, open, broken), a corridor behind each, and a monster
-- in each corridor: a jackal (no hands), a hill orc, a giant rat, a dwarf.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
-----------
|.........|
|.........|
|.........|
|.........|
|.........|
-----------
           ]] });
des.region({ region = {1,1,9,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {7,5,7,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
for y = 3, 6 do
  for x = 16, 22 do des.terrain(x, y, "#"); end
end
des.door("closed", 15, 3);
des.door("locked", 15, 4);
des.door("open", 15, 5);
des.door("broken", 15, 6);
u.uhp = 120; u.uhpmax = 120;
des.monster({ id = "jackal", x = 17, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 17, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "giant rat", x = 17, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 17, y = 6, peaceful = 0, asleep = 0 });
