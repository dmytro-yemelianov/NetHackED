-- unicorn-leaves: hero at (10,5), the west end of a lit corridor from (10,5)
-- to (45,5). Everything else is turned to stone after the level is made, so
-- the unicorn the script makes with #wizgenesis stands at (11,5), and one that
-- teleports arrives in the corridor, in her sight or not. An unknown ruby.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for x = 1, 79 do
  for y = 0, 20 do
    if y ~= 5 or x < 10 or x > 45 then des.terrain(x, y, " "); end
  end
end
u.clear_inventory();
u.giveobj(obj.new("uncursed ruby"));
