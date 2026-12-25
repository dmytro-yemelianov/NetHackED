-- make invisible zapped down at the steed
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed wand of make invisible"));
