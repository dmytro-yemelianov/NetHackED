-- sleep gas takes the steed
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end });
des.trap("sleep gas", 12, 5);
