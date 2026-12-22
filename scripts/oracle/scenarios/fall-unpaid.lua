-- fall-unpaid: the hero takes a shop's dagger down a hole in its floor.
if u.depth == 2 then
  nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
  des.reset_level();
  des.level_flags("noflip");
  des.level_init({ style = "solidfill", fg = ".", lit = true });
  des.finalize_level();
else
  nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
  des.reset_level();
  des.level_flags("noflip", "nomongen");
  des.level_init({ style = "solidfill", fg = " ", lit = true });
des.terrain(70,18,".");
des.map({ x = 18, y = 2, map = [[
-------
|.....|
|.....|
|.....|
---+---
.......
]] });
des.teleport_region({ region = {20,3,20,3}, region_islev = true, dir = "both" });
des.levregion({ region = {70,18,70,18}, region_islev = true, type = "branch" });
des.region({ region = {1,1, 5,3}, lit = 1, type = "shop", filled = 1 });
des.door("open", 3, 4);
des.object({ id = "dagger", x = 2, y = 1, buc = "uncursed" });
des.trap({ type = "hole", x = 3, y = 1, victim = false });
  des.finalize_level();
  u.uhpmax = 900; u.uhp = 900;
  u.clear_inventory();
end
