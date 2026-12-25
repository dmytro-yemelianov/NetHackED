-- from a pit toward water the pit floods
--@include mgroom
u.giveobj(obj.new("wand of digging"));
des.trap({ type = "pit", coord = {11,5} });
des.terrain({13,5}, "}");
des.terrain({12,6}, "}");
des.terrain({11,4}, "}");
