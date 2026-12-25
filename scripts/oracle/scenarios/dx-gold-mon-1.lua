-- gold carried by monsters is mapped
--@include mgroom
u.giveobj(obj.new("scroll of gold detection"));
des.monster({ id = "gold golem", coord = {20,5}, asleep=true });
des.monster({ id = "leprechaun", coord = {25,4}, asleep=true });
