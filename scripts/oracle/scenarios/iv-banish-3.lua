-- Demonbane banishes Orcus
--@include mgroom
u.giveobj(obj.new("silver mace"));
des.monster({ id = "Orcus", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
