-- Demonbane banishes marilith, imp
--@include mgroom
u.giveobj(obj.new("silver mace"));
des.monster({ id = "marilith", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
des.monster({ id = "imp", coord = {14,5}, peaceful=false, asleep=false, keep_default_invent=false });
