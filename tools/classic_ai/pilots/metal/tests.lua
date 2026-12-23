-- From the repository root with Lua 5.5. Use the real Classic group,
-- raid and targeting routines. Only observations and orders are simulated.
local root = assert(arg[1], "pass the directory containing the mine raid variant of classic_lua")
package.path = root .. "/?.lua;data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local G = require("lib.groups")
local U = require("classic_lua.units")
local A = require("classic_lua.army")

local function upvalue(fn, name)
    for i = 1, math.huge do
        local key, fn = debug.getupvalue(fn, i)
        assert(key, "missing " .. name)
        if key == name then return fn end
    end
end
local raid, metal = upvalue(A.step, "raid_step"), require("classic_lua.metal")
local view, m, a, units, mine, tower, workers, shots, trained
local visible, blocked, affordable, producing, queue, fail, users
local sampson = "inf02_sampson"

local function keys(t)
    local ids = {}
    for k in pairs(t) do ids[#ids + 1] = k end
    table.sort(ids)
    return ids
end
local function step(delta)
    view.time = view.time + delta
    a.spots_t = view.time
    R.begin_step(view)
    G.committed = {}
end
local function start(n)
    view = {time=1800000, town_x=3, town_y=2, epoch=2, threat_strength=0, army_strength=10000,
            population=125, population_cap=500, enemies={{player=2, town_x=44, town_y=10}}}
    a = {groups={}, group_next=1}
    m = {army=a, t={}}
    units, workers, shots, trained, users = {}, {}, {}, {}, {}
    visible, blocked, affordable, producing, queue, fail = true, false, false, false, 0, false
    tower = {id=100, x=32, y=10, type="b_guard_tower_copper", player=2, category="building",
             hp=1450, attack=68, range=400}
    mine = {id=200, x=34, y=10, kind="iron", amount=1000}
    units[tower.id], units[mine.id] = tower, mine
    for i = 1, 2 do
        workers[i] = {x=34, y=11, player=2, seen=view.time, id=200+i, type="citizen"}
    end
    local ids = {}
    for i = 1, n or 18 do
        units[i] = {id=i, player=1, x=27, y=10, hp=100, attack=10, category="soldier", type="foot", action="idle"}
        ids[i] = i
    end
    step(0)
    G.create(a, {role="pool", task="defend", units=ids})
end

local function within(u, f)
    if f.player and f.player ~= u.player then return false end
    if f.category and f.category ~= u.category then return false end
    if f.type and f.type ~= u.type then return false end
    if f.armed and (u.attack or 0) == 0 then return false end
    if f.near then
        local x, y, r = table.unpack(f.near)
        return R.d2(u.x, u.y, x, y) <= r * r
    end
    return true
end
local function list(f, player)
    local ids = {}
    for _, id in ipairs(keys(units)) do
        local u = units[id]
        if u.player == player and within(u, f) then ids[#ids + 1] = id end
    end
    return ids
end
ai = {
    me = function() return 1 end,
    keys=keys, time=function() return view.time end,
    unit=function(id)
        local u = units[id]
        if u and (u.player ~= 2 or visible) then return u end
    end,
    units=function(f) return list(f, 1) end,
    seen=function(f) return visible and list(f, 2) or {} end,
    tile=function() return {visible=visible} end,
    gatherers=function() return users end,
    reach=function() return not blocked end,
    class=function() return {attack=68, range=400} end,
    resources=function(f) return mine.kind == f.kind and {mine.id} or {} end,
    memory=function(f)
        local out = {}
        if f.category == "citizen" then
            for _, c in ipairs(workers) do
                if f.player == c.player and c.seen >= f.since then out[#out + 1] = c end
            end
        else
            assert(f.buildings and f.armed)
            for _, id in ipairs(list(f, 2)) do
                if units[id].category == "building" then out[#out + 1] = units[id] end
            end
        end
        return out
    end,
    take=function() end,
    move=function() return "ok" end,
    can_hurt=function(kind) return kind ~= "healer" end,
    attack=function(ids, target)
        if fail then return "invalid" end
        for _, id in ipairs(ids) do shots[id] = target end
        return "ok"
    end,
    train=function(id, kind, count)
        assert(id == 540 and kind == sampson and count == 1)
        trained[#trained + 1] = kind
        return "ok"
    end,
}
U.class_tech = function(_, kind)
    return {producible=kind == sampson, obsolete=false}
end
U.producers = function() return {{id=540, queue=queue}} end
U.state = function() return {waiting={}} end
U.in_production = function() return producing end
U.cost = function() return {wood=65, gold=65} end
U.can_afford = function() return affordable end

local function launch()
    raid(view, m)
    return G.role(a, "raid")
end
local function attack(g)
    g.cx, g.cy = 27, 10
    metal.assault(view, a)
end

for _, condition in ipairs({"stone","deathmatch","threat","empty","mine","old","foreign","one","island","overlap","budget"}) do
    start()
    units[1].type = sampson
    if condition == "stone" then view.epoch = 1
    elseif condition == "deathmatch" then m.t.deathmatch = true
    elseif condition == "threat" then view.threat_strength = 35
    elseif condition == "empty" then mine.amount = 0
    elseif condition == "mine" then users[200] = 1
    elseif condition == "old" then step(120001)
    elseif condition == "foreign" then workers[1].player = 3
    elseif condition == "one" then workers[2] = nil
    elseif condition == "island" then blocked = true
    elseif condition == "overlap" then
        units[101] = {id=101, player=2, x=39, y=10, type=tower.type, category="building", attack=30, range=400}
    elseif condition == "budget" then ai.used = function() return 800, 1000 end end
    affordable = true
    local g = launch()
    assert((not g or not g.breach) and #trained == 0, condition)
    ai.used = nil
end
start()
units[1].type = sampson
m.militia = {home_evacuation=view.time-1000}
affordable = true
assert(not launch() and #trained == 0, "cover the workers at home")

-- Lack of siege never stops the ordinary raid. Stage at most one
-- counter, subject to the same military spending and queue rules.
for _, reason in ipairs({"broke","queued","building","population","ready"}) do
    start()
    affordable = reason ~= "broke"
    queue = reason == "queued" and 1 or 0
    producing = reason == "building"
    if reason == "population" then view.population = 498 end
    local g = assert(launch())
    assert(not g.breach and #trained == (reason == "ready" and 1 or 0), reason)
    step(5000)
    launch()
    assert(#trained == (reason == "ready" and 1 or 0))
end

start()
units[1].type = sampson
G.committed[1] = true
assert(not launch().breach, "never count a recalled breaker as support")

-- Transfer a ready ram, leave one on duty and one already fighting.
start()
for i = 60, 62 do
    units[i] = {id=i, type="siege04_ram", player=1, x=6, y=4, category="soldier", hp=175, attack=12, action="idle"}
end
local waiting = G.create(a, {role="army", task="defend", units={60,61,62}})
waiting.phase, units[61].action, G.committed[62] = "wait", "attack", true
local g = assert(launch())
assert(g.breach and g.breach.siege == 1 and #g.units == 17 and #waiting.units == 2)
assert(waiting.units[1] == 61 and waiting.units[2] == 62)
start()
units[1].type = sampson
g = assert(launch())
assert(g.breach and g.breach.id == tower.id and #g.units == 16)
assert(#G.role(a, "pool").units == 2)
visible = false
attack(g)
assert(g.breach and not g.manual and not next(shots))
-- 377. The new ID becomes visible just before the normal group flee
-- check. Do not wait a second step or focus the old tower.
step(1000)
visible = true
tower.id, units[100], units[101] = 101, nil, tower
units[300] = {id=300, x=30, y=10, type="enemy", player=2, category="soldier", hp=100, attack=5}
G.committed[5] = true
units[6].type = "healer"
attack(g)
assert(g.manual and g.breach.id == 101 and shots[1] == 101 and shots[2] == 300)
assert(not shots[5] and not shots[6])
local screens = 0
for _, goal in pairs(shots) do if goal == 300 then screens = screens + 1 end end
assert(screens == 3)
units[101] = nil
step(2000)
attack(g)
assert(not g.manual and not g.breach and g.task == "raid" and g.x == mine.x and g.y == mine.y)

for _, reason in ipairs({"fog","reinforced","second","spent","time","rejected","recalled"}) do
    start()
    units[1].type = "siege04_ram"
    g = launch()
    attack(g)
    assert(g.manual)
    step(reason == "time" and 60000 or 2100)
    if reason == "fog" then visible = false
    elseif reason == "reinforced" then
        units[400] = {id=400, x=29, y=9, player=2, type="enemy", category="soldier", hp=5000, attack=24}
    elseif reason == "second" then
        units[101] = {id=101, player=2, x=33, y=11, type=tower.type, category="building", attack=30, range=400}
    elseif reason == "spent" then units[1] = nil
    elseif reason == "rejected" then fail = true
    elseif reason == "recalled" then g.task = "retreat" end
    attack(g)
    assert(not g.manual and not g.breach and g.task == "retreat" and g.x ~= mine.x, reason)
end

start(32)
assert(not launch().breach, "a large infantry party alone cannot rush an intact tower")
start(32)
tower.hp = 150
g = launch()
attack(g)
assert(g.manual and shots[1] == 100, "finish an isolated, nearly destroyed tower")
for _, reason in ipairs({"far","wrong","idle","firing"}) do
    start()
    units[80] = {id=80, x=reason == "far" and 23 or 26, y=10, type="galley", category="ship", player=1,
                 hp=250, attack=20, range=700, action=reason == "idle" and "idle" or "attack",
                 target=reason == "wrong" and 101 or 100}
    g = launch()
    attack(g)
    assert(g.manual == (reason == "firing") and not shots[80], reason)
end

-- With no tower, only a fresh cluster and a quiet approach justify
-- changing the route. Split the guard out of this party exactly once.
local function exposed(n)
    start(n or A.RAID.min + 5)
    units[100] = nil
    for id = 3, 5 do workers[id] = {id=200+id, x=34, y=11, player=2, seen=view.time, type="citizen"} end
end
exposed(A.RAID.min + 4)
g = launch()
assert(not g.mine and #g.units == 18, "leave the smaller party on its regular route")
exposed()
workers[5], workers[4] = nil, nil
assert(not launch().mine)
exposed()
units[300] = {id=300, x=35, y=10, type="enemy", category="soldier", player=2, attack=10, hp=100}
assert(not launch().mine)
exposed()
units[300] = {id=300, x=34, y=10, type="citizen", category="citizen", player=2, attack=5, action="attack"}
assert(not launch().mine, "a fighting miner defends the site")
exposed()
units[300] = {id=300, x=34, y=10, type="citizen", category="citizen", player=2, attack=5, action="busy"}
g = launch()
assert(g.mine == 200 and not g.breach and g.x == 34 and g.target == 2)
g.cx, g.cy = 27, 10
G.committed[1] = true
metal.guard(view, m, a, g, A.RAID.gap_ms)
local h = assert(G.get(a, a.mine_guard))
assert(#h.units == 5 and #g.units == 14 and g.raid_n == 14 and not g.mine)
local busy = {}
for _, id in ipairs(h.units) do
    busy[id] = true
    units[id].x = 32
end
for _, id in ipairs(g.units) do assert(not busy[id]) end
assert(not busy[1], "leave a recalled soldier out of the guard")
units[300] = nil
step(25000)
metal.guard(view, m, a, g, A.RAID.gap_ms)
assert(G.get(a, a.mine_guard) == h and not next(shots))

-- Only a spare worker already wanted on metal may start the takeover.
local assign = upvalue(require("classic_lua.econ").update, "assign_gatherers")
local work = upvalue(assign, "work_mine")
local idle = {{id=501, x=10, y=9}, {id=502, x=20, y=11}}
local jobs = {}
local orders = {}
R.state = function() return {mine_orders=jobs} end
R.tower_risk = function() return false end
R.danger_at = function() return false end
R.send_to_gather = function(_, id, patch)
    assert(patch == mine and id == 502)
    if fail then return false end
    orders[id] = patch.id
    return true
end
assert(work(view, m, idle, "iron", 0) == 0 and work(view, m, idle, "gold", 1) == 0)
jobs[45] = 200
assert(work(view, m, idle, "iron", 1) == 0)
jobs[45] = nil
blocked = true
assert(work(view, m, idle, "iron", 1) == 0)
blocked = false
units[h.units[1]].x, units[h.units[2]].x = 12, 10
assert(work(view, m, idle, "iron", 1) == 0)
units[h.units[1]].x, units[h.units[2]].x = 32, 32
R.danger_at = function(_, x) return x == 27 end
assert(work(view, m, idle, "iron", 1) == 0, "danger on the walk")
R.danger_at = function() return false end
fail = true
assert(work(view, m, idle, "iron", 1) == 0 and #idle == 2 and not h.staffed)
fail = false
assert(work(view, m, idle, "iron", 1) == 1 and orders[502] == 200 and #idle == 1)
assert(work(view, m, idle, "iron", 1) == 0 and idle[1].id == 501)
ai.stop, ai.release = function() end, function() end
m.militia = {home_evacuation=view.time}
metal.guard(view, m, a, g, A.RAID.gap_ms)
assert(not a.mine_guard and not G.get(a, h.id), "release the guard under home pressure")

exposed()
g = launch()
g.cx, g.cy = 27, 10
metal.guard(view, m, a, g, A.RAID.gap_ms)
h = assert(G.get(a, a.mine_guard))
step(5000)
units[300] = {id=300, x=34, y=10, type="slinger", category="soldier", player=2, attack=10}
metal.guard(view, m, a, g, A.RAID.gap_ms)
assert(a.mine_guard == h.id)
step(5000)
units[301] = {id=301, x=34, y=10, type="slinger", category="soldier", player=2, attack=10}
metal.guard(view, m, a, g, A.RAID.gap_ms)
assert(not a.mine_guard and not G.get(a, h.id), "release when the defenders return")
print("Classic mine raid checks passed")
