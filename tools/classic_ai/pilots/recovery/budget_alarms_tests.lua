-- Exercise the real queue and budget on a small defending-town fixture.
package.path = "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local U = dofile(assert(arg[1]))
package.loaded["classic_lua.units"] = U
local view, memory, um, share, waiting, active, workers, fail, possible, cash, attempts, log
local budget = {food=2640, iron=1320, gold=1320}
local costs = {spear={food=30, iron=30}, bow={wood=40, gold=30}, ship={food=30}, scout={food=30}, samson={food=30},
    [C.citizen]={food=50}}
local write = print
function print(s) log[#log+1] = s end
ai = {
    units=function() return {} end,
    get=function() return {} end,
    class=function(c)
        return {category=c == "ship" and "ship" or "soldier", attack=c == "scout" and 0 or 1,
            domain="land", speed=100, ai_kind=c == "samson" and 20 or 6}
    end,
    techs=function(q)
        assert(q.id == 2024)
        return {{producible=possible, affordable=cash}}
    end,
    train=function(id, class, n)
        assert(id == 8 and n == 1)
        attempts[#attempts+1] = class
        return fail and "blocked" or "ok"
    end,
}
function U.workers() return workers end
function U.reserve_share() return share, budget end
function U.cost(class) return assert(costs[class]) end
function U.class_tech() return {id=2024, epoch=2} end
local paid_units = U.military_in_production_now
function U.military_in_production_now() return active end
function U.producers()
    return {{id=9,queue=waiting}, {id=8,queue=waiting}, {id=7,queue=waiting+1}}
end
local function request(c, n)
    um.req[3][#um.req[3]+1] = {class=c, n=n}
    um.waiting[c] = n
end
local function setup()
    view = {time=4799060, era=ERA.copper, epoch=2, population_cap=400, population=114,
        army_count=0, army_strength=0, threat_strength=4740,
        stock={food=2807,wood=40,stone=101,gold=428,iron=1271},
        income={food=246,wood=12,stone=0,gold=15,iron=167}}
    memory = {t={cheats={}, personality={demand_split=true},epoch_count=4}, civ={advancing=true}}
    um, share, waiting, active, workers = U.state(memory), 1000, 0, 0, 100
    fail, possible, cash, attempts, log = false, true, true, {}, {}
    R.begin_step(view)
end
local function step()
    U.update(view, memory)
end
setup()
request("bow", 1)
request("spear", 14)
request("spear", 3)
um.waiting.spear=17
step()
assert(#attempts == 1 and attempts[1] == "spear", "missing single reserve-funded defender")
assert(um.waiting.spear == 16 and um.req[3][2].n == 13 and um.req[3][3].n == 3)
assert(um.waiting.bow == 1 and #log == 1 and log[1]:find("slow=gold draw=iron cost=30 income=167",1,true))

-- The recovery boundary is inclusive. A missing gold income protects gold.
setup()
workers, view.army_count, view.income.gold = 12, 7, 0
view.stock.iron, view.income.iron = 1290, 60
request("spear",1)
step()
assert(#attempts == 1 and um.waiting.spear == 0 and #um.req[3] == 0)
for _, vary in ipairs({
    function() view.army_count=8 end,
    function() view.army_strength=view.threat_strength end,
    function() view.era=ERA.stone end,
    function() view.population=view.population_cap end,
    function() workers=11 end,
    function() waiting=1 end,
    function() active=1 end,
    function() possible=false end,
    function() cash=false end,
    function() share=999 end,
    function() memory.civ.advancing=false end,
    function() memory.t.personality.demand_split=false end,
    function() memory.t.deathmatch=true end,
    function() memory.t.island=true end,
    function() memory.t.planets=true end,
    function() view.stock.gold=1275 end, -- exactly three periods short
    function() view.stock.iron=29 end,
    function() view.stock.iron=1182 end, -- one unit short after a full period
    function() view.stock.iron=1320; view.income.iron=59 end,
    function() view.stock.food=129; view.income.food=4000 end,
}) do
    setup()
    vary()
    request("spear",14)
    step()
    assert(#attempts == 0 and um.waiting.spear == 14 and #log == 0, "unexpected emergency order")
end
setup()
view.stock.food, view.income.food = 2640, 200
request("ship",1)
request("scout",1)
if arg[2] == "line" then request("samson",1) end
step()
assert(#attempts == 0)
setup()
fail=true
request("spear",1)
step()
assert(#attempts == 1 and um.waiting.spear == 1 and um.req[3][1].n == 1 and #log == 0)
-- An ordinary purchase uses the normal queue even far from an attack.
setup()
view.threat_strength, view.stock.iron = 0, 1500
request("spear",1)
step()
assert(#attempts == 1 and um.waiting.spear == 0 and #log == 0)
if arg[3] == "lastfour" then
    local function late()
        setup()
        view.era, view.epoch, view.army_count = ERA.bronze, 3, 3
        -- The age will take several income periods even before paying.
        view.stock.iron, view.income.iron = 600, 60
        request("spear", 3)
    end
    late()
    step()
    assert(#attempts == 1 and um.waiting.spear == 2 and um.req[3][1].n == 2,
        "expected one soldier from a thin defense")
    assert(#log == 1 and log[1]:find("urgent.train class=spear", 1, true))
    for _, vary in ipairs({
        function() view.army_count=4 end,
        function() view.era, view.epoch=ERA.copper, 2 end,
        function() view.income.iron=59 end,
        function() view.stock.iron=29 end,
        function() view.stock.food, view.income.food=129, 4000 end,
        function() view.threat_strength=view.army_strength end,
        function() active=1 end,
        function() waiting=1 end,
        function() memory.t.deathmatch=true end,
    }) do
        late()
        vary()
        step()
        assert(#attempts == 0 and um.waiting.spear == 3 and #log == 0)
    end
    late()
    fail=true
    step()
    assert(#attempts == 1 and um.waiting.spear == 3 and #log == 0)
    -- A later request which the existing income check can fund wins.
    late()
    view.stock.gold, view.income.gold = 1310, 90
    request("bow",1)
    step()
    assert(#attempts == 1 and um.waiting.spear == 3 and um.waiting.bow == 0)
    assert(#log == 1 and log[1]:find("relief.train class=bow", 1, true))
end
if arg[4] == "dockfour" then
    ai.units = function() return {101, 102} end
    ai.get = function() return {producing={30, 41}, queued={{31, 42}, {31}}} end
    U.tree = function()
        return {byId={[30]={makes="frigate"}, [31]={makes="galley"},
            [41]={makes="spear"}, [42]={makes="citizen"}}}
    end
    R.class_of = function(name)
        if name == "citizen" then return {category="citizen", domain="land", attack=1} end
        if name == "spear" then return {category="soldier", domain="land", attack=2} end
        return {category="ship", domain="sea", attack=5}
    end
    assert(paid_units(view) == 4)
    assert(paid_units(view,true) == 1, "a ship occupied a defender slot")
end
write("Checked single defender, protected income, idle queue and rejected orders")
