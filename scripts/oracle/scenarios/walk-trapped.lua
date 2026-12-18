-- walk-trapped: a bear trap, a pit, a squeaky board and a web in the room, a hill orc, a jackal, a gnome and a giant spider walking over them;
-- some of the monsters have seen such traps (mtrapseen) and some not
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
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.trap("bear", 12, 5);
des.trap("pit", 14, 4);
des.trap("board", 16, 6);
des.trap("web", 18, 3);
des.trap("pit", 20, 5);
des.monster({ id = "hill orc", x = 22, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 22, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome", x = 22, y = 7, peaceful = 0, asleep = 0 });
des.monster({ id = "giant spider", x = 24, y = 4, peaceful = 0, asleep = 0 });
