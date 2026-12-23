local fs = {}
for i = 1, 3 do
   local j = i * 10
   fs[i] = function() j = j + 1; return i, j end
end
print(fs[1]()); print(fs[1]()); print(fs[2]())
local function counter()
   local n = 0
   return function() n = n + 1; return n end, function() return n end
end
local inc, get = counter()
inc(); inc(); print(get())
local k = 0
local rs = {}
repeat
   local m = k
   k = k + 1
   rs[k] = function() return m end
until m >= 2
print(k, rs[1](), rs[3]())
local function fact(n) if n == 0 then return 1 end return n * fact(n - 1) end
print(fact(10))
local function outer()
   local x = 1
   local function mid()
      local function inner() x = x + 1; return x end
      return inner
   end
   return mid(), function() return x end
end
local i, r = outer()
i(); print(r())
local function va(...)
   local a, b = ...
   return select("#", ...), a, b, { ... }
end
local n, a, b, t = va(4, nil, 6)
print(n, a, b, t[3])
local function pass(...) return ... end
print(pass(1, 2, 3))
print((pass(1, 2, 3)))
local x = x
print(x)
local y = 1
do local y = y + 1; print(y) end
print(y)
local obj = { v = 5 }
function obj.get(self) return self.v end
function obj:add(d) self.v = self.v + d; return self end
print(obj:add(2):get())
local deep = { a = { b = {} } }
function deep.a.b.f() return "deep" end
print(deep.a.b.f())
local function str(s) return type(s), s end
print(str "lit")
print((str { 1 }))
