-- the flash wakes a sleeper
--@include mgroom
u.giveobj(obj.new("expensive camera"));
des.monster({ id = "jackal", coord = {11,5}, asleep=true });
