-- a nymph takes a worn suit
--@include mgroom
des.monster({ id = "orc", x = 11, y = 5, peaceful = 0, inventory = function() des.object("ring mail"); des.object("food ration"); end });
