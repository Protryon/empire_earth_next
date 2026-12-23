-- Run with earlyanchor, or pass a variant name as the second argument.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local militia = dofile(assert(arg[1]))
local view, memory, known, raiders, workers, troops, orders, result, blocked
local function start(n)
    view = {time = 4000000, era = ERA.copper}
    memory = {t = {}, militia = {fight = {}}}
    known, raiders, workers, troops, orders, result, blocked = {}, {100, 101, 102}, {51, 52, 53}, {}, {}, "ok", {}
    for _, id in ipairs(raiders) do
        known[id] = {id = id, x = 50, y = 40, category = "soldier", type = "raider", hp = 70}
    end
    for id = n, 1, -1 do
        troops[#troops + 1] = id
        known[id] = {id = id, x = 40 - id, y = 40, category = "soldier", type = "guard",
                     attack = 7, speed = 120, action = "idle"}
    end
end
R.town = function() return 40, 40 end
R.unit = function(id) return known[id] end
R.class_of = function(kind) return {ai_kind = kind == "catapult" and 0x14 or 0, family = 2} end
ai = {
    seen = function(query)
        assert(query.enemy and query.armed)
        if query.category then
            assert(query.category == "soldier" and query.near[3] == 24 and query.limit == 12)
        end
        return raiders
    end,
    units = function(query)
        if query.category == "citizen" then
            assert(query.near[3] == 12 and query.limit == 3)
            return workers
        end
        assert(query.category == "soldier")
        return troops
    end,
    reach = function(x) return not blocked[x] end,
    can_hurt = function(kind) return kind ~= "harmless" end,
    attack = function(ids, target)
        orders[#orders + 1] = {ids = ids, target = target}
        return result, "none", result == "ok" and #ids or 0
    end,
}
local function step(delta)
    view.time = view.time + (delta or 0)
    militia.counter_siege(view, memory)
end
local function quiet()
    step()
    assert(#orders == 0 and not next(memory.militia.fight))
end

local variant = arg[2]
if variant then
    if variant == "earlyready" then
        start(10)
        for i = 1, 7 do known[i].action = "move" end
        quiet() -- three idle, only one in the eight nearest
        known[1].action = "idle"
        step(3000)
        assert(#orders == 1 and #orders[1].ids == 8)
    elseif variant == "earlyreserve" then
        start(4)
        known[1].action, known[2].action = "move", "move"
        quiet()
        known[2].action = "idle"
        step(3000)
        assert(#orders == 1 and table.concat(orders[1].ids, ",") == "2,3,4")
    elseif variant == "earlyenough" then
        start(10)
        step()
        assert(#orders == 1 and table.concat(orders[1].ids, ",") == "1,2,3")
    elseif variant == "earlythin" then
        start(4)
        quiet()
        known[4].action = "attack"
        step(3000)
        assert(#orders == 1 and #orders[1].ids == 3)
    elseif variant == "earlyhalf" or variant == "earlykeep" or variant == "earlyfair" then
        for _, n in ipairs({5, 6, 8, 11, 21}) do
            start(n)
            for id = 103, 105 do
                known[id] = {id=id, x=50, y=40, category="soldier", type="raider", hp=70}
                raiders[#raiders + 1] = id
            end
            step()
            if n == 5 then
                assert(#orders == 0)
            else
                local cap = variant == "earlyhalf" and n // 2 or variant == "earlykeep" and n - 3 or n
                assert(#orders == 1 and #orders[1].ids == math.min(8, cap))
            end
        end
    elseif variant == "earlysevere" then
        start(10)
        for id = 103, 105 do
            known[id] = {id=id, x=50, y=40, category="soldier", type="raider", hp=70}
            raiders[#raiders + 1] = id
            step(3000)
            assert(#orders == (id == 105 and 1 or 0))
        end
        assert(#orders[1].ids == 8)
        start(6)
        known[102].type = "catapult"
        step()
        assert(#orders == 1 and orders[1].target == 102 and #orders[1].ids == 2)
    else
        assert(variant == "earlyspace" or variant == "earlycover" or variant == "earlyhold")
        start(12)
        step()
        local delay = variant == "earlyspace" and 9000 or 30000
        assert(memory.militia.fight[1] == view.time + delay)
        step(9000)
        assert(#orders == (variant == "earlycover" and 2 or 1))
        step(21000)
        assert(#orders == (variant == "earlycover" and 3 or 2))
    end
    print("Checked approach rule " .. variant)
    return
end

-- An early response takes the nearest free troops. Equal distances
-- use IDs, even when the source order is reversed.
start(12)
known[2].x = known[1].x
known[3].action = "move"
step()
assert(#orders == 1, "dispatch before a worker takes damage")
assert(orders[1].target == 100 and table.concat(orders[1].ids, ",") == "1,2,3,4,5,6,7,8")
for id = 1, 8 do assert(memory.militia.fight[id] == view.time + 9000) end
assert(not memory.militia.fight[9])
step(3000)
step(3000)
assert(#orders == 1)
step(3000)
assert(#orders == 2)

start(3)
known[3].action = "move"
step()
assert(#orders == 1 and #orders[1].ids == 3)
start(3)
known[2].action, known[3].action = "move", "move"
quiet()
start(2)
quiet()
start(4)
workers[3] = nil
quiet()
start(4)
raiders[3] = nil
quiet()
start(4)
view.era = ERA.stone
quiet()
start(4)
memory.t.deathmatch = true
quiet()
start(6)
known[1].x, known[2].x, known[3].x = 42, 43, 44
quiet()

start(10)
known[1].action = "attack"
known[2].type = "catapult"
known[3].type = "harmless"
known[4].inside = 12
known[5].speed = 0
blocked[known[6].x] = true
memory.militia.fight[7] = view.time + 2000
step()
assert(table.concat(orders[1].ids, ",") == "8,9,10")
assert(memory.militia.fight[7] == view.time + 2000)

start(4)
result = "refused"
step()
assert(#orders == 1 and not next(memory.militia.fight))
result = "ok"
step(3000)
assert(#orders == 2 and memory.militia.fight[1])

-- The existing response to siege takes priority.
start(6)
known[102].type = "catapult"
step()
assert(#orders == 1 and orders[1].target == 102 and #orders[1].ids == 2)
print("Checked early response thresholds, target priority, distance, exclusions and timeouts")
