-- dig-shop-wall: the hero digs through the wall of a general store and leaves it (pay_for_damage).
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
des.teleport_region({ region = {20,7,20,7}, region_islev = true, dir = "both" });
des.region({ region = {1,1, 5,3}, lit = 1, type = "shop", filled = 1 });
des.door("open", 3, 4);
des.finalize_level();
u.uhpmax = 900; u.uhp = 900;
u.clear_inventory();
u.giveobj(obj.new("blessed +3 pick-axe"));
u.giveobj(obj.new("600 gold pieces"));
u.giveobj(obj.new("uncursed wand of digging"));
