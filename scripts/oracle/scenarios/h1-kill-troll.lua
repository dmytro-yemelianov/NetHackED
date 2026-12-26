-- a troll killed by Trollsbane stays dead
--@include mgroom
des.monster({ id = "troll", x = 11, y = 5, peaceful = 0, inventory = function() end });
u.giveobj(obj.new("uncursed morning star"));
