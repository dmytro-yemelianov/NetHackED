-- O1 (M6c): a moat crossed by one drawbridge. The span is (11,5), the
-- portcullis (12,5); the file that includes this sets BRIDGE ("open" or
-- "closed"), HX,HY (the hero) and WAND.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
des.map({ x = 5, y = 2, map = [[
-----------------
|.....}|........|
|.....}|........|
|.....}|........|
|.....}|........|
|.....}|........|
-----------------]] });
des.region({ region = {0,0,16,6}, lit = 1, type = "ordinary" });
des.drawbridge({ x = 6, y = 3, dir = "east", state = BRIDGE });
des.teleport_region({ region = {HX,HY,HX,HY}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhpmax = 900; u.uhp = 900;
u.clear_inventory();
u.giveobj(obj.new("uncursed wand of " .. WAND));
