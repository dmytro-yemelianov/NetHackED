local i = 0
while true do
   i = i + 1
   if i == 2 then
      print("two")
   elseif i == 4 then
      break
   else
      print("other", i)
   end
end
for a = 1, 3 do
   for b = 1, 3 do
      if b == 2 then break end
      print(a, b)
   end
end
local function find(n)
   for k = 1, 10 do
      while k do
         if k == n then return "found", k end
         break
      end
   end
   return "none"
end
print(find(3))
print(find(30))
local n = 0
repeat n = n + 1 until n > 3
print(n)
do
   local hidden = 1
end
print(hidden)
if nil then print(1) elseif false then print(2) elseif 0 then print("zero is true") end
print(not nil, not 0, not "", not not false)
