-- Grimtooth flings poison at a hill orc
--@include mgroom
u.giveobj(obj.new("orcish dagger"));
des.monster({ id = "hill orc", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
