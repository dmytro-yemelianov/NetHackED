-- sight-maze: a lit maze of 10 by 5 cells (21 by 11 squares), fixed text
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------
|.|.................|
-.-.---------------.-
|.|.........|.......|
-.-----------.-----.-
|...|.......|.|...|.|
---.-.-----.-.---.-.-
|.|...|.....|...|.|.|
-.-----.-------.-.-.-
|...............|...|
---------------------]] });
des.region({ region = {0,0,20,10}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {6,3,6,3}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
