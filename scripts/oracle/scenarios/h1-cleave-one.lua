-- Cleaver sweeps three jackals
--@include mgroom
des.monster({ id = "hill giant", x = 11, y = 5, peaceful = 0, inventory = function() end });
des.monster({ id = "jackal", x = 11, y = 4, peaceful = 0, inventory = function() end });
des.monster({ id = "jackal", x = 11, y = 6, peaceful = 0, inventory = function() end });
u.giveobj(obj.new("uncursed battle-axe"));
