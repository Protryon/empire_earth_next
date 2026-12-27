-- Run with Classic's army or pass a prepared army.lua.
package.path = "data/ai/?.lua;" .. package.path
local Army = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local function upvalue(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, "missing " .. name)
        if key == name then return value end
    end
end

local rest = upvalue(Army.move_groups, "guard_rest")
local G = require("lib.groups")
local U = require("classic_lua.units")
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local view, memory, army, group, units
local spent, danger, enemy, reaches, tower, refused, moves, calls
local function prepare()
    view = {time = 600000, town_x = 10, town_y = 10, era = ERA.copper, threat_strength = 0}
    memory = {me = 1, t = {deathmatch = false}}
    army = {pool_t = view.time}
    group = {task = "defend", state = "arrived", units = {1, 2, 3}}
    units = {
        [1] = {id = 1, type = "lancer", hp = 35, hp_max = 200, x = 8, y = 10},
        [2] = {id = 2, type = "spear", hp = 80, hp_max = 100, x = 11, y = 10},
        [3] = {id = 3, type = "bow", hp = 5, hp_max = 100, x = 12, y = 10},
        [7] = {id = 7, type = C.hospital, hp = 500, x = 11, y = 19},
        [8] = {id = 8, type = C.hospital, hp = 600, x = 10, y = 17},
    }
    for _, u in pairs(units) do
        u.action, u.speed, u.player = "idle", 1, 1
    end
    units[3].action = "attack"
    G.committed = {}
    spent, danger, enemy, reaches, tower, refused, moves, calls = false, false, false, true, false, false, {}, 0
end

ai = {
    units = function(opts)
        assert(opts.type == C.hospital and opts.built and opts.near[3] == 12 and opts.limit == 4)
        calls = calls + 1
        return {7, 8}
    end,
    unit = function(id) return units[id] end,
    get = function(ids, keys)
        local cols = {}
        for _, key in ipairs(keys) do
            local col = {}
            for i, id in ipairs(ids) do col[i] = units[id] and units[id][key] end
            cols[key] = col
        end
        return cols
    end,
    keys = function(t)
        local ids = {}
        for k in pairs(t) do ids[#ids + 1] = k end
        table.sort(ids)
        return ids
    end,
    reach = function() return reaches end,
    seen = function(opts)
        assert(opts.armed and opts.enemy and opts.limit == 1)
        return enemy and {42} or {}
    end,
    move = function(ids, x, y, opts)
        assert(#ids == 1 and opts.forced == false)
        moves[#moves + 1] = {ids[1], x, y}
        return refused and "blocked" or "ok"
    end,
}
G.over_share = function() return spent end
G.role = function(a, role)
    assert(a == army and role == "pool")
    return group
end
R.danger_at = function() return danger end
R.tower_risk = function() return tower end
R.class_of = function(cls) return {ai_kind = cls == "cannon" and 0x10 or cls == "ram" and 0x14 or 4} end
U.class_tech = function(_, cls) return {obsolete = cls == "obsolete"} end

local function step()
    rest(view, memory, army)
end
local function advance(ms)
    view.time = view.time + ms
    army.pool_t = view.time
    step()
end

for _, setup in ipairs({
    function() view.era = ERA.stone end,
    function() memory.t.deathmatch = true end,
    function() spent = true end,
    function() army.pool_t = 0 end,
    function() view.threat_strength = 1 end,
    function() view.town_x = -1 end,
    function() army.push_hold = true end,
    function() group.state = "fighting" end,
    function() group.task = "retreat" end,
    function() group.units[3] = nil end,
}) do
    prepare()
    setup()
    step()
    assert(calls == 0 and #moves == 0)
end
for _, setup in ipairs({
    function() enemy = true end,
    function() danger = true end,
    function() tower = true end,
    function() reaches = false end,
    function() units[7].player, units[8].hp = 2, 0 end,
    function() units[1].type, units[2].type = "cannon", "ram" end,
    function() units[1].type, units[2].hp = "obsolete", 90 end,
    function() units[1].inside, units[2].speed = true, 0 end,
    function() units[1].hp, units[2].player = 0, 2 end,
    function() units[1].x, units[2].y = 21, 16 end,
    function() units[1].y, units[2].y = 1, 1 end,
    function() units[1].id, units[2].id = 11, 12
        G.committed[1], G.committed[12] = true, true
    end,
}) do
    prepare()
    setup()
    step()
    assert(calls == 1 and #moves == 0)
end
prepare()
refused = true
step()
assert(#moves == 1 and not army.ward)

prepare()
step()
assert(#moves == 1 and moves[1][1] == 1 and moves[1][2] == 10 and moves[1][3] == 17)
assert(army.ward[1].site == 8)
-- The old guard ID still resolves to the newly upgraded unit.
units[1].id, units[11] = 11, units[1]
group.units[1] = 11
advance(5000)
assert(#moves == 2 and moves[2][1] == 2 and army.ward[2])
advance(5000)
assert(#moves == 2)
units[1].hp, units[1].y = 180, 17
view.threat_strength = 1
advance(5000)
assert(not army.ward[1] and army.ward[2])
units[8].player = 2
advance(5000)
assert(not next(army.ward) and #moves == 2)
prepare()
step()
units[1].hp = 0
advance(5000)
assert(not army.ward[1] and army.ward[2])
group.state = "fighting"
advance(120000)
assert(not next(army.ward))
print("Classic hospital guard checks passed")
