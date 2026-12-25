-- a leashed pet over a cursed thing
--@include mgroom
des.monster({ id = "little dog", x = 11, y = 5, peaceful = 1, inventory = function() end });
u.giveobj(obj.new("uncursed leash"));
des.object({ id = "dagger", buc = "cursed", x = 12, y = 5 });
