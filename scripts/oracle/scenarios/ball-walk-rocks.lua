-- ball-walk-rocks: she walks round walls with her ball
--@include mgroom
u.giveobj(obj.new("cursed scroll of punishment"));
des.terrain(selection.line(13,2,13,4), "-"); des.terrain(selection.line(13,6,13,9), "-"); des.terrain(selection.line(16,4,18,4), "|"); des.object("boulder", 12, 7);
