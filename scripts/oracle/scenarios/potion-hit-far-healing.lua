--@include mgroom
-- potion-hit-far-healing: healing thrown at distance 4: no vapour
u.giveobj(obj.new("uncursed potion of healing"));
des.monster({ id = "hill giant", x = 14, y = 5, asleep = 1, peaceful = 0 });
