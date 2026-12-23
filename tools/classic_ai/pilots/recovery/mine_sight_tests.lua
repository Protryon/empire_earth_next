-- Run against the prepared recovery pilots.
package.path = "data/ai/?.lua;" .. package.path
local root = assert(arg[1])
local function bind(fn, key)
    for i = 1, math.huge do
        local name, v = debug.getupvalue(fn, i)
        assert(name, key)
        if key == name then return v end
    end
end

local v = {time = 1000000, town_x = 7, town_y = 7}
local people, tower, reachable, visible = {1, 2}, nil, true, false
local units = {
    [1] = {x=39, y=60, player=2, action="busy"},
    [2] = {x=42, y=60, player=2, action="busy"},
    [3] = {x=31, y=60, player=2, action="busy"},
    [4] = {x=38, y=60, player=2, action="move"},
    [5] = {x=40, y=61, player=3, action="busy"},
    [6] = {x=40, y=62, player=2, action="busy"},
    [7] = {x=41, y=59, player=2, action="busy"},
    [10] = {x=40, y=60, amount=1}
}
ai = {
    keys = function(t)
        local ks = {}
        for k in pairs(t) do ks[#ks + 1] = k end
        table.sort(ks)
        return ks
    end,
    get = dofile("tools/classic_ai/unit_columns.lua"),
    unit = function(id) return units[id] end,
    seen = function(q) return q.armed and {} or people end,
    resources = function(q) return q.kind == "gold" and {10} or {} end,
    reach = function() return reachable end,
    class = function() return {attack=8, range=600} end,
    memory = function() return tower and {{type="tower", x=tower, y=60}} or {} end,
    tile = function() return {visible=visible} end,
}
local function load_rule(tag)
    local raid = bind(dofile(root .. "/" .. tag .. "/classic_lua/army.lua").step, "raid_step")
    return bind(raid, "note_miners"), bind(raid, "ore_target")
end

local observe, target = load_rule("orehold")
local _, edge = load_rule("oreedge")
local _, rich = load_rule("richore")
local a = {}
people = {1, 3, 4, 5}
observe(v, a)
assert(not target(v, a, 2, 7))
people = {1, 2}
units[10].amount = 0
observe(v, a)
assert(not target(v, a, 2, 7))
units[10].amount = 1
observe(v, a)
assert(target(v, a, 2, 7).n == 2 and not rich(v, a, 2, 7))
assert(not target(v, a, 3, 7))
reachable = false
assert(not target(v, a, 2, 7))
reachable = true
tower = 47
assert(not target(v, a, 2, 7) and edge(v, a, 2, 7))
tower = 46
assert(not edge(v, a, 2, 7))
tower = nil
people = {1, 2, 6, 7}
v.time = 1005000
observe(v, a)
people = {}
v.time = 1095000
observe(v, a)
assert(rich(v, a, 2, 7).n == 4)
v.time = 1095001
assert(not rich(v, a, 2, 7))
v.time = 1185000
observe(v, a)
assert(target(v, a, 2, 7))
v.time = 1185001
observe(v, a)
assert(not target(v, a, 2, 7))
people = {1, 2}
observe(v, a)
visible, people = true, {}
v.time = v.time + 60000
observe(v, a)
assert(target(v, a, 2, 7))
v.time = v.time + 1
observe(v, a)
assert(not target(v, a, 2, 7))

for _, tag in ipairs({"orecontact", "orecontactwatch"}) do
    local lib = dofile(root .. "/" .. tag .. "/classic_lua/lib/groups.lua")
    local mark = bind(bind(lib.step, "group_step"), "mark_ore")
    local cands = {{kind="citizen", u=units[1]}, {kind="citizen", u=units[3]},
                   {kind="citizen", u=units[4]}, {kind="soldier", u=units[2]}}
    mark({id=7}, cands, 42, 61)
    assert(cands[1].ore == "gold")
    for i = 2, #cands do assert(not cands[i].ore) end
end
print("Classic mine sight, age, reach, cover, owner and activity checks passed")
