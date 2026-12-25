-- a monster stops her meal and she goes on with it
--@include mgroom
u.giveobj(obj.new("food ration"));
des.monster({ id = "jackal", coord = {13,5}, asleep=false });
