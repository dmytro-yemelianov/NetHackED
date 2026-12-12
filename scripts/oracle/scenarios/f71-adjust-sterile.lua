-- f71-adjust-sterile: hero at (10,5) on a lit floor with a pack of all 52 letters:
-- `a` is a stack of 5 garter snake eggs (their hatch timer is stopped: they never hatch) and `b` to
-- `Z` are 51 fortune cookies, each with its own name so that none merges.
-- No random monster is made (nomongen) but a hatching egg still may.
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
local eggs = obj.new("5 garter snake eggs");
eggs:stop_timer("hatch-egg");
u.giveobj(eggs);
for i = 1, 51 do
  u.giveobj(obj.new(string.format("fortune cookie named c%02d", i)));
end
