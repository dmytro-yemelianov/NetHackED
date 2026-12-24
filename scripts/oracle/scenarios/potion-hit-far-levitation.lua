--@include mgroom
-- potion-hit-far-levitation: levitation thrown at distance 4: no vapour
u.giveobj(obj.new("uncursed potion of levitation"));
des.monster({ id = "hill giant", x = 14, y = 5, asleep = 1, peaceful = 0 });
