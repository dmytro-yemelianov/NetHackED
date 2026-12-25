-- hallucinating, she looks at a detected trap
--@include mgroom
u.giveobj(obj.new("scroll of gold detection"));
des.object({ id = "chest", coord = {12,5}, trapped = 1 });
des.door({ state = "closed", coord = {14,5} });
des.trap("pit", 16,5);
