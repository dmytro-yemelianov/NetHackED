-- a wall that cannot be dug
--@include mgroom
u.giveobj(obj.new("wand of digging"));
des.non_diggable();
des.terrain({12,5}, "|");
