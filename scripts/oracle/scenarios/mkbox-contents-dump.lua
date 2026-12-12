-- mkbox-contents-dump: 20 each of chest, large box, ice box, sack and bag
-- of holding, made by mksobj(id, TRUE, FALSE), which fills them (mkbox_cnts,
-- mkobj.c:304). Each box line is followed by its contents.
--@include objfields
for _, name in ipairs({ "chest", "large box", "ice box", "sack", "bag of holding" }) do
  for n = 1, 20 do
    local o = obj.new({ id = name, class = "(" })
    nh.pline(objline(string.format("box %s %d", string.gsub(name, " ", "-"), n), o, true))
    contents(o)
  end
end
