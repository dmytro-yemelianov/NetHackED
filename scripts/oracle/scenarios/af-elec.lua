-- Mjollnir strikes a hill giant with lightning
--@include mgroom
u.giveobj(obj.new("war hammer"));
des.monster({ id = "hill giant", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
