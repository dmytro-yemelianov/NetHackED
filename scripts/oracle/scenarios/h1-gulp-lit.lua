-- a fog cloud snuffs the target's lamp
--@include mgroom
des.monster({ id = "gnome", x = 11, y = 5, peaceful = 0, inventory = function() des.object({ id = "oil lamp", lit = true }); end });
