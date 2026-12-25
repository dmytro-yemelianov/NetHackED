--@include mgroom
-- potion-saddle-water: cursed water on a saddle
u.giveobj(obj.new("cursed potion of water"));
u.giveobj(obj.new("uncursed saddle"));
des.monster({ id = "pony", x = 11, y = 5, asleep = 0, peaceful = 1 });
