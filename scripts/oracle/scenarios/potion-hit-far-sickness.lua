--@include mgroom
-- potion-hit-far-sickness: sickness thrown at distance 4: no vapour
u.giveobj(obj.new("uncursed potion of sickness"));
des.monster({ id = "hill giant", x = 14, y = 5, asleep = 1, peaceful = 0 });
