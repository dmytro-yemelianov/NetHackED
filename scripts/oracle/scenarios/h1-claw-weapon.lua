-- a claw form with a weapon swings it first
--@include mgroom
des.monster({ id = "hill giant", x = 11, y = 5, peaceful = 0, inventory = function() end });
u.giveobj(obj.new("uncursed dagger"));
