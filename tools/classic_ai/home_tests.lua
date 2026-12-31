-- Run from the repository root with Lua. Exercise Classic's managers
-- directly, with a small town and the engine orders recorded below.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local function load_classic(module)
    local value = dofile(root .. module .. ".lua")
    package.loaded["classic_lua." .. module] = value
    return value
end

local function helper(parent, name)
    for i=1,math.huge do
        local key, fn = debug.getupvalue(parent, i)
        assert(key, name)
        if key == name then return fn end
    end
end

local T = load_classic("tune")
local C = T.C
local R = load_classic("resource")
local B = load_classic("build")
local U = load_classic("units")
local E = load_classic("econ")
local X = load_classic("explore")
package.loaded["classic_lua.research"] = {}
local V = load_classic("civ")
local P = require("classic_lua.purchasing")
local dog = "domestic_wolf"
local units, records, tech, crew = {}, {}, {}, {}
local started, unfinished
local view = {time=1, epoch=0, era=ERA.prehistoric, town_x=10, town_y=10, stock={food=800, wood=600, gold=0, iron=0, stone=0}}
local function fresh()
    return {spears={}, cp={explore_enabled=false}, t={epoch_count=ERA.space + 1, difficulty=1, personality={}, behavior={
        drop_off_distance=6, units_per_temple=1, temple_max=5, num_land_explorers=1}}}
end
ai = {}
function ai.keys(t)
    local a = {}
    for k in pairs(t) do a[#a+1]=k end
    table.sort(a)
    return a
end
function ai.units(q)
    if type(q.type) == "table" then return {9} end
    if q.category == "citizen" or q.type == nil then return crew end
    return units[q.type] or {}
end
function ai.unit(id) return records[id] end
function ai.class(k) return {size=k == "mine" and 1 or 2, building=k == C.temple, domain="land"} end
function U.class_tech(_, class) return tech[class] end
function U.in_production() return started end
function U.cost(k) return {food=50, wood=k == C.settlement and 100 or 0} end
function U.has_unfinished() return unfinished end
function P.can_afford() return true end
function U.tree() return {byClass={}} end

local trained, taken, explored = 0, 0, 0
function ai.train(ids, k, n)
    assert(ids[1] == 9 and k == dog and n == 1)
    trained = trained + 1
    records[9] = {id=9, queue=1}
    return "ok", nil, 1
end
function ai.take(ids) taken = ids[1] end
function ai.explore(ids) explored = ids[1] end
local function scout(m)
    R.begin_step(view)
    records[9] = {id=9, queue=0}
    assert(R.unit(9).queue == 0)
    view.needs = {}
    X.step(view, m)
    P.scouting(view, m, view.needs)
    view.time = view.time + 30000
end
local m = fresh()
tech[dog] = {producible=true}
scout(m)
assert(trained == 1, "a food-funded opening can scout before having metal")
assert(R.unit(9).queue == 1)
scout(m)
assert(trained == 1)
units[dog] = {4}
records[4] = {type=dog, id=4, action="idle"}
scout(m)
assert(taken == 4 and explored == 4 and #m.ex.ids == 1)

-- The army may have added the dog to the town guard while the
-- explorer was waiting for its next check. Transfer it exactly once.
local tactics = require("lib.tactics").opts
local previous = tactics.pool
tactics.pool = true
local pool = {role="pool", units={5,4,6}, aims={[4]=121, [5]=33}}
local waiting = fresh()
waiting.army = {groups={[2]=pool}}
taken, explored = nil, nil
scout(waiting)
assert(taken == 4 and explored == 4 and #waiting.ex.ids == 1 and waiting.ex.ids[1] == 4)
assert(#pool.units == 2 and pool.units[1] == 5 and pool.units[2] == 6)
assert(pool.aims[4] == nil and pool.aims[5] == 33)
scout(waiting)
assert(#waiting.ex.ids == 1 and #pool.units == 2)
-- A pause for idle workers leaves the standing canine scout on duty.
waiting.dispatch = {scout_after=view.time + 600000}
waiting.cp.explore_enabled = true
explored = nil
local saved_era, saved_time = view.era, view.time
view.era = ERA.copper
scout(waiting)
assert(explored == 4)
view.era, view.time = saved_era, saved_time
tactics.pool = previous
units[dog], records[4] = nil, nil
scout(m)
assert(trained == 1 and #m.ex.ids == 0)
m, view.stock.food = fresh(), 500
scout(m)
assert(trained == 1, "reserve the citizen batch")
for i=1,15 do crew[i]=i end
started = true
scout(m)
assert(trained == 1, "a queued scout already fills the request")
started = false
scout(m)
assert(trained == 2)
m = fresh()
m.spears = nil
scout(m)
assert(trained == 2)

-- A poorer start may pay for a first scout late in Prehistoric.
local saved_time, saved_stock = view.time, view.stock.food
m = fresh()
view.time, view.stock.food = 16 * 60000, 49
scout(m)
assert(trained == 2, "insufficient food")
view.stock.food = 50
scout(m)
assert(trained == 3, "train the first affordable dog while still in Prehistoric")
view.time = view.time + 180000
scout(m)
assert(trained == 3, "do not replace a dead dog")
m, view.epoch, view.era = fresh(), 1, ERA.stone
scout(m)
assert(trained == 3, "do not place a new opening scout order after Stone")
view.time, view.stock.food, view.epoch, view.era = saved_time, saved_stock, 0, ERA.prehistoric
records[9] = nil

-- On islands a town can train citizens for its own garrison.
do
    local fill = helper(P.upkeep, "fill_garrison")
    local train, class_of, citizens = ai.train, R.class_of, crew
    crew = {}
    function R.class_of() return {garrison=8} end
    function ai.train(id, kind, n)
        assert(id == 300 and kind == C.citizen and n == 5)
        records[id] = {id=id, type=C.town_center, queue=n}
        return "ok", nil, n
    end
    records[300] = {id=300, type=C.town_center, queue=0}
    R.begin_step(view)
    fill(view, {t={island=true}}, 300)
    assert(R.unit(300).queue == 5)
    records[300] = nil
    ai.train, R.class_of, crew = train, class_of, citizens
end

local settle = helper(P.food_and_mines, "settlement_for")
function ai.get() return {gathers={"iron"}, target={90}} end
function ai.can_place() return true end
function U.drop_class() return C.settlement, {producible=true} end
records[90] = {type="mine", kind="iron", id=90, x=16, y=10}
local workers, threatened, built = 3, false, 0
function R.gatherers() return workers end
function R.enemy_near() return threatened end
function ai.build(ids, k, x, y)
    assert(ids[1] == 1 and k == C.settlement and x == 14 and y == 10)
    built = built + 1
    return "ok"
end
local function mine(x, expected)
    m = fresh()
    R.state(m).settle_enabled = true
    units[C.capitol] = {99}
    records[99] = {type=C.capitol, x=x, y=9, built=true}
    R.begin_step(view)
    local before = built
    settle(view, m)
    assert(built - before == expected)
end
mine(11, 1) -- ordinary six-tile rule would have kept the longer walk
mine(13, 0) -- already served
workers = 2
mine(11, 0)
workers, view.stock.wood = 3, 499
mine(11, 0)
view.stock.wood, threatened = 500, true
mine(11, 0)
threatened, unfinished = false, true
mine(11, 0)
unfinished = false
view.epoch, view.era = 1, ERA.stone
mine(1, 1) -- the usual long-distance drop still works
local fits = E.storage_fits
assert(fits(C.settlement, records[90], 12, 10, 6, true, false), "a blocked edge still allows ordinary storage")
assert(not fits(C.settlement, records[90], 12, 10, 6, true, true), "save early wood for a flush drop")
mine(11, 1)
assert(not fits(C.settlement, records[90], 12, 10, 6, true, false), "do not duplicate a nearby drop")

-- The first remote berry drop can land just outside the preferred
-- placement radius. Don't spend another 100 wood until workers arrive.
do
    local patches = helper(P.food_and_mines, "settle_patches")
    local find, ledger, old_tech = ai.find_site, U.ledger_cost, tech[C.settlement]
    tech[C.settlement] = {epoch=0}
    function U.ledger_cost() return {wood=100} end
    function ai.find_site(class,x,y)
        assert(class == C.settlement)
        return x, y-2
    end
    local old_workers = workers
    local function forage(x, dx, dy, n, expected, mode)
        local town = fresh()
        town.spears = nil
        town.t.personality.demand_split = true
        if mode then town.t[mode] = true end
        local rm = R.state(town)
        rm.settle_enabled, rm.centres = true, {{active=true,u={190}}}
        records[190] = {id=190, kind="food", type=C.forage_bush, x=x, y=20, amount=500}
        units[C.settlement] = dx and {191} or {}
        records[191] = dx and {id=191, type=C.settlement, x=x+dx, y=20+dy, built=true}
        workers = n
        local now = {time=100000, era=ERA.stone, epoch=1, town_x=10, town_y=20}
        R.begin_step(now)
        patches(now, town)
        assert(B.is_queued(town, C.settlement) == expected, "berry drop at " .. x)
        assert(rm.needs.wood == (expected and 100 or 0))
    end
    forage(22, -5, 1, 0, false) -- (62,68) relative to the berries at (67,67)
    forage(21, -5, 1, 0, true)
    forage(22, -5, 1, 1, true)
    forage(22, -5, 1, 0, true, "deathmatch")
    forage(22, -5, 1, 0, true, "island")
    forage(22, -5, 1, 0, true, "planets")
    forage(22, -8, -1, 0, false) -- center is exactly 6 + half the size away
    forage(22, -9, -1, 0, true)
    forage(22, -3, -1, 2, false)
    forage(22, nil, nil, 0, true)
    units[C.settlement], records[190], records[191], workers = nil, nil, nil, old_workers
    ai.find_site, U.ledger_cost, tech[C.settlement] = find, ledger, old_tech
end

local counts = helper(P.upkeep, "check_building_counts")
tech[dog], tech[C.temple] = nil, {available=true, epoch=0}
crew = {1,2,3}
for _,id in ipairs(crew) do records[id] = {type=C.citizen} end
-- A builder can be unavailable long enough for the Temple backlog to
-- clear. Release exactly the stale order's share of the needs ledger.
do
    local ledger, saved_crew = U.ledger_cost, crew
    crew = {}
    function U.ledger_cost() return {wood=225, stone=50} end
    tech[C.temple].producible = true
    local busy = {built=true, producing=7, queued={8}}
    local function pending(existing, deathmatch, expected)
        local town = fresh()
        town.t.deathmatch = deathmatch
        local v = {epoch=2, era=ERA.copper, time=1}
        units[C.temple], records[5] = {5}, busy
        R.begin_step(v)
        P.add_costs(town, {wood=10, stone=5}, 1)
        P.request_building(v, town, C.temple, false, false)
        P.construct(v, town)
        assert(B.is_queued(town, C.temple), "no builder is available yet")
        v.time = 30001
        units[C.temple] = {}
        for i, record in ipairs(existing) do
            units[C.temple][i], records[4+i] = 4+i, record
        end
        R.begin_step(v)
        P.construct(v, town)
        assert(B.is_queued(town, C.temple) == expected)
        assert(town.rm.needs.wood == (expected and 235 or 10))
        assert(town.rm.needs.stone == (expected and 55 or 5))
    end
    pending({}, false, true) -- The only Temple fell.
    pending({busy, busy}, false, true)
    pending({busy, {built=true, producing=7, queued={}}}, false, false)
    pending({{built=false}}, false, false)
    pending({{built=true}}, true, true)
    U.ledger_cost, crew = ledger, saved_crew
    tech[C.temple].producible = nil
end

local orders = 0
function P.request_building(_, _, k)
    assert(k == C.temple)
    orders = orders + 1
end
local function temples(t, expected, deathmatch)
    m = fresh()
    m.t.deathmatch = deathmatch
    V.state(m).counts_enabled = true
    units[C.temple], records[5], orders = t and {5} or {}, t, 0
    local filtered, scans = ai.units, 0
    function ai.units(q)
        if next(q) then return filtered(q) end
        scans = scans + 1
        if t then t.type = C.temple end
        return t and {1,2,3,5} or {1,2,3}
    end
    R.begin_step(view)
    counts(view, m)
    ai.units = filtered
    assert(scans == 1)
    assert(orders == expected)
end
temples(nil, 1)
temples({built=false}, 0)
temples({built=true}, 0)
temples({built=true, producing=8}, 0)
temples({built=true, producing=8, queued={9}}, 1)
temples({built=true}, 1, true)
print("Classic Canine Scout, iron storage and Temple checks passed")

-- A regular farm request and an extra Granary for spare workers are
-- different paths. Only the latter needs an unmet demand for food.
local wanted = helper(E.update, "update_wanted")
function P.wanted_citizens() return 30 end
function U.workers() return 20 end
function P.reserve_share() return 0 end
function E.gather_capacity(_, _, kind) return kind == "food" and 10 or 0 end
function P.request_building(_, _, k)
    assert(k == C.granary)
    orders = orders + 1
end
m, orders = fresh(), 0
view.epoch, view.era, view.town_x, view.time = 2, ERA.copper, -1, 125000
m.t.personality.demand_split = true
m.t.personality.floor_k = {food=0, wood=0, stone=0, gold=0, iron=0}
local rm = R.state(m)
for i = 1, 20 do rm.lists.idle[i] = i end
local function extra(food, foundations, expected)
    view.stock.food = food
    units[C.farm] = foundations
    R.begin_step(view)
    view.needs, view.demand = {}, P.demand(view, m)
    wanted(view, m)
    helper(P.food_and_mines, "granary_demand")(view, m, view.needs.employment)
    assert(orders == expected)
end
-- Ten open jobs on islands, a full replacement batch on land.
m.t.island = true
extra(500, {}, 0)
m.t.island = false
extra(750, {}, 0)
local foundations = {121,122,123,124,125}
for i, id in ipairs(foundations) do
    records[id] = {id=id, type=C.farm, built=false, x=20*i, y=42}
end
local nearby = R.enemy_near
function R.enemy_near(x) return x == 20 end
-- Count past the first four IDs when one of those fields is unsafe.
extra(749, foundations, 0)
extra(749, {122,123,124,125}, 0)
extra(749, {121,122,123,124}, 1)
extra(0, {}, 1)
view.time = view.time + 60000
-- A recent hit also makes a foundation unavailable to builders.
rm.danger = {{x=40, y=42, t=view.time}}
extra(749, foundations, 2)
rm.danger = nil
R.enemy_near = nearby
view.time = view.time + 60000
extra(0, foundations, 2)
print("Classic spare worker and farm capacity checks passed")

-- Reassign idle plots after a raid without increasing the population cap
-- or queuing another Granary for the spare woodcutters.
local live = {101,102,103,104}
for _, id in ipairs(live) do
    records[id] = {id=id, type=C.farm, built=true, x=id, y=42}
end
records[104].built = false
local normal_units = ai.units
function ai.units(q)
    if q.type == C.farm and q.built == false then return {104} end
    return normal_units(q)
end
function R.gatherers(id) return id == 101 and 1 or 0 end
function R.enemy_near(x) return x == 102 end
units[C.farm] = live
R.begin_step(view)
local open = R.farms(m, true, 1)
assert(#open == 1 and open[1].id == 103)
rm.danger = {{x=103, y=42, t=view.time}}
assert(#R.farms(m, true, 8) == 0 and #R.farms(m, false, 8) == 0)
rm.danger = nil
view.time = view.time + 60000
for i = 21, 32 do rm.lists.idle[i] = i end
extra(749, live, 2)
assert(rm.wanted.food == 11, "one safe vacancy should raise the food target by one")
extra(750, live, 2)
assert(rm.wanted.food == 10, "full stores should not pull woodcutters back to farming")
for id = 105, 114 do
    records[id] = {id=id, type=C.farm, built=true, x=id, y=42}
    live[#live+1] = id
end
extra(0, live, 2)
assert(rm.wanted.food == 18, "offer at most one ring of additional jobs per pass")
rm.uses_fishing = true
extra(0, live, 2)
assert(rm.wanted.food == 10)
print("Classic safe farm reassignment checks passed")

-- Reproduce the playtest's shortage. Keep the safety check on
-- both complete fields and unfinished plots even with spare workers.
m.town_x, m.town_y = 92, 42
rm.granary_more_t, rm.uses_fishing = view.time, false
for id=1,79 do rm.lists.wood[id] = 200+id end
for id=1,6 do rm.lists.food[id] = 300+id end
view.stock.wood = 2951
extra(46, {102}, 2)
assert(rm.wanted.food == 10 and #R.farms(m, true, 8) == 0)
records[102].built = false
R.begin_step(view)
assert(#R.farms(m, false, 8) == 0)
records[102].built = true
extra(46, {103}, 2)
assert(rm.wanted.food == 11 and #R.farms(m, true, 8) == 1)
print("Classic field shortage checks passed")

-- A hippo near town can lead the entire crew into a stronger herd.
local S = load_classic("spears")
local hunt = helper(S.home, "game_near_home")
local classes = {hippo={family=0x11, attack=8}, elephant={family=0x11, attack=12}}
function R.class_of(name) return classes[name] end
function R.drop_near() return true end
function R.gatherers() return 0 end
function R.enemy_near() return false end
view.epoch, view.era, view.town_x, view.town_y = 0, ERA.prehistoric, 20, 20
m = fresh()
records[201] = {id=201, type="hippo", x=21, y=20, amount=290}
records[202] = {id=202, type="elephant", x=22, y=20, amount=290}
records[203] = {id=203, type="hippo", x=10, y=20, amount=290}
local herd = {201}
function ai.resources(q)
    local found = {}
    for _, id in ipairs(herd) do
        local u = records[id]
        if R.d2(u.x, u.y, q.near[1], q.near[2]) <= q.near[3]^2 then found[#found+1] = id end
    end
    return found
end
R.begin_step(view)
assert(hunt(view, m).id == 201)
herd = {201,202}
assert(hunt(view, m) == nil)
herd = {201,202,203}
assert(hunt(view, m).id == 203, "keep looking for a safer hunt")
records[202].amount = 0
assert(hunt(view, m).id == 201)
print("Classic herd safety checks passed")

-- Reproduce the two assignment passes after switching a woodcutter
-- to a field. Cargo can still describe the last job on the way there.
do
    local assign = helper(E.update, "assign_gatherers")
    package.loaded["classic_lua.ferry"] = {busy=function() return false end}
    local state = fresh()
    state.t.personality.moves_per_cycle = 3
    local jobs = R.state(state)
    jobs.lists.food = {1,2}
    jobs.lists.wood = {3,4}
    jobs.lists.gold = {5}
    jobs.wanted.food, jobs.wanted.wood, jobs.wanted.gold, jobs.wanted.iron = 2, 1, 1, 1
    records[501] = {type=C.farm}
    records[502] = {type=C.robotic_farm}
    records[503] = {type="tree", kind="wood"}
    records[504] = {type="mine", kind="gold"}
    function ai.units(q) return q.category == "citizen" and {1,2,3,4,5} or {} end
    function ai.get()
        return {action={"gather","gather","gather","gather","gather"},
            gathers={"wood","gold","food","wood","wood"}, target={501,502,503,503,504},
            category={}, x={}, y={}, inside={}, waiting={}}
    end
    function ai.stop() error("a farmer was stopped to cover the iron shortage") end
    for _, time in ipairs({4602581, 4612841}) do
        local now = {time=time, epoch=2, era=ERA.copper, town_x=35, town_y=70}
        R.begin_step(now)
        assign(now, state)
    end
    assert(table.concat(jobs.lists.food, ",") == "1,2")
    assert(table.concat(jobs.lists.wood, ",") == "3,4")
    assert(table.concat(jobs.lists.gold, ",") == "5")
end
print("Classic farm cargo checks passed")

-- A builder at the end of the wood list blocks that list. The
-- economy can stop a miner next, then send them to a tree when
-- the requested food job cannot be filled.
do
    local assign = helper(E.update, "assign_gatherers")
    local release = helper(assign, "rebalance")
    local fallback = helper(assign, "assign_idle_gatherers")
    local now, state = {time=4912410, epoch=3, era=ERA.bronze, stock={wood=600}}, fresh()
    R.begin_step(now)
    state.t.personality.moves_per_cycle = 1
    local jobs = R.state(state)
    jobs.lists.wood, jobs.lists.iron = {1,2,3,4}, {5,6,7}
    jobs.wanted.food, jobs.wanted.wood = 1, 1
    records[301], records[308] = {built=false}, {kind="iron"}
    local miner = {id=7, action="gather", target=308}
    function ai.stop(ids) assert(ids[1] == 7); return "ok", "none", 1 end
    release(now, state, {[4]={id=4, action="build", target=301}, [7]=miner})
    assert(jobs.lists.idle[1] == 7)
    function R.find_resource_target() return nil end
    function R.find_forest_target() return {id=447, kind="wood"} end
    function ai.gatherers() return {} end
    local original_print, line = print
    print = function(s) line = s end
    function ai.gather() return "refused" end
    fallback(now, state, {miner})
    assert(line == nil)
    function ai.gather(ids, target) assert(ids[1] == 7 and target == 447) return "ok" end
    fallback(now, state, {miner})
    print = original_print
    assert(line == "classic_lua crew.fallback worker=7 kind=iron mine=308 tree=447 crew=3 want=0 wood=4 wantwood=1 tail=build")
    assert(jobs.lists.wood[5] == 7)
end
print("Classic fallback trace checks passed")

-- Seed 433 lost most of its wood list to a naval recall. The next
-- batch of miners went to a tree during the wood demand pass.
do
    local assign = helper(E.update, "assign_gatherers")
    local now, state = {time=3711574, epoch=2, era=ERA.copper}, fresh()
    R.begin_step(now)
    state.t.personality.moves_per_cycle = 3
    local jobs = R.state(state)
    jobs.lists.iron, jobs.wanted.wood = {1,2,3,4,5}, 15
    records[294] = {kind="iron"}
    function ai.units(q) return q.category == "citizen" and {1,2,3,4,5} or {} end
    function ai.gatherers() return {} end
    function ai.get()
        return {action={"gather","gather","gather","gather","gather"},
            gathers={"iron","iron","iron","iron","iron"}, target={294,294,294,294,294},
            category={}, x={}, y={}, inside={}, waiting={}}
    end
    function ai.stop() return "ok", "none", 1 end
    function ai.gather(_, target) assert(target == 350) return "ok" end
    function R.find_forest_target() return {id=350, kind="wood"} end
    package.loaded["classic_lua.ferry"] = {busy=function() return false end, due=function() return false end}
    local original_print, trace = print, {}
    print = function(s) trace[#trace+1] = s end
    assign(now, state)
    print = original_print
    assert(#trace == 3 and trace[1]:find("crew.demand worker=5 kind=iron mine=294 tree=350", 1, true))
    assert(table.concat(jobs.lists.wood, ",") == "5,4,3")
end
print("Classic wood demand trace checks passed")
