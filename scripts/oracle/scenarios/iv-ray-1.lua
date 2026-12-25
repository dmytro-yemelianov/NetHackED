-- Sunsword's ray hits a hill orc
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "hill orc", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
