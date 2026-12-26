-- two leashes out, no third
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
des.monster({ id = "kitten", x = 9, y = 5, peaceful = 1, inventory = function() end });des.monster({ id = "pony", x = 10, y = 4, peaceful = 1, inventory = function() end });u.giveobj(obj.new("uncursed leash"));
u.giveobj(obj.new("uncursed leash"));
u.giveobj(obj.new("uncursed leash"));
