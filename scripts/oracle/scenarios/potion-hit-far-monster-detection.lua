--@include mgroom
-- potion-hit-far-monster-detection: monster detection thrown at distance 4: no vapour
u.giveobj(obj.new("uncursed potion of monster detection"));
des.monster({ id = "hill giant", x = 14, y = 5, asleep = 1, peaceful = 0 });
