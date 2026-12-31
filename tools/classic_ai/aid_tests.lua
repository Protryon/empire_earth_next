-- Run with stock Classic, or pass a prepared classic_lua directory.
package.path = "data/ai/?.lua;" .. package.path
local Army = dofile((arg[1] or "data/ai/classic_lua") .. "/army.lua")
local R = require("classic_lua.resource")
local ERA = require("lib.era")

-- The public manager normally runs every army task. Exercise its private
-- dispatch paths with a real town cluster and a single known threat.
local functions = {}
local function visit(fn)
    if functions[fn] then return end
    functions[fn] = true
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        if not key then break end
        if type(value) == "function" then
            functions[key] = value
            visit(value)
        end
    end
end
for _, fn in pairs(Army) do
    if type(fn) == "function" then visit(fn) end
end
local function stub(fn, name, impl)
    for i = 1, math.huge do
        local key = debug.getupvalue(fn, i)
        assert(key, "missing " .. name)
        if key == name then
            debug.setupvalue(fn, i, impl)
            return
        end
    end
end

local site = {id = 50348276, cx = 104, cy = 93, value = 1}
local unit = {built = false}
local worker, other = 103, 105
local crew = {}
local builder = {action = "build", target = site.id}
local view = {time = 600000, town_x = 39, town_y = 93, era = ERA.copper}
local memory = {t = {behavior = {aid_threat_threshold_k = 1}}, army = {packages = {}, groups = {}}}
local wanted = assert(functions.defense_site)
local dispatch = assert(functions.assign_subgroups)
R.unit = function(id) assert(id == site.id) return unit end
R.memo = function(_, calculate) return calculate() end
ai = {
    time = function() return view.time end,
    players = function() return {{id = 1, enemy = true, alive = true}, {id = 3, me = true, alive = true}} end,
    unit = function(id) return id == worker and builder or {action = "gather"} end,
    keys = function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys + 1] = k end
        table.sort(keys)
        return keys
    end,
    units = function(filter)
        if filter.category == "building" then return {site.id} end
        assert(filter.category == "citizen" and table.concat(filter.near, ",") == "104,93,12")
        return crew
    end,
    get = function(ids)
        if ids[1] ~= site.id then return {crosses_forest = {false}} end
        assert(#ids == 1 and ids[1] == site.id)
        return {x = {104}, y = {93}, type = {"b_barracks"}}
    end
}

-- Retain every other town, including an allied project and one on
-- the boundary of home coverage.
assert(wanted(view, memory, nil) == nil)
local function keeps(t) assert(wanted(view, memory, t) == t) end
site.ally = 2
keeps(site)
site.ally, site.value = nil, 2
keeps(site)
site.value, view.era = 1, ERA.stone
keeps(site)
view.era, memory.t.deathmatch = ERA.copper, true
keeps(site)
memory.t.deathmatch, view.town_x = false, -1
keeps(site)
view.town_x = 80
keeps(site)
view.town_x = 39
unit.built = true
keeps(site)
unit.built = false
assert(not wanted(view, memory, site))
crew = {worker}
keeps(site)
-- A worker heading home remains outside the crew for the entire
-- move, even once a short militia cooldown has expired.
builder = {action = "move", tx = 39, ty = 93}
assert(not wanted(view, memory, site))
view.time = view.time + 13338
assert(not wanted(view, memory, site))
crew = {worker, other}
keeps(site)
crew = {worker}
for _, order in ipairs({
    {action = "move", tx = 92, ty = 93},
    {action = "move", tx = -1, ty = -1},
    {action = "move"},
    {action = "idle"},
    {action = "repair", tx = 44, ty = 55},
    {action = "attack"}
}) do
    builder = order
    keeps(site)
end

-- Group 51 is available to be retasked. Group 63 would be created on
-- demand. Neither should be sent to a withdrawing builder.
local function group(id, n)
    local units = {}
    for i = 1, n do units[i] = i end
    local g = {id = id, role = "army", phase = "task", mission = 1, enemy = 1,
               x = 39, y = 93, state = "arrived", units = units}
    memory.army.groups[id] = g
    return g
end
local pk = {town = site.id, groups = {}, player = 1, threat = 9, next_update = 0}
memory.army.packages[site.id] = pk
local old = group(51, 27)
local calls = 0
stub(functions.send_best, "worst_threats", function() return 0, {} end)
stub(functions.counter_attack, "unit_allowance", function() return 21 end)
stub(functions.counter_attack, "create_group", function(_, _, kind, mission, foe, why)
    calls = calls + 1
    assert(kind == 1 and mission == 3 and foe == pk.player and why == "counter")
    local g = group(63, 21)
    g.mission = mission
    return g
end)
builder = {action = "move", tx = 39, ty = 93}
assert(not dispatch(view, memory, pk, false))
assert(not dispatch(view, memory, pk, true))
assert(calls == 0 and old.x == 39 and #pk.groups == 0)

-- With an active crew both routes work. Once the crew flees, a due
-- package releases its members without issuing new orders in combat.
crew = {worker, other}
assert(dispatch(view, memory, pk, false))
assert(old.x == site.cx and old.mission == 3 and old.pkg == site.id)
assert(dispatch(view, memory, pk, true))
local fresh = memory.army.groups[63]
assert(calls == 1 and fresh.task_town == site.id and #pk.groups == 2)

-- A fresh group may wait for its recruits before getting a destination.
-- Check both its original task and the normal town patrol fallback.
memory.t.behavior.guard_town_percentage_k = 1000
require("classic_lua.tune").random_k = function() return 0 end
ai.random = function(a, b) assert(a == b) return a end
ai.tile = function() return {} end
stub(functions.defence_task, "continent_point", function() return nil end)
functions.assign_task(view, memory, fresh)
assert(fresh.x == site.cx and fresh.y == site.cy)
crew = {worker}
functions.assign_task(view, memory, fresh)
assert(fresh.x == view.town_x and fresh.y == view.town_y)
local patrol = group(66, 3)
assert(not functions.defence_task(view, memory, patrol))
assert(patrol.mission == 1 and #pk.groups == 2)

functions.update_packages(view, memory)
assert(not memory.army.packages[site.id] and old.pkg == nil and fresh.pkg == nil)
assert(old.mission == 1 and fresh.mission == 1 and old.x == site.cx)
-- A group can leave muster to defend before its first attack.
-- Only record the soldiers present at that later departure.
local march = assert(functions.record_march)
local messages, report = {}, print
print = function(line) messages[#messages + 1] = line end
local team = {id=42, role="army", phase="task", task="defend", x=80, y=16, units={5,6}}
ai.me = function() return 3 end
ai.get = function(ids, fields)
    if fields[1] == "id" then
        local cols = {id={}, player={}, inside={}}
        for i, id in ipairs(ids) do
            if id ~= 4 then
                cols.id[i] = id == 5 and 6 or id
                cols.player[i] = id == 3 and 1 or 3
            end
        end
        return cols
    end
    assert(fields[1] == "type")
    local result = {}
    for i = 1, #ids do result[i] = "inf02_spearman" end
    return {type=result}
end
march(team)
assert(not team.march_logged)
team.task = "attack"
for _, mode in ipairs({"sea", "air"}) do
    team[mode] = true
    march(team)
    team[mode] = nil
end
assert(#messages == 0)
-- The last guard died between the defense step and this attack.
team.units = {4}
march(team)
assert(#messages == 0 and not team.march_logged)
-- Conversion, death and a forwarded duplicate cannot add soldiers.
team.units, team.aims = {3,4,5,6,7,8,9,10,11,12}, {[3]=75, [4]=76, [5]=77}
march(team)
assert(#team.units == 10 and team.units[1] == 3 and not team.lost)
assert(team.aims[3] == 75 and team.aims[4] == 76 and team.aims[5] == 77)
assert(#messages == 3)
assert(messages[1]:find("army.march id=42 n=7 at=1 ids=6:inf02_spearman", 1, true))
assert(messages[2]:find("n=7 at=7 ids=12:inf02_spearman", 1, true))
assert(messages[3]:find("army.roster id=42 lost=2 at=80,16 units=6,7,8,9,10,11,12", 1, true))
team.x = 105
march(team)
assert(#messages == 3)
print = report

-- The oldest tower is replaced during an alert. The surviving town
-- centre is now the lowest ID. A nearer but separate post stays separate.
local function post(id, group)
    return {town=id, groups={group}, next_send=800000, next_update=760000, state="gathering"}
end
local first = post(10, 21)
local a = {packages={[10]=first}, groups={[21]={mission=3, task_town=10, pkg=10}}}
local m = {army=a}
local buildings, xs = {14, 16, 31}, {28, 47, 26}
ai.unit = function(id) return id ~= 70 and {id=id} or nil end
ai.units = function(q) assert(q.category=="building") return buildings end
ai.get = function(ids)
    assert(ids == buildings)
    return {x=xs, y={69,69,69}, type={"b_town_center","b_settlement","b_guard_tower_bronze"}}
end
local function swap(id, replacement)
    Army.on_events(view, m, {{kind="swapped", unit=id, new=replacement}})
end
swap(10, 31)
assert(a.packages[10]==nil and a.packages[14]==first and first.town==14)
assert(first.next_send==800000 and first.next_update==760000 and first.state=="gathering")
assert(a.groups[21].pkg==14 and a.groups[21].task_town==14 and a.groups[21].mission==3)
-- A dead replacement or a building no longer ours cannot retain the post.
swap(14, 70)
swap(14, 71)
assert(a.packages[14]==first and a.groups[21].pkg==14)
-- A third building bridges two formerly distinct clusters. Keep both
-- teams on the one live site, even if the upgrade event is replayed.
a.packages[16] = post(16, 22)
a.groups[22] = {mission=3, pkg=16}
buildings, xs = {16, 38, 40}, {47, 26, 36}
swap(14, 38)
swap(14, 38)
assert(not a.packages[14] and table.concat(a.packages[16].groups, ",")=="22,21")
assert(a.groups[21].task_town==16 and a.groups[21].pkg==16 and a.groups[22].pkg==16)
-- Losing the buildings for real returns both teams to ordinary duties.
m.t = memory.t
buildings = {}
view.time = 810000
functions.update_packages(view, m)
assert(not next(a.packages))
for _, team in pairs(a.groups) do
    assert(team.mission==1 and not team.pkg)
end
print("Frontier defense checks passed")
