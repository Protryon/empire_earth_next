-- Run against the installed Classic army or a prepared pilot.
package.path = "data/ai/?.lua;" .. package.path
local Army = dofile(arg[1] or "data/ai/classic_lua/army.lua")
local function upvalue(fn, name)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(fn, i)
        assert(key, "missing " .. name)
        if key == name then return value end
    end
end

local refresh = upvalue(Army.prepare, "refresh_members")
local G = require("lib.groups")
local members = upvalue(G.add, "members")
local view, memory = {time = 1000}, {me = 1}
local spent, reads = 0, 0
local owner = {[11] = 1, [12] = 2, [13] = 1, [15] = 1}
local next_id = {[1] = 11, [2] = 12, [3] = 13}
local function resolve(id)
    if view.time <= 600000 then id = next_id[id] or id end
    if owner[id] then
        return {id = id, player = owner[id], x = 3, y = 6, hp = 80, attack = 4, type = "arch06_long_bow"}
    end
end
ai = {
    me = function() return memory.me end,
    used = function() return spent, 1000 end,
    unit = resolve,
    keys = function(t)
        local ids = {}
        for k in pairs(t) do ids[#ids + 1] = k end
        table.sort(ids)
        return ids
    end,
    get = function(ids)
        reads = reads + 1
        local c = {id = {}, player = {}}
        for k, id in ipairs(ids) do
            local u = resolve(id)
            if u then c.id[k], c.player[k] = u.id, u.player end
        end
        return c
    end,
}
local army = {groups = {
    [1] = {units = {1, 15}, aims = {[1] = 9, [11] = 8, [15] = 7}},
    [2] = {units = {2, 3, 4}, aims = {[2] = 9}},
    [3] = {units = {}, aims = {}},
}}
local g, h = army.groups[1], army.groups[2]
g.id, g.role, g.phase = 1, "army", "gather"
h.id, h.role, h.phase = 2, "army", "task"
local notes, report = {}, print
print = function(message) notes[#notes+1] = message end
spent = 900
refresh(view, memory, army)
assert(reads == 0 and g.units[1] == 1)
spent = 200
refresh(view, memory, army)
assert(reads == 2 and g.units[1] == 11 and g.units[2] == 15)
assert(not g.aims[1] and g.aims[11] == 8 and g.aims[15] == 7)
assert(h.units[1] == 2 and h.units[2] == 13 and h.units[3] == 4)
assert(h.aims[2] == 9 and not h.lost)
refresh(view, memory, army)
assert(reads == 2)
print = report
assert(#notes == 1 and notes[1] == "classic_lua army.swap id=2 old=3 new=13 type=arch06_long_bow")
-- The second group's first ID still resolves to a visible enemy after
-- conversion. Only the upgraded soldier contributes to the group.
local surviving, x, y, strength = members(h)
assert(#surviving == 1 and surviving[1].id == 13 and strength == 320)
assert(#h.units == 1 and h.units[1] == 13 and h.lost == 2 and h.aims[2] == nil)
assert(x == 3 and y == 6)
members(h)
assert(h.lost == 2)
view.time = 601000
local current = members(g)
assert(#current == 2 and g.units[1] == 11 and not g.lost)
local old = {units = {1, 15}, aims = {}}
assert(#members(old) == 1 and old.lost == 1)
print("Classic upgraded group members passed")

-- A soldier can die after the last group step but before a release or
-- march. The strategy assigns both before lib.groups updates the roster.
local fill = Army.fill_requests
local update = Army.update_groups
local pop = upvalue(upvalue(Army.move_groups, "unit_allowance"), "groups_pop")
local function replace(fn, key, value)
    for i = 1, math.huge do
        local name = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then debug.setupvalue(fn, i, value) return end
    end
end
replace(fill, "free_pool", function() return {}, {} end)
local launched = 0
replace(update, "assign_task", function(_, _, group)
    group.task, group.x, group.y = "attack", 9, 10
    launched = launched + 1
end)
local ERA = require("lib.era")
view.era, view.town_x, view.town_y = ERA.bronze, 3, 6
view.time = 300000
ai.class = function(name) return {pop=name == "gun" and 3 or 1} end
ai.seen = function() return {} end
local inside = {}
ai.get = function(ids, fields)
    local cols = {}
    for _, name in ipairs(fields) do cols[name] = {} end
    for k, old in ipairs(ids) do
        local u = resolve(old)
        if u then
            u.inside = inside[u.id]
            u.type = u.id == 13 and "gun" or "soldier"
            for _, name in ipairs(fields) do cols[name][k] = u[name] end
        end
    end
    return cols
end
local function waiting(ids)
    local group = {id=8, units=ids, mission=2, phase="wait", phase_t=0, deadline=600000,
                   role="army", state="arrived", slots={{c="soldier"}}, aims={}}
    memory.army = {groups={[8]=group}}
    return group
end
local U = require("classic_lua.units")
local ordered = 0
local P = require("classic_lua.purchasing")
P.request_unit = function() ordered = ordered + 1 end
U.production = function() return 0 end
local function recruit(view, memory)
    fill(view, memory)
    memory.um = {req={{}}, waiting={}}
    P.reconcile(view, memory, G.all(memory.army), {}, false)
end
local team = waiting({1, 2, 3, 4, 11, 15})
assert(pop(memory) == 6, "one active upgrade, one gun, one soldier, one unfilled slot")
local muster = upvalue(fill, "muster")
assert(muster(team) == 3 and team.lost == 2 and #team.units == 3)
assert(team.units[1] == 11 and team.units[2] == 13 and team.units[3] == 15)
assert(muster(team) == 3 and team.lost == 2)
local squad = {}
for i = 21, 32 do squad[#squad+1] = i; owner[i] = 1 end
team = waiting(squad)
owner[26] = nil
recruit(view, memory)
assert(#team.units == 11 and team.lost == 1 and #team.slots == 1 and ordered == 1)
owner[26] = 1
team = waiting(squad)
inside[26] = 50
recruit(view, memory)
assert(#team.units == 12 and #team.slots == 1 and ordered == 2)
inside[26] = nil
team = waiting(squad)
recruit(view, memory)
assert(#team.units == 12 and #team.slots == 0 and ordered == 2)
team = waiting({2, 4})
team.phase, team.slots = "gather", {}
update(view, memory)
assert(launched == 0 and #team.units == 0 and team.lost == 2, "no phantom march")
team = waiting({1, 2, 4, 15})
team.phase, team.slots = "gather", {}
update(view, memory)
assert(launched == 1 and #team.units == 2 and team.units[1] == 11 and team.units[2] == 15)
assert(team.lost == 2 and team.phase == "task")
local extra = waiting({1, 2, 3, 4, 11, 15})
memory.army.groups[7] = {role="raid", units={11, 21, 2, 4}}
memory.army.groups[9] = {role="army", units={3, 15}}
local used, groups, live, slots = pop(memory, true)
assert(used == 6 and groups == 3 and live == 4 and slots == 1)
assert(pop(memory) == 6 and #extra.units == 6)
-- Garrisoning, duplicate handles and converted soldiers cannot make a
-- formation ready. A stall can only cancel it, even in a late game.
for _, t in ipairs({1200000, 4800000}) do
    local group = waiting({1, 2, 4, 11, 15})
    group.march_size, view.time, inside[15] = 2, t, true
    local cancel, send = Army.assembling(view, group)
    assert(not cancel and not send and group.peak_ready == 1)
    local check = group.deadline
    view.time = check-1
    cancel, send = Army.assembling(view, group)
    assert(not cancel and not send and group.deadline == check)
    inside[15] = nil
    cancel, send = Army.assembling(view, group)
    assert(not cancel and send and group.peak_ready == 2 and group.deadline > check)
    group.march_size = 3
    view.time = group.deadline
    cancel, send = Army.assembling(view, group)
    assert(cancel and not send and group.stalled)
end
print("Classic live release and departure counts passed")
