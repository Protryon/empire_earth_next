-- Test the price, request and production rules together on each patched module.
package.path = "data/ai/?.lua;" .. package.path
local U = dofile(assert(arg[1]))
local buffer = assert(arg[2]) == "buffer"
local R = require("classic_lua.resource")
local T = require("classic_lua.tune")
local function up(fn, name, replacement)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, name)
        if key == name then
            if replacement then debug.setupvalue(fn, i, replacement) end
            return value
        end
    end
end
local relief = up(U.update, "relief")
local defender = up(relief, "try_defender")
local charge = up(defender, "crisis_price")
local view = {era=3, epoch=3, army_count=1, threat_strength=100, army_strength=40,
              stock={food=130,wood=0,stone=0,gold=0,iron=180},
              income={food=60,wood=0,stone=0,gold=0,iron=60}}
local goal = {food=1000, iron=500, gold=2000}
local cost = {food=30,iron=30}
local waiting, bought, blocked, queue, count = false, nil, false, 0, 55
ai = {techs=function() return {{producible=true,affordable=not blocked}} end}
package.loaded["classic_lua.army"] = {favorite_land_ok=function() return true end}
U.class_tech = function() return {id=3018} end
U.cost = function(name) if name==T.C.citizen then return {food=50} end return name=="wood" and {gold=10} or cost end
U.hire_for_jobs = function() return true end
U.workers = function() return count end
U.can_afford = function() return false end
U.reserve_share = function() return 1000, goal end
U.military_in_production_now = function() return queue end
R.class_of = function() return {category="soldier", domain="land"} end
up(defender, "start_production", function(_,_,q,n,idle)
    assert(idle and n==1 and not bought)
    if waiting then return 0 end
    bought = q.class
    return 1
end)
local function check(expected)
    bought = nil
    local um = {req={{},{{class="foot",n=2}},{},{},{},{}}}
    relief(view, {civ={advancing=true}}, um)
    assert(bought == expected)
    assert(um.req[2][1].n == (expected and 1 or 2))
end
assert(charge(view, goal, cost))
check("foot")
view.income.iron = 59
check(buffer and "foot" or nil)
view.stock.iron = 179
check()
view.stock.iron, view.stock.food = 180, 129
check()
view.stock.food, view.income.iron = 130, 60
cost.wood = 5
check()
cost.wood = nil
view.era = 2
check()
view.era, view.epoch = 4, 4
check("foot")
view.army_count = 4
check()
view.army_count, view.army_strength = 3, 100
check()
view.army_strength, count = 40, 11
check()
count, queue = 12, 1
check()
queue, waiting = 0, true
check()
waiting, blocked = false, true
check()
blocked, view.era = false, 5
check()
-- The first eligible ordinary order still outranks a new exception.
view.era, view.epoch, view.stock.gold, view.income.gold = 3, 3, 1995, 60
bought = nil
local um = {req={{},{{class="foot",n=1}},{{class="wood",n=1}}, {}}}
relief(view, {civ={advancing=true}}, um)
assert(bought == "wood" and #um.req[3] == 0 and um.req[2][1].n == 1)
print("guard budget checks passed")
