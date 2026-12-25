-- dismounting in a pit
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end });
des.trap("pit", 12, 5);
