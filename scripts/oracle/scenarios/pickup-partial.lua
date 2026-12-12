-- pickup-partial: hero at (10,5) on a lit floor with the Valkyrie's kit and,
-- under her, a stack of 300 daggers (3,000 weight units: more than she can
-- lift whole).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
obj.new("300 uncursed +0 daggers"):placeobj(10, 5);
