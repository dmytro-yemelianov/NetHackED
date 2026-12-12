-- unicorn-gems: hero at (10,5), the middle of a lit corridor three squares
-- long, on a level that no one teleports on. Everything else is turned to stone
-- after the level is made, so the two unicorns the script makes with
-- #wizgenesis stand at (9,5) and (11,5) and cannot get away. Empty pack, then
-- (a to f) pairs of gems and of glass.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "noteleport");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for x = 1, 79 do
  for y = 0, 20 do
    if y ~= 5 or x < 9 or x > 11 then des.terrain(x, y, " "); end
  end
end
u.clear_inventory();
for _, w in ipairs({ "2 uncursed rubies",
                     "2 uncursed worthless pieces of red glass",
                     "2 uncursed emeralds",
                     "2 uncursed worthless pieces of green glass",
                     "2 uncursed amethysts",
                     "2 uncursed worthless pieces of violet glass" }) do
  u.giveobj(obj.new(w));
end
