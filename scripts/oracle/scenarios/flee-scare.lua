-- flee-scare: a lit room (x 6 to 22, y 3 to 7); the hero stands at (8,5) on a
-- scroll of scare monster (a fresh one: not picked up); a jackal, a dwarf, a
-- hill orc and a soldier ant come for her; the scroll scares them off her
-- square (onscary), and a gnome lord set to 1 hit point flees (script item monset) (monflee).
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
des.object({ id = "scroll of scare monster", x = 8, y = 5, buc = "uncursed" });
des.monster({ id = "jackal", x = 15, y = 4, peaceful = 0, asleep = 0 });
des.monster({ id = "dwarf", x = 15, y = 6, peaceful = 0, asleep = 0 });
des.monster({ id = "hill orc", x = 18, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "soldier ant", x = 20, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "gnome lord", x = 12, y = 5, peaceful = 0, asleep = 0 });
