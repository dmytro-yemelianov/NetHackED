-- she buys a minor consultation and hears a rumor
--@include mgroom
u.giveobj(obj.new("500 gold pieces"));
des.monster({ id = "Oracle", coord = {11,5}, peaceful=true });
