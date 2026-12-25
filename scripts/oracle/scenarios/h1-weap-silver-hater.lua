-- a form that hates silver keeps its main weapon
--@include mgroom
des.monster({ id = "hill giant", x = 11, y = 5, peaceful = 0, inventory = function() end });
u.giveobj(obj.new("uncursed long sword"));
u.giveobj(obj.new("uncursed silver saber"));
