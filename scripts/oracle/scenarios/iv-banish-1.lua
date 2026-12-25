-- Demonbane banishes water demon
--@include mgroom
u.giveobj(obj.new("silver mace"));
des.monster({ id = "water demon", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
