-- from a pit toward another pit
--@include mgroom
u.giveobj(obj.new("wand of digging"));
des.trap({ type = "pit", coord = {11,5} });
des.trap({ type = "pit", coord = {12,5} });
