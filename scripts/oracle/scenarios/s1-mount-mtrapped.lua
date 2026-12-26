-- a mount in a trap
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end });
des.trap("bear", 11, 5);
