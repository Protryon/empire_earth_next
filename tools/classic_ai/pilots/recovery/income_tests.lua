-- Run from the checkout with the path to a prepared overlay directory.
-- Exercise real single-unit and batch decisions against measured deliveries.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local policy = assert(arg[1]):match("([^/]+)/?$")
assert(policy == "syncpay" or policy == "standrate" or policy == "firstdate" or policy == "grossrate")
local U = dofile(arg[1] .. "/classic_lua/units.lua")
local C = T.C
local view, memory, um, gold, iron, costs, trained, share, wait, workers
local bronze = {food=2640, gold=1320, iron=1320}
ai = {
    units=function() return {} end,
    class=function(class) return {category=class == "boat" and "ship" or "soldier"} end,
    train=function(id, class, n)
        assert(n == 1)
        trained[#trained+1] = class
        return "ok"
    end,
}
function U.workers() return workers end
function U.reserve_share() return share, bronze end
function U.cost(class) return assert(costs[class]) end
function U.class_tech() return {epoch=2} end
function U.in_production() return false end
function U.producers(_, class)
    return {{id=8, queue=wait}, {id=9, queue=wait}}
end
local function step(t)
    view.time = t
    R.begin_step(view)
    U.update(view, memory)
end
local function setup()
    view = {epoch=2, population_cap=400, population=160, army_count=20, army_strength=300, threat_strength=0,
            stock={food=2500, wood=600, stone=0, gold=1020, iron=1220},
            income_total={food=0, wood=0, stone=0, gold=0, iron=0}}
    memory = {t={cheats={}, personality={claim_needed=true}}, civ={advancing=true}}
    local lists = R.state(memory).lists
    lists.food, lists.gold, lists.iron = {1}, {2}, {3}
    um, trained, share, wait = U.state(memory), {}, 1000, 0
    costs = {spear={food=60, iron=30}, sword={food=30, iron=30}, bow={wood=40, gold=30},
             boat={food=60}, [C.citizen]={food=50}}
    gold, iron, workers = 60, 100, 130
    step(0)
end
local function minute(i)
    view.income_total.food = view.income_total.food + 200
    view.income_total.gold = view.income_total.gold + gold
    view.income_total.iron = view.income_total.iron + iron
    step(i * 60000)
end
local function request(class, count)
    um.req[3][#um.req[3]+1] = {class=class, n=count or 1}
    um.waiting[class] = count or 1
end

-- Gold needs five minutes. Iron needs one. The additional allowance
-- can use food and iron but neither gold nor a second training slot.
setup()
request("bow")
request("spear", 4)
request("sword")
minute(1)
step(119999)
assert(#trained == 0)
minute(2)
assert(#trained == 1 and trained[1] == "spear" and um.waiting.spear == 3)
assert(not U.can_afford(view, memory, costs.spear, 1, "spear"))
-- Iron has just fallen behind. A forecast based on gross deliveries
-- ignores the expense until new income changes the limiting resource.
view.stock.iron = 520
step(121000)
if policy == "grossrate" then
    assert(#trained == 1 and um.limit_resource == "gold")
    view.income_total.gold = view.income_total.gold + 300
    view.stock.gold = view.stock.gold + 300
    step(122000)
end
assert(um.limit_resource == "iron" and um.waiting.spear == 3)
if policy == "firstdate" then
    assert(#trained == 1 and um.pay_by == 420000)
    view.stock.gold = 1210
    step(122000)
end
assert(#trained == 2 and trained[2] == "bow")

-- An expense must not reopen the window after all three prices
-- would have been covered by gross income.
if policy == "grossrate" then
    view.income_total.food = view.income_total.food + 140
    view.income_total.iron = view.income_total.iron + 100
    request(C.citizen)
    step(123000)
    assert(#trained == 2)
    view.epoch = 3
    um.req[4] = um.req[3]
    um.req[3] = {}
    step(124000)
    assert(um.savings.epoch == 3 and trained[3] == C.citizen)
end

-- A large enough standing army only limits the military option.
setup()
memory.t.personality.standing_army_k = 150
request("spear")
request(C.citizen)
minute(1)
minute(2)
if policy == "standrate" then
    assert(#trained == 1 and trained[1] == C.citizen)
    view.threat_strength = 301
    step(121000)
    assert(trained[2] == "spear")
else
    assert(#trained == 1 and trained[1] == "spear")
end

-- The most expensive permissible iron order is exactly 400.
for _, price in ipairs({400, 401}) do
    setup()
    costs.spear.iron = price
    request("spear")
    minute(1)
    minute(2)
    assert(#trained == (price == 400 and 1 or 0))
end

-- Full-rate price checks outside recruitment cannot use the budget.
setup()
minute(1)
minute(2)
R.begin_step(view)
request(C.citizen)
assert(not U.can_afford(view, memory, costs.spear, 1, "spear"))
assert(not U.can_afford(view, memory, costs.spear, 1, nil, false))
U.update(view, memory)
assert(trained[1] == C.citizen)

-- Do not forecast on missing income, a tie, a busy producer or a
-- different game mode. A full price already in stock stays intact.
for _, block in ipairs({
    function() gold = 0 end,
    function() view.stock.iron = 820 end,
    function() wait = 1 end,
    function() memory.t.island = true end,
    function() memory.t.planets = true end,
    function() memory.t.deathmatch = true end,
    function() memory.civ.advancing = false end,
    function() share = 999; view.stock.food = 100 end,
    function() view.stock.food, view.stock.gold, view.stock.iron = 2640, 1320, 1320 end,
    function() view.epoch = 1; um.req[2] = um.req[3]; um.req[3] = {} end,
}) do
    setup()
    request("spear")
    block()
    minute(1)
    minute(2)
    assert(#trained == 0)
end
setup()
request("boat")
minute(1)
minute(2)
assert(#trained == 0)

-- Three complete intervals. Longer updates scale by elapsed game time.
-- A new minute evicts the oldest, even after a reload into a newer script.
setup()
minute(1)
gold = 120
minute(2)
gold = 180
minute(3)
assert(um.deliveries.rate.gold == 120)
view.income_total.gold = view.income_total.gold + 120
step(300000)
assert(um.deliveries.rate.gold == (120 + 180 + 60) // 3)
um.deliveries = nil
request("spear")
step(301000)
assert(#trained == 0)

-- The normal stock path, initial recovery and missing-mine exception remain.
setup()
workers = 5
request(C.citizen)
step(5000)
assert(trained[1] == C.citizen)
setup()
view.stock.food, view.stock.iron = 3000, 1500
request("spear", 3)
step(5000)
assert(#trained == 3)
setup()
memory.rm.lists.gold = {}
request("bow", 2)
step(10000)
assert(#trained == 2)
print("Classic income timing checks passed for " .. policy)
