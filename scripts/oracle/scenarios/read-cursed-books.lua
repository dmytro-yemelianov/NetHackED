-- read-cursed-books: hero at (10,5) on a lit floor, alone, with three cursed
-- spellbooks of level 7, whose `cursed_book` rolls rn2(7).
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.clear_inventory();
for i = 1, 3 do u.giveobj(obj.new("cursed spellbook of finger of death")); end
u.uhpmax = 90;
u.uhp = 90;
