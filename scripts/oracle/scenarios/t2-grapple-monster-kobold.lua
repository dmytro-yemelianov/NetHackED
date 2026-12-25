-- hooking a kobold
--@include mgroom
des.monster({ id = "kobold", x = 12, y = 5, peaceful = 0, inventory = function() end });u.giveobj(obj.new("uncursed grappling hook"));
