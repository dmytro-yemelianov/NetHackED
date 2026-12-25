-- Sunsword's ray hits a kitten
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "kitten", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
