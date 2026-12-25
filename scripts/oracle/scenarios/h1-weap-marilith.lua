-- a marilith with two swords and claws
--@include mgroom
des.monster({ id = "hill giant", x = 11, y = 5, peaceful = 0, inventory = function() end });
u.giveobj(obj.new("uncursed long sword"));
u.giveobj(obj.new("uncursed short sword"));
