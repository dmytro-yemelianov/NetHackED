-- shop-broken-door (F202): the staging of shop-general with the door broken (D_BROKEN) instead of open.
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
des.door("broken", 3, 4);
des.finalize_level();
u.clear_inventory();
u.giveobj(obj.new("6000 gold pieces"));
