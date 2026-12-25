-- she genocides kobolds
--@include mgroom
u.giveobj(obj.new("scroll of genocide"));
des.monster({ id = "kobold", coord = {13,5}, peaceful=false });
des.monster({ id = "large kobold", coord = {14,5}, peaceful=false });
