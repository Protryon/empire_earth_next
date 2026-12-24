-- Drive the real Classic request queues with a small barracks and a
-- controllable stream of deposits. Pass the archived units.lua from 98b696100d.
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
package.loaded["classic_lua.civ"] = {}
local U = dofile(assert(arg[1], "pass the candidate units.lua (docs/Ai/CLASSIC_REPLACEMENT_TESTS.md)"))
local MINUTES = 8

local function resources(food, iron, gold)
    return {food=food, wood=0, stone=0, gold=gold or 0, iron=iron}
end

local types = {
    spear={category="soldier", attack=5, domain="land", cost=resources(30, 30)},
    mace={category="soldier", attack=6, domain="land", cost=resources(30, 30)},
    bow={category="soldier", attack=5, domain="land", cost=resources(30, 0, 30)},
    ram={category="soldier", attack=5, domain="land", cost=resources(0, 60)},
    medic={category="soldier", attack=0, domain="land", cost=resources(30, 30)},
    plane={category="air", attack=5, domain="air", cost=resources(30, 30)},
    ship={category="ship", attack=5, domain="sea", cost=resources(30, 30)},
    citizen={category="citizen", attack=1, cost=resources(50, 0)},
}
local techs = {[20]={makes="spear"}, [21]={makes="citizen"}, [22]={makes="ship"}, [23]={}}
local view, memory, um, units, buildings, trained, reject
local function reset()
    view = {time=100000, epoch=2, population_cap=500, population=100,
            stock=resources(5000,5000,5000), income=resources(300,30,30), income_total=resources(900,90,90)}
    memory = {t={cheats={}, personality={}}}
    um = U.state(memory)
    units = {soldier={}}
    buildings = {{id=1, built=true, queue=0}}
    trained, reject = {}, nil
end

ai = {
    class=function(c) return assert(types[c], c) end,
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys + 1] = k end
        table.sort(keys)
        return keys
    end,
    units=function(query)
        if query.category == "building" then return {1} end
        return assert(units[query.category])
    end,
    unit=function(id) return buildings[id] end,
    get=function(ids)
        if ids[1] ~= 1 then return {type=ids} end
        return {producing={buildings[1].producing}, queued={buildings[1].queued}}
    end,
    train=function(id, c, n)
        assert(id == 1 and n == 1)
        if reject == c then return "failed" end
        trained[c] = (trained[c] or 0) + 1
        return "ok"
    end,
}
U.workers = function() return 100 end
U.tree = function() return {byId=techs} end
U.class_tech = function() return {id=20, epoch=1} end
U.producers = function() return buildings end

local function request(c, n)
    um.req[2][#um.req[2] + 1] = {class=c, n=n}
    um.waiting[c] = n
end

local function update()
    R.begin_step(view)
    U.update(view, memory)
end

local function recruit(stock, iron)
    reset()
    view.stock = resources(stock, stock)
    view.income.iron = iron
    request("spear", 20)
    update()
    return trained.spear or 0
end

assert(recruit(1000,30) == MINUTES)
assert(recruit(100000,30) == MINUTES, "stockpiles cannot enlarge the target")
assert(recruit(1000,60) == 2 * MINUTES, "double the iron flow")
assert(recruit(1000,0) == 0, "no iron arriving")
assert(recruit(15,30) == 0, "payment is still required")

reset()
units.soldier = {"spear","spear","medic","ram"}
buildings[1] = {id=1, built=true, producing=20, queue=5, queued={20,21,22,23}}
assert(U.military_in_production_now(view) == 3, "one active, one queued and a ship")
request("mace", 10)
request("spear", 5)
request("bow", 7)
update()
assert(trained.mace == MINUTES - 6, "two spears, a ram and two paid spears use six shares of iron")
assert(not trained.spear and um.waiting.spear == 5, "same step cannot spend the iron twice")
assert(um.waiting.mace == 16 - MINUTES and um.req[2][1].n == um.waiting.mace)
assert(trained.bow == 7, "the bowmen can still use gold")

reset()
request("mace", 8)
request("spear", 10)
reject = "mace"
update()
assert(not trained.mace and trained.spear == MINUTES, "rejected orders consume no budget")

reset()
types.spear.cost = resources(30,15)
view.income.food = 30
request("spear", 20)
update()
assert(trained.spear == MINUTES, "food is now the bottleneck")
reset()
request("spear", 20)
update()
assert(trained.spear == 2 * MINUTES, "use the player's current cost")
types.spear.cost = resources(30,30)

reset()
view.income = resources(0,0,0)
for _, c in ipairs({"ship","plane","medic","citizen"}) do request(c, 2) end
update()
for _, c in ipairs({"ship","plane","medic","citizen"}) do assert(trained[c] == 2) end

for _, setup in ipairs({{1,false}, {2,true}}) do
    reset()
    view.epoch, memory.t.deathmatch = setup[1], setup[2]
    view.income.iron = 0
    request("spear", 10)
    update()
    assert(trained.spear == 10 and um.deliveries == nil, "preserve opening and Deathmatch orders")
end

-- Keep measuring when the request queue is empty. Count deposits using
-- elapsed game time, including the quiet minute since the last cart.
reset()
update()
view.time = view.time + 90000
view.income_total = resources(1400,180,90)
update()
view.time = view.time + 90000
view.income = resources(0,0)
request("spear", 20)
update()
assert(trained.spear == MINUTES, "90 iron delivered in three minutes")
trained, um.req[2], um.waiting = {}, {}, {}
for _ = 1, 10 do
    view.time = view.time + 30000
    update()
end
request("spear", 1)
view.time = view.time + 30000
update()
assert(not trained.spear and #um.deliveries <= 7, "old deliveries expire")
-- With the full age reserve active, maintain a smaller guard at a
-- nearby idle producer. At 30 iron/min a 30 iron purchase uses up
-- three minutes of the guard's share of iron income.
local GUARD_MINUTES = 4
local price, available
U.reserve_share = function() return 1000, price end
U.wanted_citizens = function() return 100 end
ai.techs = function() return {{affordable=available, producible=true}} end
local function saving()
    reset()
    price, available = resources(1000,1000), true
    view.stock = resources(500,500)
    view.town_x, view.town_y = 10, 20
    buildings[1].x, buildings[1].y = 14, 24
    um.enabled = true
    request("spear", 10)
end

saving()
update()
assert(trained.spear == 1 and um.waiting.spear == 9 and um.req[2][1].n == 9)
assert(um.next_guard == view.time + 180000)
units.soldier = {"spear"}
view.time = view.time + 179999
view.income_total = resources(1800,180)
update()
assert(trained.spear == 1)
view.time = view.time + 1
update()
assert(trained.spear == 2)

for _, check in ipairs({
    function() view.stock = price end,
    function() view.stock.food = 129 end,
    function() view.stock.iron = 29 end,
    function() available = false end,
    function() buildings[1].queue = 1 end,
    function() buildings[1].x = 35 end,
    function() view.income.iron = 0 end,
    function() um.enabled = false end,
    function() for i=1, GUARD_MINUTES do units.soldier[i] = "spear" end end,
    function() reject = "spear" end,
}) do
    saving()
    check()
    update()
    assert(not trained.spear and not um.next_guard and um.waiting.spear == 10)
end
print("Classic army replacement checks passed")
