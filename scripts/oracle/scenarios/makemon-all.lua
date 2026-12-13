-- makemon-all: a lit open level without walls, the hero in the top left
-- corner. Nothing is made here: the script calls makemon (item `mkmon`) for
-- every species, one at a time, at a place of a grid (company comes with it).
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = ".", lit = true });
des.teleport_region({ region = {1,1,1,1}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 80; u.uhpmax = 80;
