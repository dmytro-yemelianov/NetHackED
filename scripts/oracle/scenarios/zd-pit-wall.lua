-- from a pit she zaps into a wall
--@include mgroom
u.giveobj(obj.new("wand of digging"));
des.trap({ type = "pit", coord = {11,5} });
des.terrain({12,5}, "|");
