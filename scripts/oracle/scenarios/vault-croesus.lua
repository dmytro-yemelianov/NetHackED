-- vault-croesus: a closed vault of 2 x 2 squares (absolute x 19-20, y 3-4, no door,
-- made with des.region type "vault"; coordinates after des.map are relative to its
-- origin (18,2); every row of the map as wide as the longest) and a corridor ("#", x 30-33, y 3) that ends in floor (x 34-37, y 3); the
-- hero inside the vault with 5 gold pieces and 400 hit points. The branch
-- stairs are at (36,3) on that floor.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.map({ x = 18, y = 2, map = [[
----                
|..|        ####....
|..|                
----                
]] });
des.levregion({ region = {36,3,36,3}, region_islev = true, type = "branch" });
des.teleport_region({ region = {19,3,19,3}, region_islev = true, dir = "both" });
des.region({ region = {1,1, 2,2}, lit = 1, type = "vault", filled = 1 });
des.finalize_level();
u.clear_inventory();
u.giveobj(obj.new("5 gold pieces"));
u.uhpmax = 400;
u.uhp = 400;
