-- a nymph steals from a gnome
--@include mgroom
des.monster({ id = "gnome", x = 11, y = 5, peaceful = 0, inventory = function() des.object("dagger"); des.object("food ration"); end });
