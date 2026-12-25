-- Sunsword's ray hits a jackal
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "jackal", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
