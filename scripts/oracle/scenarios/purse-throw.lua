-- purse-throw: hero at (10,5), the middle of a lit corridor three squares
-- long, with 5000 gold pieces, a helmet and hit points enough for a soldier.
-- Everything else is turned to stone after the level is made, so what the
-- script makes with #wizgenesis stands at (9,5) and (11,5).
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
u.uhpmax = 500;
u.uhp = 500;
u.clear_inventory();
for _, w in ipairs({ "5000 gold pieces", "uncursed +0 dwarvish iron helm" }) do
  u.giveobj(obj.new(w));
end
