-- a cockatrice corpse petrifies the thief
--@include mgroom
des.monster({ id = "gnome", x = 11, y = 5, peaceful = 0, inventory = function() des.object({ id = "corpse", montype = "cockatrice" }); end });
