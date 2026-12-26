-- a pet lands on a trap
--@include mgroom
des.monster({ id = "little dog", x = 20, y = 5, peaceful = 1, inventory = function() end });des.trap("pit",9,4); des.trap("pit",10,4); des.trap("pit",11,4); des.trap("pit",9,5); des.trap("pit",11,5); des.trap("pit",9,6); des.trap("pit",10,6); des.trap("pit",11,6); u.giveobj(obj.new("uncursed magic whistle"));
