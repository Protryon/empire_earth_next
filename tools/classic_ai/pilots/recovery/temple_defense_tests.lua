-- Run the additional orders on idle Temple units with no purchase overrides.
package.path = "data/ai/?.lua;" .. package.path
local root = assert(arg[1])
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")

local function get(tag, key)
    local a = dofile(root .. "/" .. tag .. "/classic_lua/army.lua")
    for i = 1, math.huge do
        local name, value = debug.getupvalue(a.step, i)
        assert(name, "missing " .. key)
        if name == key then return value end
    end
end
local convert = get("convertnear", "temple_step")
local watch = get("vigilwatch", "temple_step")
local both = get("vigil", "temple_step")
local spell = get("castnear", "temple_step")
local post = get("swappost", "temple_post")
local hold = get("holdnew", "temple_step")
local slow = get("slowold", "temple_step")
local view, memory, rows, own, seen, calls, a, o

local function begin(options)
    o = options or {}
    a, calls = {}, {attack = {}, move = {}, cast = {}, stop = {}, release = {}}
    view = {player = 2, era = ERA.copper, time = 2700000, town_x = 30, town_y = 28, threat_strength = 0}
    memory = {me = 2, t = {}, rm = {}}
    rows = {
        [1] = {id = 1, type = "priest", x = 30, y = 31, held = "engine", player = 2,
               power = 50, action = "idle", range = 400, speed = 100},
        [2] = {id = 2, type = "emissary", x = 32, y = 31, held = "engine", player = 2,
               power = 100, action = "idle", range = 400, speed = 100},
        [3] = {id = 3, type = "prophet", x = 28, y = 31, held = "engine", player = 2,
               power = 100, action = "idle", range = 600, speed = 100},
        [4] = {id = 4, type = T.tower_class(view.era), player = 2, x = 23, y = 28,
               attack = 25, hp = 1100, hp_max = 1200},
        [10] = {id = 10, type = "inf04_short_sword", hp = 20, attack = 8, x = 33, y = 31, player = 1},
        [11] = {id = 11, type = "inf04_phalanx", hp = 70, attack = 10, x = 34, y = 31, player = 1},
        [12] = {id = 12, type = "inf04_phalanx", hp = 100, attack = 10, x = 35, y = 31, player = 1},
    }
    own, seen = {1}, {10, 11, 12}
    ai = {
        unit = function(id) return rows[id] end,
        units = function(q)
            if q.category == "citizen" then return o.few and {5, 6} or {5, 6, 7} end
            if q.type == rows[4].type then
                if q.limit == 1 then return o.guarding and {4} or {} end
                return {4}
            end
            if q.type and q.near and q.limit == 1 then return o.covered and {2} or {} end
            if q.type then return own end
            return o.friendly and {5} or {}
        end,
        seen = function(q)
            if q.armed then return o.threat and {10} or {} end
            if q.near and not q.enemy and o.ally then return {10, 11, 12, 13} end
            return seen
        end,
        keys = function(t)
            local keys = {}
            for k in pairs(t) do keys[#keys + 1] = k end
            table.sort(keys)
            return keys
        end,
        used = function() return o.busy and 720 or 0, 1000 end,
        reach = function() return not o.water end,
        attack = function(ids, target)
            calls.attack[ids[1]] = target
            return o.refused and "refused" or "ok"
        end,
        cast = function(ids, power, x, y)
            assert(power == "zzzfamine_leprosy" and x == 33 and y == 31)
            calls.cast[ids[1]] = true
            return "ok"
        end,
        move = function(ids, x, y, opts)
            assert(x == 23 and y == 28 and opts.forced == false)
            calls.move[ids[1]] = true
            return o.refused and "refused" or "ok"
        end,
        stop = function(ids) calls.stop[ids[1]] = true end,
        release = function(ids) calls.release[ids[1]] = true end,
    }
    R.begin_step(view)
end

local function none()
    assert(not next(calls.attack) and not next(calls.cast) and not next(calls.move))
end

begin()
own = {1, 2, 3}
watch(view, a)
none()
begin()
own = {1, 2, 3}
convert(view, a)
assert(calls.attack[1] == 11 and calls.attack[2] == 12 and not calls.cast[3])
assert(a.vigil[1].target == 11 and a.vigil[2].target == 12)
rows[1].action, rows[2].action = "attack", "attack"
view.time = view.time + 3100
rows[11].player, rows[12].x = 2, 40
seen = {}
convert(view, a)
assert(not next(a.vigil) and calls.release[1] and calls.release[2])
assert(not calls.stop[1] and calls.stop[2])

for _, case in ipairs({{power = 49}, {held = "lua"}, {inside = 6}, {action = "move"}, {x = 27}}) do
    begin()
    for k, v in pairs(case) do rows[1][k] = v end
    convert(view, a)
    none()
end
begin()
view.era = ERA.stone
convert(view, a)
none()
begin({busy = true})
convert(view, a)
none()
begin({refused = true})
convert(view, a)
assert(calls.attack[1] == 11 and not next(a.vigil))
begin()
convert(view, a)
rows[1].action, rows[1].player = "attack", 1
view.time = view.time + 20000
own = {}
convert(view, a)
assert(not next(a.vigil) and not next(calls.release) and not next(calls.stop))
begin()
convert(view, a)
rows[1].action = "attack"
view.time = view.time + 20000
convert(view, a)
assert(calls.stop[1] and calls.release[1])

local function precise()
    begin()
    seen = {11}
    for _, id in ipairs({1, 11}) do
        local u = rows[id]
        u.px, u.py = u.x * 100, u.y * 100
    end
    rows[11].action, rows[11].speed = "attack", 100
end
precise()
rows[11].px = rows[11].px + 1
hold(view, a)
none()
precise()
rows[11].action = "move"
hold(view, a)
none()
precise()
rows[11].speed = 101
slow(view, a)
none()
for _, issue in ipairs({hold, slow}) do
    precise()
    issue(view, a)
    assert(calls.attack[1] == 11)
    rows[1].action, rows[11], seen = "attack", nil, {}
    view.time = view.time + 3100
    issue(view, a)
    assert(not next(a.vigil) and calls.stop[1] and calls.release[1])
end

for _, case in ipairs({{friendly = true}, {ally = true}, {pair = true}, {weak = true}}) do
    begin(case)
    own = {3}
    if case.pair then seen = {10, 11} end
    if case.weak then rows[3].power = 99 end
    spell(view, a)
    none()
end
begin()
own = {1, 3}
spell(view, a)
assert(calls.cast[3] and not next(calls.attack))
begin()
both(view, a)
assert(calls.attack[1] == 11)
for _, case in ipairs({{threat = true}, {few = true}, {water = true}, {covered = true}, {guarding = true},
                       {busy = true}, {hurt = true}, {invasion = true}, {danger = true}, {hostile = true}}) do
    begin(case)
    if case.hurt then rows[4].hp = 20 end
    if case.invasion then view.threat_strength = 10 end
    if case.danger then memory.rm.danger = {{x = 22, y = 30}} end
    if case.hostile then memory.worker_towers = {{x = 25, y = 29, radius = 5, until_ms = view.time + 3000}} end
    post(view, memory, a)
    none()
end
begin()
own = {1, 2}
post(view, memory, a)
assert(calls.move[1] and calls.release[1] and not calls.move[2])
begin({refused = true})
post(view, memory, a)
assert(calls.move[1] and not calls.release[1])
print("Classic temple defense checks passed")
