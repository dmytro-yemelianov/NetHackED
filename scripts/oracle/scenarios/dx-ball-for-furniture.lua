-- she looks for a furniture
--@include mgroom
u.giveobj(obj.new("blessed crystal ball (0:5)"));
des.object({ id = "gold piece", coord = {20,5}, quantity=50 });
des.object({ id = "food ration", coord = {22,6} });
des.object({ id = "long sword", coord = {24,4} });
des.object({ id = "wand of digging", coord = {26,5} });
des.monster({ id = "kobold", coord = {28,5}, peaceful=false, asleep=true });
des.monster({ id = "xorn", coord = {30,6}, asleep=true });
des.monster({ id = "leprechaun", coord = {32,4}, asleep=true });
des.object({ id = "chest", coord = {34,5}, contents = function() des.object({ id = "gold piece", quantity = 20 }); des.object({ id = "apple" }); end });
des.trap("pit", 36,5);
des.trap("arrow", 38,4);
des.object({ id = "boulder", coord = {40,5} });
des.terrain(42,5,"{");
