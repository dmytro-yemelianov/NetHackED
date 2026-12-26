-- nowhere to stand
--@include mgroom
des.monster({ id = "pony", x = 11, y = 5, peaceful = 1, inventory = function() end });
for _,c in ipairs({{10,4},{11,4},{12,4},{10,5},{12,5},{10,6},{11,6},{12,6}}) do des.terrain(c[1],c[2],"-") end

