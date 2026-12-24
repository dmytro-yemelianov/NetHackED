--@include mgroom
-- potion-saddle: a potion may strike the saddle
u.giveobj(obj.new("blessed potion of water"));
u.giveobj(obj.new("uncursed saddle"));
des.monster({ id = "pony", x = 11, y = 5, asleep = 0, peaceful = 1 });
