-- enhance: a Ranger at (10,5), the west end of a lit corridor three squares
-- long, (10,5) to (12,5), with 500 hit points and an uncursed +0 spear (her
-- kit is a-f, so the spear is g; she starts unskilled in spear). Everything
-- else is turned to stone after the level is made, so the two monsters the
-- script makes with #wizgenesis stand at (11,5) and (12,5) and cannot get
-- away. The script raises her to level 14 before this file runs.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for x = 1, 79 do
  for y = 0, 20 do
    if y ~= 5 or x < 10 or x > 12 then des.terrain(x, y, " "); end
  end
end
u.uhpmax = 500;
u.uhp = 500;
u.giveobj(obj.new("uncursed +0 spear"));
