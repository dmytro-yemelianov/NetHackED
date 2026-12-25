-- a welded weapon
--@include mgroom
des.monster({ id = "dwarf", x = 11, y = 5, peaceful = 0, inventory = function() des.object({ id = "long sword", buc = "cursed" }) end });u.giveobj(obj.new("uncursed bullwhip"));
