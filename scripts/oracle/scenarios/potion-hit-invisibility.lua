--@include mgroom
-- potion-hit-invisibility: invisibility thrown at an adjacent monster (potionhit, potionbreathe)
u.giveobj(obj.new("uncursed potion of invisibility"));
des.monster({ id = "hill giant", x = 11, y = 5, asleep = 1, peaceful = 0 });
