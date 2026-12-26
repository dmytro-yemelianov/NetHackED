-- several pets shift and appear
--@include mgroom
des.monster({ id = "little dog", x = 20, y = 5, peaceful = 1, inventory = function() end });des.monster({ id = "kitten", x = 22, y = 5, peaceful = 1, inventory = function() end });des.monster({ id = "pony", x = 24, y = 8, peaceful = 1, inventory = function() end });u.giveobj(obj.new("uncursed magic whistle"));
