-- not the one on the leash
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
des.monster({ id = "jackal", x = 9, y = 5, peaceful = 0, inventory = function() end });u.giveobj(obj.new("uncursed leash"));
