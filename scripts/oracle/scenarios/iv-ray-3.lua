-- Sunsword's ray hits a gremlin
--@include mgroom
u.giveobj(obj.new("long sword"));
des.monster({ id = "gremlin", coord = {13,5}, peaceful=false, asleep=false, keep_default_invent=false });
