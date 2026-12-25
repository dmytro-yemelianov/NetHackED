-- Grimtooth flings poison at a troll
--@include mgroom
u.giveobj(obj.new("orcish dagger"));
des.monster({ id = "troll", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
