-- Load a prepared policy directory containing classic_lua, or use installed scripts.
package.path = (arg[1] and arg[1] .. "/?.lua;" or "") .. "data/ai/?.lua;" .. package.path
local A = require("classic_lua.army")
local U = require("classic_lua.units")
local ERA = require("lib.era")
local G = require("lib.groups")
local function binding(fn, key, replace)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key)
        if name == key then
            if replace then debug.setupvalue(fn, i, replace) end
            return value
        end
    end
end

local fill = binding(A.step, "fill_requests")
local queue, free, obsolete, groups, checks, calls
local view = {time = 10000, era = ERA.copper, town_x = -1}
local memory = {}
binding(fill, "free_pool", function() return {}, free end)
function G.all() return groups end
function G.add(_, g, ids)
    for _, id in ipairs(ids) do g.units[#g.units + 1] = id end
end
function U.class_tech(_, name)
    checks[name] = (checks[name] or 0) + 1
    if name ~= "unknown" then return {obsolete = obsolete[name]} end
end
function U.request(_, _, name, n)
    assert(n == 1)
    queue[name] = (queue[name] or 0) + 1
end
function U.cancel_request(_, name, n)
    assert(n == 1)
    calls = calls + 1
    queue[name] = math.max(0, (queue[name] or 0) - 1)
end
local function setup()
    local function group(id)
        return {id = id, role = "army", mission = 3, phase = "wait", deadline = 12000, slots = {}, units = {}}
    end
    groups, free, obsolete, queue, checks, calls = {group(1), group(2)}, {}, {old = true}, {}, {}, 0
    return groups[1], groups[2]
end
local function add(g, name, asked)
    g.slots[#g.slots + 1] = {c = name, asked = asked}
    if asked then queue[name] = (queue[name] or 0) + 1 end
end

-- Exact-class survivors fill their old slots once. All unfilled
-- obsolete positions close, including a slot that was never ordered.
local a, b = setup()
free = {{id = 42, type = "old"}}
add(a, "old", true)
add(a, "old", true)
add(a, "current", false)
add(b, "old", true)
add(b, "old", false)
queue.old = 2 -- one paid order has just completed
fill(view, memory)
assert(#a.units == 1 and a.units[1] == 42 and #b.units == 0)
assert(#a.slots == 1 and a.slots[1].c == "current" and #b.slots == 0)
assert(calls == 2 and queue.old == 0 and queue.current == 1 and checks.old == 1)
free = {}
fill(view, memory)
assert(calls == 2 and queue.current == 1)
-- A technology may change while the army is forming. A missing
-- tech record tells us nothing about obsolescence.
obsolete.current = true
add(a, "unknown", true)
fill(view, memory)
assert(calls == 3 and queue.current == 0 and #a.slots == 1 and a.slots[1].c == "unknown")

-- Before Copper, keep the existing rules. The ordinary deadline
-- still cancels only the requests the group actually placed.
a = setup()
add(a, "old", false)
view.era = ERA.stone
fill(view, memory)
assert(queue.old == 1 and not checks.old)
view.era = ERA.copper
view.time = a.deadline
add(a, "old", false)
fill(view, memory)
assert(#a.slots == 0 and calls == 1 and queue.old == 0)
print("Classic obsolete group slots passed")
