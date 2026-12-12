-- cloak-mr-touch: hero at (10,5), the west end of a lit corridor that runs
-- east along row 5 to (30,5), with 2000 hit points and an uncursed +0
-- cloak of magic resistance. Everything else is turned to stone after the
-- level is made, so the monster the script makes with #wizgenesis can only
-- stand at (11,5).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for x = 1, 79 do
  for y = 0, 20 do
    if y ~= 5 or x < 10 or x > 30 then des.terrain(x, y, " "); end
  end
end
u.uhpmax = 2000;
u.uhp = 2000;
u.giveobj(obj.new("uncursed +0 cloak of magic resistance"));
