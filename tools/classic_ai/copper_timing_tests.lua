-- A Stone army can meet the peacetime ratio before it can be replaced.
-- Exercise the real scheduling pass without a running simulator.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local B = require("classic_lua.build")
local P = require("classic_lua.purchasing")
local CIV = require("classic_lua.civ")

local SCHEDULE = 2500000
local home = true
local count, dropped
local workers, army = 64, 16

ai = {}
local bill = {food=1584, gold=844, iron=844}
function ai.epoch(id) return {id=id, required_sol=4, current_sol=4, cost=bill} end
function T.epoch_timer_span() return 1000000 end
function R.of_type(name) return home and name == T.C.town_center and {12} or {} end
function B.has_later_requests() return true end
function U.military(_, _, requests)
    assert(not requests)
    return army
end
function U.workers() return workers end
function P.drop_units() dropped = dropped + 1 end
function P.drop_buildings() dropped = dropped + 1 end
function P.request_research(view, _, id)
    assert(id == view.epoch + 1)
    count = count + 1
end

local function check(due, opts)
    local era = opts.era or ERA.stone
    local view = {time=opts.now or 1894391, epoch=era, era=era, enemies={{epoch=opts.enemy or era}},
        stock=opts.stock or {food=9, wood=450, stone=0, gold=50, iron=0}, income={}, boats=opts.boats or 0,
        army_count=army, income_total={food=2130, wood=101, stone=0, gold=400, iron=310}}
    view.population_cap = opts.cap or 600
    view.income = opts.income or {}
    local memory = {t={personality={demand_split=true, standing_army_k=250, epoch_pressure_start_k=900},
                       epoch_end=12, behavior={mining_limit=opts.limit or 6}, cheats={}, deathmatch=opts.dm,
                       island=opts.island}}
    if not opts.direct then memory.spears = {} end
    if opts.alert then memory.dispatch = {time=view.time, alert=view.time+1} end
    memory.t.difficulty = opts.difficulty or 1
    local crew = R.state(memory).lists
    for _, r in ipairs({"food", "gold", "iron"}) do
        local count = opts[r] or (r == "food" and 24 or 0)
        for i=1,count do crew[r][i] = i end
    end
    local civ = CIV.state(memory)
    civ.next_advance = opts.timer or SCHEDULE
    civ.epoch_t = opts.stone or 1269903
    civ.next_garrison, civ.next_repair, civ.next_fortress = 5000000, 5000000, 5000000
    civ.counts_checked = true
    count, dropped = 0, 0
    P.upkeep(view, memory)
    assert(civ.advancing == due, "advance changed at " .. view.time)
    assert(count == (due and 1 or 0) and dropped == count * 2, "unpaid requests changed before the decision")
    if due then
        if memory.spears and era == ERA.stone and not opts.dm then
            local limit = memory.spears.save_at
            assert(limit.food == 2130 + bill.food and limit.iron == 310 + bill.iron and limit.wood == 101)
            view.income_total.food = 2140
        end
        P.upkeep(view, memory)
        if memory.spears and memory.spears.save_at then
            assert(memory.spears.save_at.food == 2130 + bill.food, "renewed the replacement allowance")
        end
        assert(count == 1 and dropped == 2, "repeated an outstanding request")
    end
end

-- No personal countdown or manager slot on land. Keep the random
-- stream aligned when an age starts. A scheduled override has no draw.
do
    local m = {spears={}, t={personality={demand_split=true}, cheats={},
        behavior={epoch_frequency_min=50,epoch_frequency_max=70}}}
    local civ = CIV.state(m)
    local drawn = 0
    function ai.random(lo, hi)
        assert(lo == 50000 and hi == 70000)
        drawn = drawn+1
        return 60000
    end
    P.set_next_advance({}, m, 500, false)
    P.set_next_advance({}, m, 1000, true)
    assert(civ.next_advance == 0 and drawn == 1)
    m.rs = {pending=4}
    local share, cost = P.reserve_share({}, m)
    assert(share == 1000 and cost == bill)
    assert(not P.eligible({food=1,wood=1,stone=1,gold=1,iron=1},
        {manager_attack_wait=1}, 5000, nil, false).advance)
end

-- Reproduce 2961 with a quarter as many soldiers as workers.
check(false, {})
check(false, {now=2399999})
check(false, {now=2400000}) -- no iron crew, even after the old timer
check(true, {gold=6, iron=6})
check(false, {gold=6, iron=5})
check(true, {iron=6, stock={food=50,wood=200,stone=0,gold=844,iron=60}})
check(false, {gold=6, iron=6, boats=11}) -- 53 land workers
check(true, {gold=6, iron=6, boats=11, difficulty=2})
check(true, {food=12})
check(true, {stock={food=1584,wood=0,stone=0,gold=844,iron=844}})
check(true, {enemy=ERA.copper})
check(true, {direct=true})
check(true, {dm=true})
check(true, {direct=true, era=ERA.copper})
check(false, {direct=true, era=ERA.copper, stone=1700000})
army = 15
check(false, {direct=true})
check(true, {direct=true, now=2400000})
workers, army = 72, 0
check(true, {})
workers = 19
check(false, {era=ERA.prehistoric, food=12})
workers = 20
check(true, {era=ERA.prehistoric, food=12})
check(false, {era=ERA.prehistoric, food=18})
workers = 22
check(true, {era=ERA.prehistoric, food=18})
workers, army = 85, 21
check(false, {era=ERA.copper, gold=8, iron=12})
army = 22
check(true, {era=ERA.copper, gold=8, iron=12})
workers, army = 115, 0
check(true, {era=ERA.copper})
-- A full guard starts saving with productive jobs filled. Leave the
-- twelve spares out of the count and keep boats out of the land goal.
function P.wanted_citizens(view) return 140 + view.boats end
function B.has_later_requests() return false end
function P.future_research() return false end
function P.future_units() return false end
workers, army = 138, 72
check(true, {era=ERA.bronze, boats=10, timer=9900000})
check(false, {era=ERA.bronze, boats=11, timer=0})
check(false, {era=ERA.bronze, alert=true, timer=0})
check(false, {era=ERA.dark, timer=0}) -- the guard grows with the age
army = 18
local income = {food=158, gold=80, iron=85}
check(true, {era=ERA.bronze, income=income, timer=9900000})
check(false, {era=ERA.bronze, income=income, timer=0, difficulty=0})
income.gold = 79
check(false, {era=ERA.bronze, income=income, timer=0})
check(true, {era=ERA.bronze, income=income, difficulty=2})
army = 17
check(false, {era=ERA.bronze, income=income, difficulty=2, timer=0})
check(false, {era=ERA.bronze, cap=72, timer=0})
army = 34
check(false, {era=ERA.bronze, cap=72, timer=0})
check(true, {era=ERA.bronze, cap=68})
workers, army = 40, 2
check(true, {era=ERA.bronze, enemy=ERA.dark, alert=true})
check(true, {era=ERA.bronze, stock={food=1584,wood=0,stone=0,gold=844,iron=844}})
-- A distant timer cannot hold a ready island back. An expired one
-- can't buy the advance in place of working crews or a guard either.
workers, army = 38, 3
check(true, {island=true, boats=6, timer=9900000})
check(false, {island=true, boats=7, timer=0})
check(false, {island=true, boats=5, timer=0})
check(false, {island=true, boats=6, alert=true, timer=0})
workers = 44
check(true, {island=true, timer=9900000})
workers, army = 60, 12
check(true, {island=true, era=ERA.copper, boats=6, gold=6, iron=6})
check(false, {island=true, era=ERA.copper, boats=7, gold=6, iron=6, timer=0})
check(false, {island=true, era=ERA.copper, boats=6, gold=5, iron=6})
army = 11
check(false, {island=true, era=ERA.copper, boats=6, gold=6, iron=6})
workers, army = 102, 18
check(true, {island=true, era=ERA.bronze, gold=12, iron=12, food=18})
check(false, {island=true, era=ERA.bronze, gold=12, iron=11, food=18})
check(false, {island=true, era=ERA.bronze, gold=12, iron=12, food=17})
check(false, {island=true, era=ERA.bronze, gold=12, iron=12, food=18, limit=7})
check(false, {island=true, era=ERA.bronze, gold=12, iron=12, food=18, alert=true})
army = 17
check(false, {island=true, era=ERA.bronze, gold=12, iron=12, food=18})
workers, army = 40, 2
function B.has_later_requests() return true end
home = false
check(false, {now=2400000})
-- A site search can run out of work on the first review. A later
-- review can request one actual building. A new age still needs a
-- producer and the prerequisite to be complete.
do
    home, count, dropped = true, 0, 0
    local view = {time=60000, era=ERA.bronze, epoch=3, enemies={{epoch=4}},
        stock={food=9, wood=450, stone=0, gold=0, iron=0}, boats=0, army_count=3}
    local m = {spears={}, t={personality={demand_split=true}, epoch_end=12, behavior={}, cheats={}}}
    local civ = CIV.state(m)
    civ.next_garrison, civ.next_repair, civ.next_fortress = 5000000, 5000000, 5000000
    local missing, available, searches, requested = 1, false, 0, 0
    function ai.epoch(id) return {id=id, required_sol=2, current_sol=2-missing, cost=bill} end
    function ai.techs()
        return {{id=30,makes=T.C.barracks,counts_toward_epoch=true,producible=true,cost={wood=225}}}
    end
    function B.find_site()
        searches = searches+1
        if available then return 20, 30 end
    end
    function R.class_of() return {building=true} end
    function P.request_building(_, _, name) assert(name == T.C.barracks) requested = requested+1 end
    local function step(checked)
        view.time = view.time+1000
        civ.counts_checked = checked
        R.begin_step(view)
        P.upkeep(view, m)
    end
    step(true)
    assert(civ.retry_sol and not civ.sol_requested and requested == 0)
    local before = searches
    available = true
    step(false)
    assert(searches == before, "do not spend the site budget every step")
    step(true)
    step(true)
    assert(requested == 1 and civ.sol_requested and not civ.retry_sol and count == 0)
    missing = 0
    step(false)
    assert(count == 1 and dropped == 2 and not civ.sol_requested)
    -- The first building keeps running out of probes. Each search
    -- gets a fresh budget, so the second building can still succeed.
    local spent, visits = false, {}
    function ai.techs()
        return {
            {id=10,makes=T.C.stable,counts_toward_epoch=true,producible=true,cost={wood=200}},
            {id=19,makes=T.C.hospital,counts_toward_epoch=true,producible=false,cost={wood=50}},
            {id=30,makes=T.C.barracks,counts_toward_epoch=true,producible=true,cost={wood=225}},
        }
    end
    function R.site_budget_spent() return spent end
    function B.find_site(_, _, name)
        visits[#visits+1] = name
        if name == T.C.stable then spent = true end
        if not spent and name == T.C.barracks then return 4, 5 end
    end
    assert(not P.meet_requirements(view, m, 1))
    assert(civ.sol_after == 10 and visits[1] == T.C.stable)
    civ.retry_sol, spent, visits = true, false, {}
    assert(P.meet_requirements(view, m, 1))
    assert(not civ.sol_after and visits[1] == T.C.barracks and requested == 2)
    -- A Fortress has a separate category in the engine but is built
    -- by either citizen. A real unit still goes to its trainer.
    local tech = {id=3072,makes="b_fortress",producers={T.C.citizen,T.C.female_citizen},
        counts_toward_epoch=true,producible=true,cost={wood=350},researched=true}
    function ai.techs() return {tech} end
    function B.find_site() return 4, 5 end
    function R.class_of() return {building=false} end
    local buildings, units = 0, 0
    function P.request_building(_, _, name, append)
        assert(name == "b_fortress" and append)
        buildings = buildings+1
        return {}
    end
    function P.request_unit(_, _, name, n)
        assert(name == "soldier" and n == 1)
        units = units+n
    end
    assert(P.meet_requirements(view, m, 2) and buildings == 2 and units == 0)
    tech.makes, tech.producers = "soldier", {T.C.barracks}
    assert(P.meet_requirements(view, m, 1) and buildings == 2 and units == 1)
end
print("Copper request timing, queues, catch-up, producer and other starts checked")
