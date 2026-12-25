-- a thrown camera breaks and lets the demon out
--@include mgroom
u.giveobj(obj.new("expensive camera"));
des.monster({ id = "jackal", coord = {13,5} });
