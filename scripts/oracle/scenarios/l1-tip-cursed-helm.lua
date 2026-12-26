-- a cursed helm will not come off him
--@include mgroom
des.monster({ id = "orc", x = 11, y = 5, peaceful = 1, inventory = function() des.object({ id = "orcish helm", buc = "cursed" }) end });
u.giveobj(obj.new("uncursed fedora"));
