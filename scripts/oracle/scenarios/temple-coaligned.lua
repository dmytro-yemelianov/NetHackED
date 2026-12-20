-- temple-coaligned: the hero enters a temple of her own alignment
-- A temple of 5 x 3 squares (absolute x 19-23, y 3-5) with its door open at (21,6)
-- in the south wall, floor below it, a neutral altar at (21,4) (des.altar, type
-- shrine: C makes the priest, priestini, for it); coordinates after des.map are
-- relative to its origin (18,2). The hero (neutral) at (21,9) with 3000 gold
-- pieces and 400 hit points. The branch stairs are beside her.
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
des.region({ region = {1,1, 5,3}, lit = 1, type = "temple", filled = 1 });
des.altar({ x = 3, y = 2, align = "neutral", type = "shrine" });
des.door("open", 3, 4);
des.finalize_level();
u.clear_inventory();
u.giveobj(obj.new("3000 gold pieces"));
u.uhpmax = 400;
u.uhp = 400;
