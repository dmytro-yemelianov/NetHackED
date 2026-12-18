-- pet-swap: the hero walks into her tame little dog and kitten and swaps places with them, again and back (domove_swap_with_pet, dog_move)
nh.debug_flags({ mongen = true, hunger = false, overwrite_stairs = true });
des.reset_level();
des.level_flags("noflip", "nomongen");
des.level_init({ style = "solidfill", fg = " ", lit = false });
des.map({ x = 5, y = 2, map = [[
---------------------
|...................|
|...................|
|...................|
|...................|
|...................|
---------------------]] });
des.region({ region = {1,1,19,5}, lit = 1, type = "ordinary", irregular = false });
des.teleport_region({ region = {8,5,8,5}, region_islev = true, dir = "both" });
des.finalize_level();
for k, v in pairs(nh.stairways()) do des.terrain(v.x, v.y, "."); end
u.uhp = 900; u.uhpmax = 900;
des.monster({ id = "little dog", x = 9, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "kitten", x = 7, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "jackal", x = 16, y = 3, peaceful = 0, asleep = 0 });

