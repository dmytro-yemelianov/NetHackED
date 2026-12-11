-- die-jackal-dywypi: hero at (10,5) on a lit floor with 2 hit points. With
-- mongen off des.monster() makes nothing, so the script adds the jackal
-- with #wizgenesis, which C places next to the hero.
nh.debug_flags({ mongen = false, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {10,5,10,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 2;
