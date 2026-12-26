-- fumbling, she may not get the weapon
--@include mgroom
des.monster({ id = "dwarf", x = 11, y = 5, peaceful = 0, inventory = function() des.object("dagger") end });u.giveobj(obj.new("uncursed bullwhip"));
