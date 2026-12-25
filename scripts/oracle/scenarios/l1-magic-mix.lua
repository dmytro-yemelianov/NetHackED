-- one shifts and others appear
--@include mgroom
des.monster({ id = "little dog", x = 13, y = 5, peaceful = 1, inventory = function() end });des.monster({ id = "kitten", x = 20, y = 5, peaceful = 1, inventory = function() end });des.monster({ id = "pony", x = 20, y = 8, peaceful = 1, inventory = function() end });for y=0,20 do des.terrain(18,y,"|") end
u.giveobj(obj.new("uncursed magic whistle"));
