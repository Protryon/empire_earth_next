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

local refresh = upvalue(Army.step, "refresh_members")
local G = require("lib.groups")
local members = upvalue(G.add, "members")
local view, memory = {time = 1000}, {me = 1}
local spent, reads = 0, 0
local owner = {[11] = 1, [12] = 2, [13] = 1, [15] = 1}
local next_id = {[1] = 11, [2] = 12, [3] = 13}
local function resolve(id)
    if view.time <= 600000 then id = next_id[id] or id end
    if owner[id] then
        return {id = id, player = owner[id], x = 3, y = 6, hp = 80, attack = 4}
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
