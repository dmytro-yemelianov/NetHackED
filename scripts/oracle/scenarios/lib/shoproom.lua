-- shoproom(shop_type, door_state): the kit's shop of 5 x 3 squares (absolute x
-- 19-23, y 3-5), its door at (21,6) in the south wall, three rows of floor below
-- it (y 7-9, x 18-24), stone elsewhere; the branch stairs at (24,9) and the hero
-- at (21,9). Coordinates after des.map are relative to its origin (18,2).
-- `shop_object(name, x, y)` puts an object at an absolute square.
function shoproom(shop_type, door_state)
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
  des.region({ region = {1,1, 5,3}, lit = 1, type = shop_type, filled = 1 });
  des.door(door_state, 3, 4);
end
function shop_object(name, x, y)
  des.object({ id = name, x = x - 18, y = y - 2, buc = "uncursed" });
end
