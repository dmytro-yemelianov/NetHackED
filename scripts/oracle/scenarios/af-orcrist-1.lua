-- she hits a orc-captain with Orcrist
--@include mgroom
u.giveobj(obj.new("elven broadsword"));
des.monster({ id = "orc-captain", coord = {11,5}, peaceful=false, asleep=false, keep_default_invent=false });
