-- Classic's attack groups when their enemy makes peace. From the repo root; an army.lua may be named.
package.path = "data/ai/?.lua;" .. package.path
local A = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local G = require("lib.groups")
local ERA = require("lib.era")
local function binding(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then return value end
    end
end
package.loaded["classic_lua.army"] = A
local S = require("classic_lua.strategy")
local raid, push = S.raid, S.push
local update = A.update_groups
local assign = binding(update, "assign_task")
local cross = binding(update, "cross_step")

local view = {time = 3000000, epoch = 3, era = ERA.bronze, town_x = 5, town_y = 5, threat_strength = 0,
              threat_places = {}, claim_range = 12}
local war, dead = {}, {}
local moves = {}
ai = {
    me = function() return 1 end,
    time = function() return view.time end,
    keys = function(t)
        local out = {}
        for k in pairs(t) do out[#out + 1] = k end
        table.sort(out)
        return out
    end,
    players = function()
        local out = {{id = 1, me = true, ally = false, enemy = false, alive = true}}
        for id = 2, 3 do
            out[#out + 1] = {id = id, me = false, ally = not war[id], enemy = war[id] or false, alive = not dead[id]}
        end
        return out
    end,
    random = function(low) return low end,
    unit = function(id) return {id = id, x = 60, y = 60, hp = 10, attack = 2, player = 1, speed = 1} end,
    seen = function() return {} end,
    memory = function() return {} end,
    move = function(ids, x, y) moves[#moves + 1] = {n = #ids, x = x, y = y} return "ok" end,
    get = function(ids, fields)
        local cols = {}
        for _, f in ipairs(fields) do cols[f] = {} end
        return cols
    end,
}
local function stances(at_war)
    war = {}
    view.enemies = {}
    for _, id in ipairs(at_war) do
        war[id] = true
        if not dead[id] then view.enemies[#view.enemies + 1] = {player = id, town_x = 100, town_y = 100} end
    end
    require("classic_lua.resource").begin_step(view)
end
local say, notes = print, {}
print = function(line) notes[#notes + 1] = line end

-- Two known players, each with a building.
local function memory()
    local files = {}
    for id = 2, 3 do
        files[id] = {next = math.huge, buildings = {{id = id * 10, x = id * 30, y = 90, influence = 1}}}
    end
    return {me = 1, t = {behavior = {}, personality = {}}, army = {files = files, packages = {}, spots_t = view.time}}
end
local function group(m, role, task)
    local g = G.create(m.army, {role = role, task = task, x = 60, y = 90, home_x = 5, home_y = 5, target = 2})
    for i = 1, 24 do g.units[i] = i end
    g.cx, g.cy, g.strength = 60, 60, 480
    return g
end

-- A raid and a push go home when their enemy makes peace; war with another player changes nothing in that.
for _, others in ipairs({{}, {3}}) do
    for _, case in ipairs({{"raid", raid}, {"push", push}}) do
        local m = memory()
        local g = group(m, case[1], case[1])
        g.raid_n, g.raid_sent = 24, view.time
        g.push_n, g.push_sent, g.push_str, g.manual, g.search_end = 24, view.time, 480, true, view.time + 1000
        stances({2, 3})
        g.manual = false
        case[2](view, m)
        assert(g.task == case[1])
        view.time = view.time + 10000
        stances(others)
        g.manual = case[1] == "push"
        case[2](view, m)
        assert(g.task == "retreat" and g.x == 5 and g.y == 5 and not g.manual, case[1])
        view.time = view.time + 10000
    end
end

local function army_group(m)
    local g = group(m, "army", "attack")
    g.mission, g.enemy, g.phase, g.kind = 2, 2, "task", 0
    return g
end

-- An enemy that is dead has not made peace: its place in the list of enemies goes, the war stays.
dead[2] = true
stances({2, 3})
assert(not A.made_peace(view, 2) and not A.made_peace(view, 0) and not A.made_peace(view, 1))
dead[2] = nil

-- Peace with one of two: the group goes at the other.
local m = memory()
local g = army_group(m)
stances({3})
assign(view, m, g)
assert(g.enemy == 3 and g.task == "attack" and g.x == 90 and g.target == 3)

-- No other enemy, or one whose land nobody knows: home, and at the old enemy again when the truce ends.
for _, others in ipairs({{}, {3}}) do
    m = memory()
    m.army.files[3].buildings = {}
    g = army_group(m)
    stances(others)
    assign(view, m, g)
    assert(g.task == "defend" and g.mission == 0 and g.enemy == 2 and g.x < 30 and g.target == 0)
    assign(view, m, g)
    assert(g.task == "defend" and g.mission == 0)
    stances({2, 3})
    assign(view, m, g)
    assert(g.enemy == 2 and g.task == "attack" and g.x == 60)
end

-- A group that guards an ally's town stays, whoever makes peace with this player.
m = memory()
g = army_group(m)
g.mission = 3
stances({})
assert(not A.peace_task(view, m, g) and g.mission == 3 and g.enemy == 2)

-- A fleet asks for its enemy's ships whatever its mission: it goes home once and stays.
ai.water_sites = function() return {{8, 9}} end
for mission = 0, 3 do
    m = memory()
    g = army_group(m)
    g.sea, g.mission = true, mission
    assign(view, m, g)
    assert(g.task == "defend" and g.mission == 0 and g.x == 8 and g.y == 9)
end

-- Ships under way go back to the shore they left; those at the beach finish the landing.
for _, state in ipairs({"board", "sail", "unload"}) do
    m = memory()
    g = army_group(m)
    local L = {state = state, state_t = 0, ships = {}, soldiers = {}, site_x = 60, site_y = 90, water_x = 58, water_y = 88,
               board_x = 9, board_y = 9, board_wx = 11, board_wy = 11}
    g.crossing = {t = 0, L = L}
    local step = require("lib.navy").landing_step
    require("lib.navy").landing_step = function() end
    stances({})
    cross(view, m, g)
    require("lib.navy").landing_step = step
    if state == "unload" then
        assert(L.state == "unload" and L.site_x == 60 and not g.crossing.home)
    else
        assert(L.state == "sail" and L.site_x == 9 and L.water_x == 11 and g.crossing.home)
    end
end
say("Classic peace checks passed")
