-- Grimtooth flings poison at a woodland-elf
--@include mgroom
u.giveobj(obj.new("orcish dagger"));
des.monster({ id = "woodland-elf", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
