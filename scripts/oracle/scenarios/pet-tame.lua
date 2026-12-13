-- pet-tame: the hero throws a tripe ration at a jackal and at a hostile kitten, an apple at a pony, a food ration at a hostile little dog (tamedog, dogfood);
-- the tamed ones then follow her (dog_move)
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
u.giveobj(obj.new("uncursed tripe ration"));u.giveobj(obj.new("uncursed tripe ration"));u.giveobj(obj.new("uncursed tripe ration"));
u.giveobj(obj.new("uncursed apple"));u.giveobj(obj.new("uncursed apple"));
des.monster({ id = "jackal", x = 11, y = 5, peaceful = 0, asleep = 0 });
des.monster({ id = "kitten", x = 8, y = 3, peaceful = 0, asleep = 0 });
des.monster({ id = "pony", x = 8, y = 7, peaceful = 0, asleep = 0 });
des.monster({ id = "little dog", x = 14, y = 5, peaceful = 0, asleep = 0 });
