--@include mgroom
-- polypile-mat-cloth: a pile of cloth may make its golem (create_polymon)
u.giveobj(obj.new("uncursed wand of polymorph"));
for i = 1, 60 do des.object({ id = "towel", x = 10, y = 5 }); end
