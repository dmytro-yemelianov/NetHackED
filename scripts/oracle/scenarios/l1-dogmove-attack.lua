-- a leashed pet and a foe out of reach
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
des.monster({ id = "newt", x = 17, y = 5, peaceful = 0, inventory = function() end });u.giveobj(obj.new("uncursed leash"));
