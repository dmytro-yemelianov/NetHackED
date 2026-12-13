-- death-lifesaving: a hill orc wears an amulet of life saving and has 1 hit
-- point; the hero (at (8,5)) kills it: it is saved (lifesaved_monster), its
-- hit points are restored, the amulet is used up.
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
des.monster({ id = "hill orc", x = 9, y = 5, peaceful = 0, asleep = 0, hp = 1,
  inventory = function() des.object({ id = "amulet of life saving", buc = "uncursed" }); end });
