-- a monster's gold among the objects
--@include mgroom
u.giveobj(obj.new("potion of object detection"));
des.monster({ id = "leprechaun", coord = {25,4}, asleep=true });
des.monster({ id = "leprechaun", coord = {27,4}, asleep=true });
des.monster({ id = "gold golem", coord = {20,5}, asleep=true });
des.object({ id = "long sword", coord = {24,4} });
