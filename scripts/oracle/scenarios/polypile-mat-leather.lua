--@include mgroom
-- polypile-mat-leather: a pile of leather may make its golem (create_polymon)
u.giveobj(obj.new("uncursed wand of polymorph"));
for i = 1, 60 do des.object({ id = "leather armor", x = 10, y = 5 }); end
