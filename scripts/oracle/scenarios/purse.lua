-- purse: hero at (10,5) on a lit floor with 100 gold pieces and one thing for
-- each command that asks only when something fits (a to e: to wield, quaff,
-- eat, put on, wear), and 3 gold pieces on the floor three squares east of her.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for _, w in ipairs({ "100 gold pieces", "uncursed +0 dagger",
                     "uncursed potion of booze", "uncursed apple",
                     "uncursed ring of protection",
                     "uncursed +0 leather gloves" }) do
  u.giveobj(obj.new(w));
end
obj.new("3 gold pieces"):placeobj(u.ux + 3, u.uy);
