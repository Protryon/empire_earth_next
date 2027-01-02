-- No game data required. Exercise the actual order book and training pass.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local C = require("classic_lua.tune").C
local P = require("classic_lua.purchasing")
local D = require("classic_lua.dispatch")

local pike, gun = "inf04_phalanx", "gun_siege04_catapult"
local prices = {[pike]={food=30,iron=30}, [gun]={wood=150,gold=150}, [C.citizen]={food=50}}
local siege = {[gun]=true}
local function slot(name) return {c=name} end
local function slots(...)
    local items = {}
    for _, name in ipairs({...}) do items[#items+1] = slot(name) end
    return items
end
local function stock(n) return {food=n, wood=n, iron=n, gold=n, stone=n} end

-- All these decisions must be usable without the game, an RNG or a bank.
assert(P.worker_target(200, 43, 2) == 57)
assert(P.worker_target(40, 43, 2) == 40)
assert(P.land_target(P.worker_target(200, 43, 2), 2) == 55)
assert(P.land_target(P.worker_target(40, 43, 2), 2) == 38)
assert(P.land_target(105, 0) == 105 and P.land_target(5, 7) == 0)
assert(P.pipeline_need(120, 250, 200, 0, 0) == 5)
assert(P.pipeline_need(120, 250, 200, 21, 7) == 2)
assert(P.pipeline_need(120, 250, 18, 15, 6) == 0)
assert(P.army_limit(540, ERA.bronze) == 36 and P.army_limit(80, ERA.bronze) == 20)
local options = {{price=prices[pike]}, {price={food=60, gold=60}}, {price=prices[gun]}}
local goals, total = P.force_targets(36, stock(1000), options)
assert(total == 36 and goals[1] == 24 and goals[2] == 8 and goals[3] == 4)
goals, total = P.force_targets(36, {food=15, iron=20, gold=35, wood=100}, options)
assert(total == 4 and goals[1] == 3 and goals[2] == 0 and goals[3] == 1)
options[4] = {price={food=30, wood=40}}
goals, total = P.force_targets(36, stock(1000), options)
assert(total == 36 and table.concat(goals,",") == "16,8,4,8")
-- Only the part of the wood budget left after the first gun can buy bows.
local income = stock(1000)
income.wood = 35
goals, total = P.force_targets(36, income, options)
assert(total == 26 and table.concat(goals,",") == "16,8,1,1")
options[4] = nil
assert(P.shortfall(24, 20, 2, 1) == 2)
assert(P.shortfall(24, 20, 2, 8) == 6)
assert(P.shortfall(24, 25, 2, 1) == 0)
local b = {manager_attack_wait=20, manager_epoch_advance_wait=10,
    enable_stock_defense=100, enable_stock_exploration=100, enable_stock_build=140}
local purse = stock(100)
purse.wood, purse.gold = 150, 40
local enabled = P.eligible(purse, b, 21000, 9000, true)
assert(enabled.defense and enabled.build and enabled.advance and enabled.workers)
assert(not enabled.scout and not P.eligible(purse, b, 21000, 9000, false).defense)
assert(not P.eligible(purse, b, 20000, 9000, true).advance)

local view, memory, um, ledger, bank, orders, production, refused, logs
local tech, buildings = {}, {}
for i, name in ipairs({pike, gun, C.citizen}) do
    tech[name] = {epoch=0, id=20+i, producible=true, affordable=true, producers={C.barracks}}
    buildings[name] = {id=i, queue=0, built=true}
end
local output = print
function print(line) logs[#logs+1] = line end
ai = {}
function ai.keys(t)
    local keys = {}
    for k in pairs(t) do keys[#keys+1] = k end
    table.sort(keys)
    return keys
end
function ai.units() return {} end
function ai.get() return {} end
function ai.stock()
    local s = {}
    for k, v in pairs(bank) do s[k] = v end
    return s
end
function ai.techs(q)
    for _, t in pairs(tech) do if t.id == q.id then return {t} end end
    return {}
end
function ai.train(id, name, n)
    assert(id == buildings[name].id and n == 1)
    if refused == name then return "failed", "busy", 0 end
    for k, v in pairs(prices[name]) do
        assert(bank[k] >= v, "a stale snapshot funded the same resource twice")
        bank[k] = bank[k] - v
    end
    orders[#orders+1] = name
    production[name] = (production[name] or 0) + 1
    buildings[name].queue = buildings[name].queue + 1
    return "ok", nil, 1
end
function U.workers() return 18 end
function U.class_tech(_, name) return tech[name] end
function U.cost(name) return assert(prices[name]) end
U.ledger_cost = U.cost
function U.count(name) return name == C.barracks and 1 or 0 end
function U.production(_, name) return production[name] or 0 end
function U.producers(_, name) return {buildings[name]} end
function U.military_in_production_now() return (production[pike] or 0) + (production[gun] or 0) end

local function reset()
    memory = {t={epoch_count=15, personality={}, cheats={}}, cp={}}
    um, ledger = U.state(memory), R.state(memory).needs
    bank, orders, production, refused, logs = stock(2000), {}, {}, nil, {}
    for _, producer in pairs(buildings) do producer.queue = 0 end
    view = {time=60000, epoch=3, era=ERA.bronze, population=25, population_cap=240, army_count=3,
        stock=ai.stock(), income=stock(300), receipts={refused=0}, deferred={}}
    R.begin_step(view)
end
local function pending(kind, name)
    local n = 0
    for _, q in ipairs(um.req[1]) do
        if q.purpose == kind and q.class == name then n = n + q.n end
    end
    return n
end

-- Exercise the recovery exception through real limits, reserves and receipts.
do
    local reserve, jobs, workers = P.reserve_share, R.land_jobs, U.workers
    local food, vacancies = 1101, 8
    function P.reserve_share() return 1000, {food=food} end
    function R.land_jobs() return 60 + vacancies, 0, 0, 0 end
    function U.workers() return 60 + view.boats end
    local function prepare()
        reset()
        view.era, view.epoch, view.army_count = ERA.copper, 2, 16
        view.boats, view.population = 5, 81
        memory.t.behavior = {citizen_percentage_k=450}
        memory.t.personality.demand_split = true
        memory.dispatch = {time=view.time, alert=view.time+30000}
        memory.rm.init = true
        bank.food, view.stock.food = 500, 500
        food, vacancies = 1101, 8
    end
    local function trained(n)
        P.train_units(view, memory)
        assert(#orders == n and view.stock.food == 500 - n * 50)
        for _, name in ipairs(orders) do assert(name == C.citizen) end
    end
    local function reported(text)
        for _, line in ipairs(logs) do
            if line:find(text,1,true) then return true end
        end
    end

    prepare()
    trained(1)
    assert(reported("labor.priority gap=20") and reported("labor.refill paid=1"))
    assert(reported("labor.train sites=1 free=1 food=500 price=50 room=159 enabled=0"
        .. " training=0 pending=0 due=1 paid=1 alert=1 why=none"))
    assert(ledger.food == 50 and um.waiting[C.citizen] == 0)
    bank.food, view.stock.food = 500, 500
    P.train_units(view, memory)
    assert(#orders == 1 and not U.is_requested(memory, C.citizen))
    assert(reported("labor.train sites=1 free=0") and reported("training=1 pending=0 due=0 paid=0"))
    prepare()
    vacancies = 7
    trained(0)
    assert(not U.is_requested(memory, C.citizen))
    prepare()
    view.army_count = 15
    trained(0)
    memory.dispatch.alert = view.time
    trained(1)
    for _, key in ipairs({"island","planets","deathmatch"}) do
        prepare()
        memory.t[key] = true
        trained(0)
    end
    prepare()
    memory.rm.init = false
    trained(0)
    prepare()
    view.era = ERA.stone
    trained(0)
    assert(not reported("labor.train"))
    prepare()
    view.time, memory.dispatch.time = 90000, 90000
    trained(1)
    assert(not reported("labor.train"))
    prepare()
    food = 1100 -- Exactly two minutes away. Protect the payment.
    trained(0)
    assert(um.waiting[C.citizen] == 1 and not reported("labor.refill"))
    assert(reported("due=1 paid=0 alert=1 why=reserve_food"))
    prepare()
    buildings[C.citizen].queue = 1
    trained(0)
    assert(um.waiting[C.citizen] == 1)
    prepare()
    refused = C.citizen
    trained(0)
    assert(view.receipts.refused == 1 and not reported("labor.refill"))
    prepare()
    P.request_unit(view, memory, C.citizen, 4)
    trained(1)
    assert(um.waiting[C.citizen] == 3 and not reported("labor.priority"))
    prepare()
    view.population_cap = view.population
    trained(0)
    prepare()
    bank.food, view.stock.food = 499, 499
    P.train_units(view, memory)
    assert(#orders == 0 and not U.is_requested(memory, C.citizen))
    prepare()
    view.army_count = 15
    P.request_unit(view, memory, C.citizen, 3)
    trained(0)
    assert(um.waiting[C.citizen] == 3)
    prepare()
    view.army_count = 15
    food = 300
    um.enabled = true
    P.request_unit(view, memory, C.citizen, 3)
    trained(3)
    assert(not reported("labor.refill"))

    -- One genuine vacancy, a full age reserve and one idle producer.
    -- Reserved food is replaceable before the iron, with a minute
    -- to spare. The twelve extra hands alone cannot use this rule.
    local goal = {food=750, iron=2600}
    function P.reserve_share() return 1000, goal end
    local function filling()
        prepare()
        memory.spears, memory.civ = {}, {advancing=true}
        view.threat_strength, view.army_strength = 25, 50
        vacancies = 1
        P.request_unit(view, memory, C.citizen, 3)
    end
    filling()
    trained(1)
    assert(reported("labor.refill paid=1") and um.waiting[C.citizen] == 2)
    for _, block in ipairs({
        function() view.income.food = 299 end,
        function() vacancies = 0 end,
        function() view.army_count = 15 end,
        function() memory.civ.advancing = false end,
        function() buildings[C.citizen].queue = 1 end,
    }) do
        filling()
        block()
        trained(0)
    end
    P.reserve_share, R.land_jobs, U.workers = reserve, jobs, workers
end

-- We cannot afford to delay a Gold bottleneck. A Phalanx
-- consuming only Food and Iron can be paid back before it.
do
    local reserve, class_of = P.reserve_share, R.class_of
    local goal = {iron=2000, gold=2600}
    function P.reserve_share() return 1000, goal end
    function R.class_of(name)
        if name == pike then
            return {category="soldier", domain="land", speed=2, attack=18, epoch=3}
        end
        return class_of(name)
    end
    local function threatened()
        reset()
        view.era, view.threat_strength, view.army_strength = ERA.copper, 200, 100
        memory.t.personality.demand_split = true
        memory.dispatch = {time=view.time, alert=view.time + 9000}
        view.costs = {{type=pike, military=true}}
    end
    threatened()
    local seconds = P.reserve_deadline(view, goal)
    assert(seconds == 120)
    assert(P.can_refill(view, goal, prices[pike], seconds))
    assert(not P.can_refill(view, goal, {gold=1}, seconds))
    assert(not P.can_refill(view, goal, prices[pike], 65))
    assert(P.can_refill(view, goal, prices[pike], 66))
    view.income.gold = 0
    assert(P.reserve_deadline(view, goal) == 600)
    view.income.iron = 59
    assert(not P.can_refill(view, goal, prices[pike], 600))
    view.income.iron = 60
    assert(P.can_refill(view, goal, prices[pike], seconds))
    view.income.iron = 0
    assert(not P.can_refill(view, goal, prices[pike], 600))
    assert(P.can_refill(view, goal, {wood=15}, 0))
    threatened()
    P.train_units(view, memory)
    assert(#orders == 1 and orders[1] == pike and view.receipts.emergency == 1)
    assert(ledger.iron == 30 and bank.iron == 1970 and view.stock.iron == 1970)
    assert(#um.req[1] == 0 and um.waiting[pike] == 0)
    buildings[pike].queue = 0
    P.train_units(view, memory)
    assert(#orders == 1 and ledger.iron == 30, "a paid trainee already covers relief")
    for _, block in ipairs({
        function() memory.dispatch.alert = view.time end,
        function() view.army_count = 8 end,
        function() view.army_strength = 200 end,
        function() memory.t.deathmatch = true end,
        function() buildings[pike].queue = 1 end,
        function() um.waiting[pike] = 1 end,
        function() view.income.iron = 0 end,
        function() view.stock.food = 129 end,
        function() view.stock.iron = 15 end,
        function() view.time = view.time + 2000 end,
    }) do
        threatened()
        block()
        assert(not P.alternate_defender(view, memory, um))
        assert(#orders == 0 and ledger.iron == 0)
    end
    threatened()
    view.population_cap = view.population
    P.train_units(view, memory)
    assert(#orders == 0)
    threatened()
    refused = pike
    P.train_units(view, memory)
    assert(view.receipts.refused == 1 and not view.receipts.emergency)
    assert(#orders == 0 and ledger.iron == 0 and bank.iron == 2000)

    -- During an advance the guard can spend up to the slowest
    -- resource. The second class in production counts at both limits.
    local function alarm(n, paid, iron)
        threatened()
        memory.civ = {advancing=true}
        view.epoch, view.army_count, view.income.iron = 2, n, iron
        production[gun] = paid
        P.request_unit(view, memory, pike, 2)
    end
    assert(P.can_refill(view, goal, prices[pike], 6, true))
    assert(not P.can_refill(view, goal, prices[pike], 5, true))
    alarm(22, 1, 15)
    assert(not P.can_refill(view, goal, prices[pike], 120))
    P.train_units(view, memory)
    assert(#orders == 1 and orders[1] == pike and view.receipts.emergency == 1)
    assert(ledger.iron == 60 and um.waiting[pike] == 1 and bank.iron == 1970)
    alarm(22, 1, 15)
    view.epoch, view.era = 3, ERA.bronze
    P.train_units(view, memory)
    assert(#orders == 1 and orders[1] == pike and view.receipts.emergency == 1)
    assert(ledger.iron == 60 and um.waiting[pike] == 1 and bank.iron == 1970)
    for _, block in ipairs({
        function() view.army_count = 23 end,
        function() view.income.iron = 14 end,
        function() memory.dispatch.alert = view.time end,
        function() view.era = ERA.atomic_ww1 end,
        function() view.era = ERA.bronze; memory.civ.advancing = false end,
        function() view.army_strength = 200 end,
        function() view.stock.food = 129 end,
        function() view.population_cap = view.population end,
        function() buildings[pike].queue = 1 end,
        function() view.army_count, view.income.iron = 11, 0 end,
    }) do
        alarm(22, 1, 15)
        block()
        P.train_units(view, memory)
        assert(#orders == 0 and ledger.iron == 60 and um.waiting[pike] == 2)
    end
    alarm(4, 1, 0)
    P.train_units(view, memory)
    assert(#orders == 1 and orders[1] == pike and um.waiting[pike] == 1)
    for _, n in ipairs({5,10}) do
        alarm(n, 1, 0)
        P.train_units(view, memory)
        assert(#orders == 1 and orders[1] == pike and um.waiting[pike] == 1)
        assert(bank.iron == 1970 and ledger.iron == 60 and view.receipts.emergency == 1)
        assert(table.concat(logs, " "):find("slow=second", 1, true))
    end

    -- Even below six, use an affordable alternative first.
    local bow = "arch03_simple_bowman"
    local classify = R.class_of
    function R.class_of(name)
        if name == bow then return {category="soldier", domain="land", speed=2, attack=8, epoch=2} end
        return classify(name)
    end
    tech[bow] = {epoch=2, id=3018, producible=true, affordable=true, producers={C.barracks}}
    buildings[bow], prices[bow] = {id=8, queue=0, built=true}, {wood=40, gold=30}
    alarm(4, 1, 0)
    bank.gold, view.stock.gold = 3000, 3000
    view.costs = {{type=bow, military=true}}
    P.train_units(view, memory)
    assert(#orders == 1 and orders[1] == bow and view.receipts.emergency == 1)
    assert(um.waiting[pike] == 2 and ledger.iron == 60 and ledger.gold == 30)
    assert(view.stock.gold == 2970 and view.stock.iron == 2000 and bank.food == 2000)

    -- With the assault over and the main order blocked, a spare
    -- producer can replace a guard several minutes before Bronze.
    local function rebuild()
        alarm(4, 1, 0)
        memory.spears = {}
        memory.dispatch.alert = view.time
        view.threat_strength = 0
        goal.gold = 2900
        view.costs = {{type=bow, military=true}}
    end
    rebuild()
    P.train_units(view, memory)
    assert(#orders == 1 and orders[1] == bow and table.concat(logs, " "):find("rebuild=1", 1, true))
    assert(um.waiting[pike] == 2 and bank.gold == 1970 and ledger.gold == 30)
    for _, block in ipairs({
        function() production[gun] = 2 end,
        function() goal.gold = 2899 end,
        function() buildings[bow].queue = 1 end,
        function() view.income.gold = 59 end,
        function() view.stock.food = 99 end,
        function() view.era = ERA.bronze end,
        function() memory.t.deathmatch = true end,
    }) do
        rebuild()
        block()
        P.train_units(view, memory)
        assert(#orders == 0 and ledger.gold == 0)
    end
    goal.gold = 2600
    -- A Stone settlement can lose access to both nearby iron deposits.
    -- Use an affordable ranged defender during the alarm only.
    for _, attack in ipairs({false, true}) do
        alarm(4, 1, 0)
        view.epoch, view.era, view.boats = 1, ERA.stone, 0
        memory.spears = {}
        if not attack then memory.dispatch.alert = view.time end
        tech[bow].epoch = 1
        bank.gold, view.stock.gold = 3000, 3000
        view.costs = {{type=bow, military=true}}
        P.train_units(view, memory)
        assert(#orders == (attack and 1 or 0))
        if attack then assert(orders[1] == bow and view.receipts.emergency == 1) end
    end
    tech[bow], buildings[bow], prices[bow] = nil, nil, nil
    P.reserve_share, R.class_of = reserve, class_of
end

-- Check both gatherer policies through the real forecast, including
-- a metal the player can already afford and one still in short supply.
reset()
memory.t.personality = {army_floor_k=100, standing_army_k=500}
memory.cp.favorite_land, memory.rm.init = pike, true
P.forecast(view, memory)
assert(view.army_weights.food == 50 and view.army_weights.iron == 50 and view.army_weights.wood == 0)
assert(view.demand == nil and view.epoch_shortage == nil)
reset()
memory.rm.init = true
memory.t.personality = {demand_split=true, claim_needed=true}
local normal_demand = P.demand
function P.demand() return {} end
function ai.epoch(age) assert(age == 4) return {cost={iron=2200, gold=2000}} end
P.forecast(view, memory)
assert(view.demand and not view.army_weights)
assert(view.epoch_shortage.iron and not view.epoch_shortage.gold and not view.epoch_shortage.stone)
P.demand, ai.epoch = normal_demand, nil

-- Nine openings. Three orders and five paid trainees leave room for
-- exactly one favourite, even if the review runs twice.
reset()
memory.t.behavior = {citizen_percentage_k=450}
memory.t.personality.standing_army_k, memory.cp.favorite_land = 500, pike
local normal_military = U.is_military_class
function U.is_military_class(name) return name == pike or name == gun end
P.request_unit(view, memory, pike, 3)
P.request_unit(view, memory, C.citizen, 4)
production[pike] = 5
P.replenish(view, memory)
P.replenish(view, memory)
assert(um.waiting[pike] == 4 and um.waiting[C.citizen] == 4)
U.is_military_class = normal_military

-- A Stone replenishment can fund ranged support from wood and gold.
-- The same five slots include all new orders, even with two producers.
do
    local spear, sling = "inf02_spearman", "arch02_slinger"
    local count, military, paid = U.count, U.is_military_class, U.military_in_production_now
    local force
    function U.count(name) return force[name] or 0 end
    function U.is_military_class(name) return name == spear or name == sling end
    function U.military_in_production_now() return (production[spear] or 0) + (production[sling] or 0) end
    prices[spear], prices[sling] = {food=30,iron=30}, {wood=30,gold=30}
    tech[spear] = {epoch=1, id=2024, producers={C.barracks}, producible=true}
    local function opening()
        reset()
        tech[sling] = {epoch=1, id=2009, producers={C.archery_range}, producible=true}
        force = {[spear]=6, [C.barracks]=1, [C.archery_range]=1}
        view.era, view.epoch, memory.cp.favorite_land = ERA.stone, 1, spear
        memory.t.behavior = {citizen_percentage_k=450}
        memory.t.personality = {standing_army_k=500, demand_split=true}
        memory.spears = {mixed=true}
        view.stock.gold, view.stock.wood = 30, 90
    end
    opening()
    P.replenish(view, memory)
    assert(um.waiting[sling] == 3 and um.waiting[spear] == 2)
    assert(logs[#logs] == "classic_lua stone.support spears=6 requested=3 slots=5")
    assert(ledger.gold == 90 and ledger.wood == 90 and ledger.food == 60 and ledger.iron == 60)
    assert(#orders == 0 and view.stock.gold == 30, "request only, leave funding to the normal pass")
    opening()
    force[spear], force[sling], production[spear], production[sling] = 5, 1, 2, 1
    P.request_unit(view, memory, spear, 1, "raid")
    P.request_unit(view, memory, sling, 1, "defense")
    P.replenish(view, memory)
    P.replenish(view, memory)
    -- Eight spears and three slingers were already covered. One more
    -- slinger and three spears fit the remaining four queue slots.
    assert(um.waiting[sling] == 2 and um.waiting[spear] == 4)
    assert(um.req[2][1].purpose == "raid" and um.req[2][2].purpose == "defense")
    opening()
    prices[sling] = {wood=25, gold=20}
    view.stock.wood, view.stock.gold = 85, 20
    P.replenish(view, memory)
    assert(um.waiting[sling] == 3 and ledger.gold == 60)
    prices[sling] = {wood=30, gold=30}
    for _, block in ipairs({
        function() memory.spears = nil end,
        function() memory.spears = {mixed=false} end,
        function() force[spear] = 3 end,
        function() force[sling] = 3 end,
        function() tech[sling].obsolete = true end,
        function() tech[sling].epoch = 2 end,
        function() tech[sling] = nil end,
        function() force[C.archery_range] = nil end,
        function() view.stock.wood = 89 end,
        function() view.stock.gold = 29 end,
        function() view.era = ERA.copper end,
        function() memory.t.island = true end,
        function() memory.t.deathmatch = true end,
        function() memory.t.planets = true end,
        function() memory.t.personality.demand_split = false end,
    }) do
        opening()
        block()
        P.replenish(view, memory)
        assert(not um.waiting[sling] and um.waiting[spear] == 5 and ledger.gold == 0)
    end
    tech[spear], tech[sling], prices[spear], prices[sling] = nil, nil, nil, nil
    U.count, U.is_military_class, U.military_in_production_now = count, military, paid
end

reset()
local raid = {mission=2, slots=slots(pike, pike, gun)}
local guard = {mission=1, slots=slots(pike, pike)}
local wonder = {mission=2, wonder_defend=true, slots=slots(pike)}
local groups = {raid, guard, wonder}
production[pike] = 1
P.request_unit(view, memory, pike, 1)
P.reconcile(view, memory, groups, siege, false)
assert(pending("defense", pike) == 1 and pending("raid", pike) == 2 and pending("siege", gun) == 1)
assert(um.waiting[pike] == 4 and ledger.iron == 120 and ledger.wood == 150)
P.reconcile(view, memory, groups, siege, false)
assert(um.waiting[pike] == 4 and ledger.iron == 120 and ledger.wood == 150)
P.reconcile(view, memory, groups, siege, true)
assert(um.waiting[pike] == 2 and pending("defense", pike) == 1 and ledger.iron == 60)
assert(ledger.wood == 0 and view.paused == 3 and not raid.slots[1].asked and guard.slots[1].asked)
P.reconcile(view, memory, {}, siege, false)
assert(um.waiting[pike] == 1 and ledger.iron == 30 and production[pike] == 1)
assert(P.cancel_units(memory, pike, 25) == 1 and ledger.iron == 0 and um.waiting[pike] == 0)

-- Saved groups carry old unnamed orders. Preserve unrelated demand and
-- accepted training even if dispatch dissolves the raid on the first tick.
reset()
um.purposes = nil
raid.slots = {{c=pike, asked=true}, {c=pike, asked=true}}
memory.army = {groups={[7]=raid}}
production[pike] = 1
P.request_unit(view, memory, pike, 2)
P.adopt_requests(view, memory)
P.adopt_requests(view, memory)
assert(um.waiting[pike] == 1 and ledger.iron == 30 and production[pike] == 1)
P.reconcile(view, memory, {}, siege, false)
assert(um.waiting[pike] == 1)

-- The real training pass can afford one soldier. Give the defender that
-- soldier, fund a gun with other resources and explain remaining demand.
reset()
bank.iron, view.stock.iron = 30, 30
raid.slots, guard.slots = slots(gun, pike), slots(pike)
P.reconcile(view, memory, {raid, guard}, siege, false)
P.train_units(view, memory)
assert(#orders == 2 and orders[1] == pike and orders[2] == gun)
assert(view.receipts.defense == 1 and view.receipts.siege == 1 and not view.receipts.raid)
assert(pending("raid", pike) == 1 and view.stock.iron == 0 and view.stock.wood == 1850)
P.request_unit(view, memory, pike, 1, "raid")
P.report(view, memory)
assert(logs[#logs]:find("deferred=[iron=1 next=1]", 1, true), logs[#logs])

-- The same shortfall can come from a lack of income or an epoch hold.
-- Distinguish the price that cannot be paid from a protected balance.
reset()
local normal_reserve = P.reserve_share
function P.reserve_share() return 1000, {iron=2000} end
P.request_unit(view, memory, pike, 2)
P.train_units(view, memory)
P.report(view, memory)
assert(logs[#logs]:find("deferred=[reserve_iron=2]", 1, true) and #orders == 0)
P.reserve_share = normal_reserve

-- A reduced batch still has the cash for one more unit after the
-- first payment. Its waiting recruits must not be attributed to savings.
reset()
bank.iron, view.stock.iron = 75, 75
P.request_unit(view, memory, pike, 3)
P.train_units(view, memory)
P.report(view, memory)
assert(logs[#logs]:find("deferred=[batch=2]", 1, true) and #orders == 1)

-- A standing order can supply both a guard and an expedition. The
-- guarded slice gets first call on room. The rest stays behind siege.
reset()
view.population_cap = view.population + 3
P.request_unit(view, memory, pike, 6)
guard.slots, raid.slots = slots(pike, pike), slots(gun, gun, pike)
P.reconcile(view, memory, {raid, guard}, siege, false)
assert(um.waiting[pike] == 6 and ledger.iron == 180)
P.train_units(view, memory)
assert(table.concat(orders, ",") == table.concat({pike, pike, gun}, ","),
    "inherited guard priority must cover exactly two soldiers")
assert(view.receipts.defense == 2 and view.receipts.siege == 1)
assert(um.waiting[pike] == 4 and um.waiting[gun] == 1)
P.report(view, memory)
assert(logs[#logs]:find("deferred=[cap=5]", 1, true))
P.reconcile(view, memory, {}, siege, true)
assert(um.waiting[pike] == 4 and um.waiting[gun] == 0 and production[pike] == 2)
assert(ledger.iron == 180 and ledger.gold == 150, "withdrawing the request erased paid or routine supply")

-- A paid defender must not give a second recruit the same priority.
reset()
view.population_cap = view.population + 2
production[pike] = 1
P.request_unit(view, memory, pike, 6)
P.reconcile(view, memory, {guard, raid}, siege, false)
P.train_units(view, memory)
assert(orders[1] == pike and orders[2] == gun and view.receipts.defense == 1)
raid.slots, guard.slots = slots(gun, pike), slots(pike)

-- Denied work cannot consume room, money or cancel another order.
reset()
refused = pike
P.reconcile(view, memory, {raid, guard}, siege, false)
P.train_units(view, memory)
assert(#orders == 1 and orders[1] == gun and view.receipts.refused == 2)
assert(um.waiting[pike] == 2 and ledger.iron == 60 and view.stock.iron == 2000)
P.report(view, memory)
assert(logs[#logs]:find("deferred=[producer=2]", 1, true))
reset()
view.population_cap = view.population
P.reconcile(view, memory, {raid}, siege, false)
P.train_units(view, memory)
P.report(view, memory)
assert(#orders == 0 and logs[#logs]:find("deferred=[cap=2]", 1, true))

-- A baseline purchase uses the exact same outstanding slot as raid prep.
reset()
memory.t.personality.demand_split = true
raid.slots = slots(pike)
P.reconcile(view, memory, {raid}, siege, false)
P.train_units(view, memory)
assert(#orders == 1 and view.receipts.standing == 1 and um.waiting[pike] == 0)
assert(ledger.iron == 30 and #um.req[1] == 0)
P.reconcile(view, memory, {raid}, siege, false)
assert(um.waiting[pike] == 0 and ledger.iron == 30)

-- Only the strategy step can turn tactical reports into payments. Simulate
-- an urgent purchase using the same producer as the waiting guard.
reset()
memory.army = {groups={[4]=guard}}
D.needs(view).artillery = {nearby=1}
assert(#orders == 0 and #um.req[1] == 0)
for _, k in ipairs({"prepare_age","population","upgrade_lines","tower_range","food_and_mines","construct","walls",
                    "research","upkeep","scouting","shipping","missile_defense","replenish"}) do
    P[k] = function() end
end
function P.emergency(_, _, needs)
    assert(needs.artillery.nearby == 1)
    ai.train(buildings[pike].id, pike, 1)
end
view.time = 61000
P.step(view, memory)
assert(#orders == 1 and #um.req[1] == 0)

-- A fleet battle, resource scan and the construction interval can
-- coincide. Defer site searches with the queue still due. Don't skip
-- upgrades, emergency production, or maintenance on a busy turn.
do
    local used, calls, site_cost
    ai.used = function() return used, 2000000 end
    local function mark(name) calls[#calls+1]=name end
    function P.emergency() mark("defense") end
    function P.upgrade_lines() mark("upgrades") end
    function P.construct() mark("sites") used=used+site_cost end
    function P.walls() mark("walls") end
    function P.research() mark("tech") end
    function P.upkeep() mark("maintenance") end
    local function run(cost, sites)
        used, calls, site_cost = cost, {}, sites
        P.step(view, memory)
        return table.concat(calls," ")
    end
    assert(run(1765000,227000)=="defense upgrades tech maintenance")
    assert(run(1590000,227000)=="defense upgrades sites tech maintenance")
    assert(run(400000,227000)=="defense upgrades sites walls tech maintenance")
end
output("Classic purchasing rules, single payments, priorities, old queues and deferrals passed")
