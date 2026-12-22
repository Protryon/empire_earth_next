-- Run with the prepared units.lua and its policy name.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(assert(arg[1]))
local policy = assert(arg[2])
assert(policy == "lineguard" or policy == "syncguard" or policy == "homeguard")
local strict = policy == "syncguard"
local nearby = true
local view, memory, um, wait, share, queued, workers, accepted, can_pay, trained
local goal = {food=2000, gold=1000, iron=1000}
local costs = {bow={wood=40, gold=30}, sword={food=30, iron=30}, ship={gold=30}, [T.C.citizen]={food=50}}
ai = {
    units=function() return {} end,
    seen=function(q)
        assert(policy == "homeguard" and q.enemy and q.armed and q.category == "soldier" and q.limit == 1)
        assert(q.near[1] == 40 and q.near[2] == 22 and q.near[3] == 12)
        return nearby and {8} or {}
    end,
    class=function(name) return {category=name == "ship" and "ship" or "soldier", attack=5} end,
    techs=function(q)
        assert(q.id == 14)
        return {{producible=true, affordable=can_pay}}
    end,
    train=function(id, class, n)
        assert(n == 1 and id == 17)
        if not accepted then return "failed" end
        trained[#trained+1] = class
        return "ok"
    end,
}
function U.workers() return workers end
function U.cost(name) return assert(costs[name]) end
function U.reserve_share() return share, goal end
function U.military_in_production_now() return queued end
function U.class_tech(_, class) if costs[class] and class ~= T.C.citizen then return {id=14} end end
function U.producers() return {{id=17,queue=wait}} end

local function request(class, n)
    table.insert(um.req[3], {class=class, n=n})
    um.waiting[class] = n
end
local function setup(n)
    view = {epoch=3, time=0, town_x=40, town_y=22, population=80, population_cap=180, army_count=0, army_strength=0,
            threat_strength=1000, stock={food=3000,wood=600,stone=100,gold=500,iron=900},
            income={food=200,wood=100,stone=0,gold=100,iron=100}}
    memory = {t={personality={demand_split=true},cheats={}}, civ={advancing=true}}
    um, wait, share, queued, workers, accepted, can_pay, trained = U.state(memory), 0, 1000, 0, 80, true, true, {}
    if n then request("sword", n) end
end
local function step(expected)
    view.time = view.time + 1000
    R.begin_step(view)
    U.update(view, memory)
    assert(#trained == expected)
end

-- Only the second rule bypasses a bow that spends the limiting gold.
setup()
request("bow", 1)
request("sword", 2)
step(1)
assert(trained[1] == (strict and "sword" or "bow"))
assert(um.waiting.bow == (strict and 1 or 0))
assert(um.waiting.sword == (strict and 1 or 2))
assert(um.guard_paid == 1)

-- An unsuccessful order uses neither the budget nor the queued request.
setup(6)
accepted = false
step(0)
assert(um.waiting.sword == 6 and um.guard_paid == nil)
accepted = true
for n=1,4 do step(n) end
step(4)
assert(um.waiting.sword == 2 and um.req[3][1].n == 2)
view.epoch = 4
step(5)
assert(um.guard_paid == 1)

-- Check actual training room, current affordability and the civilian reserve.
for _, block in ipairs({
    function() wait = 1 end,
    function() can_pay = false end,
    function() view.population_cap = 80 end,
    function() view.army_count, queued = 2, 2 end,
    function() view.army_count = 4 end,
    function() view.army_strength = 1000 end,
    function() view.stock.food = 79 end,
    function() view.stock.gold = 900 end,
    function() view.epoch = 2 end,
    function() workers = 11 end,
    function() memory.civ.advancing = false end,
    function() memory.t.island = true end,
    function() memory.t.deathmatch = true end,
    function() memory.t.planets = true end,
    function() share = 999 end,
}) do
    setup(1)
    block()
    step(0)
    assert(not um.guard_paid)
end
setup()
request("ship", 1)
step(0)
setup(1)
view.income.iron = 0
step(strict and 0 or 1)
setup(1)
view.income.gold = 0
step(1)
assert(um.waiting.sword == 0 and #um.req[3] == 0)
-- Ordinary orders are paid before an emergency exception.
setup(1)
view.stock.iron = 1030
step(1)
assert(um.guard_paid == nil)
if policy == "homeguard" then
    setup(4)
    view.town_x = -1
    step(0)
    view.town_x, view.army_count = 40, 1
    step(0)
    view.army_count, queued = 0, 1
    step(0)
    queued, nearby = 0, false
    step(0)
    nearby = true
    step(1)
    queued, nearby = 1, false
    step(1)
    nearby = true
    step(2)
    view.epoch = 4
    step(2)
end
print("Classic emergency defense checks passed for " .. policy)
