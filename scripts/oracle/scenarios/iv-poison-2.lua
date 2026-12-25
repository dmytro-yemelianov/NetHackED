-- Grimtooth flings poison at a hill giant
--@include mgroom
u.giveobj(obj.new("orcish dagger"));
des.monster({ id = "hill giant", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
