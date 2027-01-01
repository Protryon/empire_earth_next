-- Run from the repository root. Drive the actual militia and patrol
-- managers with deterministic positions, visibility and order receipts.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local root = "data/ai/classic_lua/"
local T = dofile(root .. "tune.lua")
package.loaded["classic_lua.tune"] = T
local R = dofile(root .. "resource.lua")
package.loaded["classic_lua.resource"] = R
local U = dofile(root .. "units.lua")
package.loaded["classic_lua.units"] = U
local M = dofile(root .. "militia.lua")
local P = require("classic_lua.purchasing")
local function ids(n)
    local t = {}
    for i = 1, n do t[i] = i end
    return t
end

local records, residents, troops, raiders = {}, {1, 2}, {6, 5, 4}, {12, 11, 10}
local orders, radius, rejected, blocked = {}, nil, false, {}
local function add(id, kind, x, y, owner, category)
    local u = {id=id, type=kind, player=owner or 1, x=x, y=y, attack=4, hp=100,
               category=category or "soldier", speed=60}
    records[id] = u
    return u
end
add(1, "citizen", 15, 10, 1, "citizen")
add(2, "citizen", 16, 10, 1, "citizen")
add(3, "b_guard_tower", 21, 10, 1, "building").hp = 30000
for i = 4, 9 do add(i, "infantry", 12 + i, 10) end
for i = 10, 12 do add(i, "sword", i + 6, 10, 2) end

ai = {}
function ai.unit(id) return records[id] end
function ai.keys(t)
    local list = {}
    for id in pairs(t) do list[#list + 1] = id end
    table.sort(list)
    return list
end
function ai.can_hurt(kind) return kind ~= "medic" end
function ai.reach(x, y, a, b) return not blocked[x] and not blocked[a] end
function ai.seen(q) return raiders end
function ai.units(q)
    if q.category == "citizen" then return residents end
    if q.category == "building" then return {3} end
    assert(q.category == "soldier")
    radius = q.near[3]
    local list = {}
    for _, id in ipairs(troops) do
        local u = records[id]
        if R.d2(u.x, u.y, q.near[1], q.near[2]) <= radius ^ 2 then list[#list + 1] = id end
    end
    return list
end
function ai.attack(list, target)
    orders[#orders + 1] = table.concat(list, ",") .. ">" .. target
    if rejected then return "refused", nil, 0 end
    return "ok", nil, #list
end
function ai.move(list, x, y, opts)
    assert(opts.forced)
    orders[#orders + 1] = "run " .. table.concat(list, ",") .. "@" .. x .. "," .. y
end
function R.drops() return {{built=true, x=4, y=8}} end
local function fresh(town)
    return {me=1, town_x=town, town_y=10, cp={epoch=2, era=ERA.copper}, t={epoch_count=ERA.space + 1, personality={militia=true, militia_towers=true}}}
end
local function hit(m, ms)
    orders = {}
    M.on_events(m, {{kind="attacked", unit=1, attacker=10}}, ms)
    return table.concat(orders, " ")
end

-- A crowded raid must finish in one micro step without repurposing workers.
do
    local old_residents, old_troops, old_raiders = residents, troops, raiders
    local old_x = records[10].x
    records[10].x = 25
    residents, troops, raiders = {1}, {}, {10}
    local function resident(x, y)
        local id = 100 + #residents
        add(id, "citizen", x, y, 1, "citizen")
        residents[#residents + 1] = id
    end
    resident(15, 10)   -- same tile as the victim, but safe
    resident(20, 10)   -- five tiles from the last archer
    resident(20, 11)   -- just outside
    resident(21, 13)   -- exact diagonal boundary
    resident(21, 13)
    resident(22, 10)   -- three tiles from the melee units
    for x = 5, 19 do
        for y = 0, 20 do
            if #residents < 200 and (x - 15)^2 + (y - 10)^2 <= 100 then resident(x, y) end
        end
    end
    for id = 501, 559 do
        add(id, "sword", 25, 10, 2)
        raiders[#raiders + 1] = id
    end
    records[559].range = 300
    assert(#residents == 200)
    local crowded = fresh(10)
    local instructions = 0
    debug.sethook(function() instructions = instructions + 1000 end, "", 1000)
    local selected = hit(crowded, 0)
    debug.sethook()
    assert(selected == "" and crowded.militia.home_evacuation == 0, "defend the town without moving workers")
    assert(instructions < 300000, "crowded defense exceeded the micro budget")
    resident(15, 10)
    local all = hit(fresh(10), 0)
    assert(all == "", "no fallback to moving the entire workforce")
    records[10].x = old_x
    residents, troops, raiders = old_residents, old_troops, old_raiders
end

-- A tower can make the odds look good even when the workers would
-- have to crowd onto one shoreline tile to reach the attacker.
raiders, troops = {10}, {4}
assert(hit(fresh(10), 0) == "4,1>10", "workers can still help against a single land raider")

-- Militia fights are local. Only stop citizens still following the
-- accepted attack, even when the enemy runs out of sight.
do
    local mstops, stopped = 0, {}
    function ai.stop(list)
        mstops = mstops + 1
        if rejected then return "refused", nil, 0 end
        for _, id in ipairs(list) do stopped[id] = true end
        return "ok", nil, #list
    end
    local function step(m, time)
        local view = {time=time, town_x=10, town_y=10}
        R.begin_step(view)
        M.flee(view, m)
    end
    local function start()
        local test = fresh(10)
        records[10].x, records[1].x = 16, 15
        records[1].action, records[1].target = "gather", 12
        assert(hit(test, 0) == "4,1>10")
        return test
    end
    local test = start()
    step(test, 0)
    records[1].action, records[1].target = "attack", 10
    records[10].x = 30
    step(test, 1000)
    assert(mstops == 0, "keep fighting at fifteen tiles")
    records[10].x = 31
    step(test, 2000)
    assert(stopped[1] and not stopped[4] and not stopped[2], "leave the soldier and other residents alone")
    step(test, 3000)
    assert(mstops == 1, "stop the pursuit once")

    test = start()
    records[1].action, records[1].target = "attack", 10
    local raider = records[10]
    records[10] = nil
    step(test, 1000)
    assert(mstops == 1, "losing sight of a target is not evidence of pursuit")
    records[1].x = 31
    rejected = true
    step(test, 2000)
    rejected = false
    step(test, 3000)
    assert(mstops == 3, "retry if the order was refused and the pursuit continues")
    records[10] = raider

    for _, action in ipairs({"attack", "move", "gather", "build", "idle"}) do
        test = start()
        records[1].action, records[1].target = action, 12
        records[10].x = 31
        step(test, 1000)
        assert(mstops == 3, "never cancel a newer order")
    end
    test = start()
    records[1].action, records[1].target = "attack", 10
    records[10].x = 31
    test.militia.retreat = {[1]=500}
    step(test, 1000)
    assert(mstops == 3, "a fresh withdrawal takes precedence")
    test = start()
    records[1].action, records[1].target = "attack", 10
    records[10].x, records[1].player = 31, 2
    step(test, 1000)
    assert(mstops == 3, "never order a converted worker")
    records[1].player, records[10].x = 1, 16
    records[1].action, records[1].target = nil, nil

    -- Two targets in one defense. One raider leaves, the other
    -- stays to fight. Its pursuer then takes shelter.
    test = fresh(10)
    raiders, records[10].x, records[2].x = {10, 11}, 15, 18
    assert(hit(test, 0) == "4,1>10 2>11")
    records[1].action, records[1].target = "attack", 10
    records[2].action, records[2].target = "attack", 11
    records[10].x = 31
    stopped = {}
    step(test, 1000)
    assert(stopped[1] and not stopped[2] and not stopped[4], "only stop pursuit of the fleeing target")
    records[11].x, records[2].inside = 31, 3
    step(test, 2000)
    assert(mstops == 4 and not stopped[2], "ignore a garrisoned citizen")
    step(test, 3000)
    assert(not test.militia.pursuit, "discard completed orders")
    raiders, records[10].x, records[11].x = {10}, 16, 17
    records[2].x, records[2].inside = 16, nil
    records[1].action, records[1].target = nil, nil
    records[2].action, records[2].target = nil, nil

    -- A raid can draw the first workers across the map well before Copper.
    -- The limit applies to their individual attacks, including mixed orders.
    for _, era in ipairs({ERA.prehistoric, ERA.stone}) do
        test = fresh(10)
        test.cp.epoch, test.cp.era = era, era
        assert(hit(test, 0) == "4,1>10")
        records[1].action, records[1].target = "attack", 10
        stopped = {}
        records[10].x = 30
        step(test, 1000)
        assert(not next(stopped), "allow a local defense before Copper")
        records[10].x = 31
        step(test, 2000)
        assert(stopped[1] and not stopped[2] and not stopped[4], "end only the worker's pursuit")
        records[1].action, records[1].target = nil, nil
        records[10].x = 16
    end

    for _, why in ipairs({"deathmatch", "rejected"}) do
        test = fresh(10)
        test.cp.epoch, test.cp.era = 1, ERA.stone
        test.t.deathmatch = why == "deathmatch"
        rejected = why == "rejected"
        hit(test, 0)
        assert(not test.militia.pursuit, why)
    end
    rejected = false
    ai.stop = nil
end

records[10].category = "ship"
assert(hit(fresh(10), 0) == "4>10", "only the soldier engages the ship")
local coast = fresh(10)
coast.t.personality.militia_towers = false
assert(hit(coast, 0) == "4>10" and not coast.militia.fight[1], "exclude workers from coastal defense")
records[10].category = "soldier"
raiders, troops = {12, 11, 10}, {6, 5, 4}

-- A tower must not cause a mass worker charge into an army.
local m = fresh(10)
local result = hit(m, 0)
assert(result == "4,5,6>10", "send soldiers to the fight")
records[3].x = 29
assert(hit(fresh(10), 0) == "4,5,6>10", "even a safe tower leaves the workers in place")
records[3].x = 35
assert(hit(fresh(10), 0) == "4,5,6>10", "skip an isolated outpost")
records[3].x = 21
assert(radius == 30 and m.militia.fight[6] == 12000 and not m.militia.fight[1])
assert(hit(m, 4000) == "", "cover has its own cooldown")

local home = fresh(10)
hit(home, 0)
assert(not home.militia.home_evacuation, "the covering party can handle a small raid")
for i = 15, 16 do add(i, "sword", i + 3, 10, 2) end
raiders = {12, 11, 10, 15, 16}
hit(home, 4000)
assert(not home.militia.home_evacuation, "two workers need no extra cover")
for i=17,19 do add(i, "citizen", 14, 10, 1, "citizen") end
residents = {1, 2, 17, 18, 19}
troops = {4, 5, 6, 7, 8}
hit(home, 8000)
assert(not home.militia.home_evacuation, "soldiers are already present in equal numbers")
troops = {6, 5, 4}
hit(home, 12000)
assert(home.militia.home_evacuation == 12000, "remember a larger army near town")
hit(home, 16000)
assert(home.militia.home_evacuation == 16000, "cover the latest alarm")
local distant = fresh(46)
hit(distant, 0)
assert(not distant.militia.home_evacuation, "a distant mine should not hold the entire pool")
local early = fresh(10)
early.cp.epoch, early.cp.era = 1, ERA.stone
hit(early, 0)
assert(not early.militia.home_evacuation, "Stone has its own scouting party")
raiders = {12, 11, 10}
residents = {1, 2}
assert(hit(m, 8000) == "4,5,6>10")
troops = {9, 8, 7, 6, 5, 4}
for i = 10, 12 do records[i].hp = 1000 end
records[4].type, blocked[17] = "medic", true
assert(hit(fresh(10), 0) == "6,7,8,9>10", "use reachable troops that can hurt the enemy")
records[4].type, blocked[17] = "infantry", nil
troops = {5, 4}
records[5].x = 31
m = fresh(46)
assert(hit(m, 0) == "" and radius == 12 and not m.militia.fight)
for i = 10, 12 do records[i].hp = 1 end
assert(hit(fresh(46), 0) == "4>10", "local soldiers still protect a distant work site")
assert(hit(fresh(10), 0):find("5>12", 1, true), "town can use a larger response radius")

-- Cavalry and swords share a line. Only mounted families get priority.
local classes = {}
local function class(kind, family, line, speed)
    classes[kind] = {type=kind, family=family, ai_kind=line, domain="land", category="soldier",
                     attack=5, speed=speed or 60}
end
class("sword", 7, 4)
class("infantry", 8, 6)
class("horse", 15, 4, 80)
class("knight", 41, 6, 80)
class("catapult", 10, 20)
class("artillery", 11, 16)
class("medic", 12, 0)
function ai.class(kind) return classes[kind] end
function R.unit(id) return records[id] end
local view = {time=0, epoch=3, era=ERA.bronze, town_x=10, town_y=10}
add(4, "sword", 17, 10)
add(5, "horse", 11, 10).action = "attack"
add(6, "knight", 11, 10)
add(7, "catapult", 16, 10)
add(8, "medic", 16, 10)
add(9, "horse", 17, 10).inside = 55
add(11, "catapult", 18, 10, 2)
add(12, "artillery", 10, 18, 2)
troops = {9, 8, 7, 6, 5, 4}
local function respond(memory, ms)
    view.time, orders = ms, {}
    view.needs = {}
    M.counter_siege(view, memory)
    P.emergency(view, memory, view.needs)
    return table.concat(orders, " ")
end
m = fresh(10)
assert(respond(m, 0) == "5,6>11", "riders first, tie by id")
assert(m.militia.fight[5] == 5000 and not m.militia.fight[4])
assert(respond(m, 2900) == "")
records[12].y = 12
records[5].target = 11
local write, response = print
print = function(line) if line:find("siege.respond ", 1, true) then response = line end end
assert(respond(m, 3000) == "6>11", "stay on the visible target without repeating orders")
print = write
assert(response and response:find("sent=1 cavalry=2 selected=2 continuing=1 eligible=3", 1, true), response)
blocked[18] = true
assert(respond(m, 6000) == "5,6>12", "switch away from an unreachable gun")
raiders = {10}
assert(respond(m, 9000) == "" and m.siege_target == nil)
blocked[18], raiders, troops = nil, {11}, {4}
assert(respond(fresh(10), 0) == "4>11")
records[4].action, records[4].target = "attack", 10
assert(respond(fresh(10), 0) == "", "leave the only foot soldier fighting the escort")

-- Sampson and Catapult share the siege line. Only the Catapult can
-- keep shooting over its escort from a distance.
troops = {4, 7, 8, 9, 13}
add(13, "infantry", 16, 10).action = "attack"
records[13].target = 10
class("sampson", 10, 20)
records[11].type, records[11].range = "sampson", 130
assert(respond(fresh(10), 0) == "4,13>11", "turn on a melee siege unit in the line")
records[11].type, records[11].range = "catapult", 700
assert(respond(fresh(10), 0) == "", "keep melee fighters on the escort even in a large group")
records[13].range = 300
assert(respond(fresh(10), 0) == "13>11", "allow an engaged shooter to fire on the gun")
records[13].x = 14
assert(respond(fresh(10), 0) == "", "a shooter out of range stays on the escort")

troops = {4}
records[4].action, rejected, m = "idle", true, fresh(10)
assert(respond(m, 0) == "4>11" and not m.militia, "no lock for a refused order")
rejected = false

-- An accepted order does not imply contact. Give up an unproductive
-- target temporarily, and notice either new damage or a different gun.
m = fresh(10)
for ms = 0, 6000, 3000 do assert(respond(m, ms) == "4>11") end
assert(respond(m, 9000) == "")
raiders = {11, 12}
assert(respond(m, 12000) == "4>12")
raiders = {11}
records[11].hp = 99
assert(respond(m, 15000) == "4>11")
assert(respond(m, 18000) == "4>11")
assert(respond(m, 21000) == "4>11")
assert(respond(m, 48000) == "" and respond(m, 51000) == "4>11")

-- A second gun can fire while a small pair is still crossing the
-- line. Allow another pair only while the support is actually close.
do
    local own, foes = troops, raiders
    local x, y, range = records[12].x, records[12].y, records[12].range
    records[12].x, records[12].y, records[12].range = 19, 10, 700
    for i = 110, 114 do add(i, "infantry", 14, 10) end
    troops, raiders = {114,113,112,111,110}, {11,12}
    m = fresh(10)
    assert(respond(m, 0) == "110,111,112,113>11")
    assert(m.militia.fight[113] == 5000 and not m.militia.fight[114])
    records[110].action, records[110].target = "attack", 11
    assert(respond(m, 3000) == "111,112,113>11", "count the first defender only once")
    records[110].action, records[110].target = "idle", nil
    raiders = {11}
    assert(respond(fresh(10), 0) == "110,111>11")
    raiders, records[12].range = {11,12}, 130
    assert(respond(fresh(10), 0) == "110,111>11", "melee siege provides no covering fire")
    records[12].x, records[12].range = 27, 700
    assert(respond(fresh(10), 0) == "110,111>11", "the far gun is separate")
    records[12].x = 19
    records[113].x, records[114].x = 9,9
    assert(respond(fresh(10), 0) == "110,111>11", "distant reserves do not count")
    records[12].x, records[12].y, records[12].range = x, y, range
    troops, raiders = own, foes
    for i = 110, 114 do records[i] = nil end
end

-- Only an affordable, idle local producer can help. Never queue another
-- pair just because the target changed or the first soldiers died.
local queue, trained, affordable = 1, {}, true
local touch, updates = R.touch, 0
function R.touch(id)
    if id == 22 then updates = updates + 1 end
    touch(id)
end
view.costs = {{type="sword", military=true}, {type="horse", military=true}}
function U.class_tech() return {producible=true} end
function U.cost() return {} end
function P.can_afford(_, _, _, n) return affordable and n == 1 end
function U.producers() return {{id=22, queue=queue, x=15, y=10}} end
function ai.train(id, kind, n)
    assert(id == 22 and kind == "horse" and n == 1)
    trained[#trained+1] = n
    return "ok", nil, n
end
troops, m = {}, fresh(10)
respond(m, 0)
assert(#trained == 0)
queue, affordable = 0, false
respond(m, 6000)
assert(#trained == 0 and updates == 0)
affordable = true
respond(m, 12000)
respond(m, 26000)
assert(#trained == 1)
respond(m, 102000)
assert(#trained == 2 and updates == 2)
R.touch = touch

-- A siege gun at the town gets one pair per age even if all ordinary
-- troop purchases are blocked by the epoch reserve.
do
    local original = {afford=P.can_afford, share=P.reserve_share, train=ai.train, stock=ai.stock, cost=U.cost}
    local buy, share, allow = {}, 1000, false
    local funds = {food=220, wood=0, stone=0, gold=0, iron=120}
    function ai.stock() return funds end
    function U.cost() return {food=60, iron=60} end
    function P.reserve_share() return share, {food=3000, iron=2000} end
    function P.can_afford(_, _, _, n, kind) return allow and kind == "sword" and n == 1 end
    function ai.train(id, kind, n)
        assert(id == 22)
        buy[#buy+1] = kind .. n
        if rejected then return "refused", nil, 0 end
        return "ok", nil, n
    end
    local mem = fresh(10)
    view.era = ERA.copper
    respond(mem, 0)
    view.era, share = ERA.bronze, 0
    respond(mem, 6000)
    share, records[11].x = 1000, 27
    respond(mem, 12000)
    records[11].x, records[11].range = 18, 130
    respond(mem, 18000)
    records[11].range, classes.horse.range = 700, 400
    respond(mem, 24000)
    classes.horse.range, funds.food = 100, 219
    respond(mem, 30000)
    funds.food, funds.iron = 220, 119
    respond(mem, 36000)
    funds.iron, queue = 120, 1
    respond(mem, 42000)
    queue, blocked[15] = 0, true
    respond(mem, 48000)
    blocked[15] = nil
    assert(#buy == 0 and not mem.siege_pair_epoch)
    allow = true
    respond(mem, 54000)
    assert(buy[1] == "sword1" and not mem.siege_pair_epoch, "normal relief takes priority")
    allow, rejected = false, true
    respond(mem, 144000)
    assert(buy[2] == "horse2" and not mem.siege_pair_epoch, "failed orders must not consume the pair")
    rejected = false
    respond(mem, 150000)
    assert(buy[3] == "horse2" and mem.siege_pair_epoch == 3)
    respond(mem, 240000)
    assert(#buy == 3, "do not spend the advance a second time")
    view.epoch = 4
    respond(mem, 246000)
    assert(buy[4] == "horse2" and mem.siege_pair_epoch == 4)
    view.epoch, classes.horse.range = 3, nil
    ai.train, ai.stock = original.train, original.stock
    P.can_afford, P.reserve_share, U.cost = original.afford, original.share, original.cost
end

-- Give the other guns priority when a rider has failed to make contact.
-- For the last screened gun, switch to an archer instead of resending it.
class("archer", 8, 6)
classes.archer.range = 400
add(13, "archer", 14, 10).range = 400
troops, raiders, m = {5,13}, {11}, fresh(10)
records[5].action, records[5].target = "idle", nil
m.siege_relief = 90000
m.siege_blocked = {id=11, hp=records[11].hp, retry=30000}
assert(respond(m, 0) == "13>11" and #trained == 2)
raiders, troops = {11,12}, {5}
assert(respond(m, 3000) == "5>12")
raiders = {}
assert(respond(m, 6000) == "" and not m.siege_target)
raiders = {11}
view.costs[3] = {type="archer", military=true}
local ranged = 0
function ai.train(id, kind, n)
    assert(id == 22 and kind == "archer" and n == 1)
    ranged = ranged + n
    return "ok", nil, n
end
affordable = false
assert(respond(m, 9000) == "" and ranged == 0)
affordable = true
assert(respond(m, 15000) == "" and ranged == 1)
assert(respond(m, 21000) == "" and ranged == 1)
records[11].hp = 80
assert(respond(m, 24000) == "5>11", "resume melee when the target takes damage")

-- Look up the real local patrol function without exporting a test API.
for _, name in ipairs({"lib.groups", "lib.navy", "classic_lua.ferry", "lib.tactics"}) do
    package.loaded[name] = {}
end
local army = dofile(root .. "army.lua")
local visited = {}
local function find(fn, name)
    if visited[fn] then return end
    visited[fn] = true
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        if not key then return end
        if key == name then return value end
        if type(value) == "function" then
            local found = find(value, name)
            if found then return found end
        end
    end
end
local post = assert(find(army.update_groups, "worker_post"))
local threat = true
function R.drops(food)
    assert(food)
    return {{x=16,y=10,built=true}, {x=24,y=10,built=true}, {x=36,y=10,built=true}, {x=13,y=10,built=false}}
end
function ai.units(q)
    assert(q.category == "citizen")
    return ids(q.near[1] == 16 and 8 or 3)
end
function ai.seen(q) return (threat and q.near[1] == 24) and {10} or {} end
local function patrol(mission, x, expected)
    local g = {state="forming", mission=mission, x=x, y=10}
    local why = post(view, m, g)
    assert(g.x == (expected or x) and (why == "workers") == (expected ~= nil))
end
patrol(1, 34)
patrol(2, 46)
patrol(3, 46)
patrol(1, 46, 24)
blocked[24] = true
patrol(1, 46, 16)
blocked[24], threat = nil, false
patrol(1, 46, 16)
view.epoch, view.era = 1, ERA.stone
patrol(1, 46)

-- Six workers are one above the share for a ten-slot game. Keep
-- the idle worker until the army actually needs the population slot.
visited = {}
local make_room = assert(find(P.population, "kill_for_military"))
local staff = {army={},t={epoch_count=ERA.space + 1, behavior={citizen_percentage_k=450}, personality={demand_split=true}}}
local town = {time=0, population=9, population_cap=10}
local removed
function ai.units(q)
    if q.category == "boat" then return {} end
    assert(q.category == "citizen")
    return ids(6)
end
function ai.get()
    return {action={"gather", "gather", "idle", "gather", "gather", "gather"},
            gathers={}, waiting={}, inside={}}
end
function ai.delete(list) removed = list end
make_room(town, staff)
assert(removed == nil, "deleted a worker while a free slot remained")
town.time, town.population = 30000, 10
make_room(town, staff)
assert(#removed == 1 and removed[1] == 3, "full town should free only the idle worker")
print("Classic militia, resource patrols, army space and siege response checks passed")
