-- wish-djinni-scared: hero at (10,5) in the middle of a lit floor of 7 by 7 in
-- solid rock, a scroll of scare monster on each of its other squares, and a
-- blessed magic lamp added last. No square of the map is good for a djinni
-- until makemon tries again without GP_CHECKSCARY.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = true });
-- des.* counts columns from 0 and the map from 1: its 9 is the hero's 10
des.terrain(selection.area(6,2,12,8), ".");
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
for x = 6, 12 do
  for y = 2, 8 do
    if x ~= 9 or y ~= 5 then
      des.object({ id = "scroll of scare monster", x = x, y = y, buc = "uncursed" });
    end
  end
end
des.finalize_level();
u.giveobj(obj.new("blessed magic lamp"));
-- a farlook names the square
nh.parse_config("OPTIONS=autodescribe,whatis_coord:map");
