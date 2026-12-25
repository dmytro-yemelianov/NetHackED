-- a teleport scroll moves steed and rider
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("blessed scroll of teleportation"));
