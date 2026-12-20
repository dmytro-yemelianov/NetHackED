-- shop-teleport: the hero carries a scroll of teleportation and a lot of life (the staging of shop-general, a general store) of 5 x 3 squares (x 19-23, y 3-5, absolute) with
-- its door at (21,6) in the south wall, staged with des.region({ type = "shop" })
-- as dat/minetn-*.lua does (coordinates after des.map are relative to its
-- origin (18,2)); floor below it; the hero at (21,9), three squares from the
-- door, empty pack but 6000 gold pieces; the branch stairs beside her, so no
-- stairs in the shop. Random generation is off by the level flag.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.map({ x = 18, y = 2, map = [[
-------
|.....|
|.....|
|.....|
---+---
.......
.......
.......
]] });
des.levregion({ region = {24,9,24,9}, region_islev = true, type = "branch" });
des.teleport_region({ region = {21,9,21,9}, region_islev = true, dir = "both" });
des.region({ region = {1,1, 5,3}, lit = 1, type = "shop", filled = 1 });
des.door("open", 3, 4);
des.finalize_level();
u.clear_inventory();
u.giveobj(obj.new("6000 gold pieces"));
u.giveobj(obj.new("uncursed scroll of teleportation"));
u.uhpmax = 400;
u.uhp = 400;
