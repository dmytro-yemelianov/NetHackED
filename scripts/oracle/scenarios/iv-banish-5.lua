-- Demonbane banishes horned devil, ice devil, pit fiend
--@include mgroom
u.giveobj(obj.new("silver mace"));
des.monster({ id = "horned devil", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
des.monster({ id = "ice devil", coord = {14,5}, peaceful=false, asleep=false, keep_default_invent=false });
des.monster({ id = "pit fiend", coord = {15,5}, peaceful=false, asleep=false, keep_default_invent=false });
