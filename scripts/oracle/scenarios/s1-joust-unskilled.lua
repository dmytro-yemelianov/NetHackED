-- a lance without skill
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end });
des.monster({ id = "hill giant", x = 12, y = 5, peaceful = 0, inventory = function() end });u.giveobj(obj.new("uncursed lance"));
