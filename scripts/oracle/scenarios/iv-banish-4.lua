-- Demonbane banishes Juiblex, balrog
--@include mgroom
u.giveobj(obj.new("silver mace"));
des.monster({ id = "Juiblex", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
des.monster({ id = "balrog", coord = {14,5}, peaceful=false, asleep=false, keep_default_invent=false });
