--@include mgroom
-- potion-hit-far-polymorph: polymorph thrown at distance 4: no vapour
u.giveobj(obj.new("uncursed potion of polymorph"));
des.monster({ id = "hill giant", x = 14, y = 5, asleep = 1, peaceful = 0 });
