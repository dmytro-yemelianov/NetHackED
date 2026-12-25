-- a form does not cleave: hmonas swings Cleaver twice
--@include mgroom
des.monster({ id = "jackal", x = 11, y = 4, peaceful = 0, inventory = function() end });
des.monster({ id = "hill giant", x = 11, y = 5, peaceful = 0, inventory = function() end });
u.giveobj(obj.new("uncursed battle-axe"));
