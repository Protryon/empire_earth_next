-- Pass a prepared policy directory containing classic_lua, or use live scripts.
package.path = (arg[1] and arg[1] .. "/?.lua;" or "") .. "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local econ = require("classic_lua.econ")
local P = require("classic_lua.purchasing")
local function upvalue(fn, key)
    for i = 1, math.huge do
        local name, value = debug.getupvalue(fn, i)
        assert(name, key .. " missing")
        if name == key then return value end
    end
end
local site = econ.drop_site
local view = {era = ERA.copper, time = 600000, town_x = 25, town_y = 20}
local memory = {spears = {}, bm = {stalls = {}}}
local patch = {kind = "gold", type = "mine", x = 20, y = 20, id = 17}
local obstructions, fallback, corners, size
ai = {
    keys = function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys + 1] = k end
        table.sort(keys)
        return keys
    end,
    can_place = function(_, x, y) return not obstructions[x .. "," .. y] end,
}
R.class_of = function(class) return {size = class == "mine" and 1 or size} end
R.find_site = function(_, _, _, opts)
    assert(opts.margin)
    return fallback, 20
end
package.loaded["lib.place"] = {
    spot = function(_, ids, _, _, excluded)
        assert(ids[1] == patch.id)
        corners = corners + 1
        if corners == 1 then return 22, 18 end
        assert(excluded["23,19"] and excluded["22,18"] and not excluded["21,21"])
        return 21, 21
    end,
}
local function expect(class, x, y)
    local a, b = site(view, memory, class, patch, 5)
    assert(a == x and b == y, string.format("%s got %s,%s", class, tostring(a), tostring(b)))
end
for _, class in ipairs({C.settlement, C.town_center}) do
    memory.spears = {}
    view.era = ERA.copper
    size, corners, obstructions, fallback = 2, 0, {}, nil
    expect(class, 21, 20)
    -- The anchor is open. An obstruction in its far corner moves the site.
    obstructions["22,21"] = true
    expect(class, 20, 21)
    obstructions = {["21,21"] = true}
    expect(class, 20, 18)
    -- A larger footprint must check its interior too.
    size = 3
    obstructions = {["22,21"] = true}
    expect(class, 20, 17)
    assert(corners == 0)
    size = 2
    obstructions = {["18,20"] = true, ["20,18"] = true, ["21,20"] = true,
                    ["20,21"] = true, ["23,19"] = true}
    expect(class, 21, 21)
    assert(corners == 2)
    -- Temporary exclusions belong only to that search.
    obstructions = {}
    expect(class, 21, 20)
    view.era = ERA.prehistoric
    obstructions = {["22,21"] = true}
    expect(class, arg[2] == "latesquare" and 21 or 20, arg[2] == "latesquare" and 20 or 21)
end
memory.spears, fallback = nil, 24
expect(C.settlement, 24, 20)
-- An obstruction can appear after site selection. A stale request
-- must release its cost exactly once, even before we can afford it.
if arg[2] == "queueclear" or not arg[2] then
    local B, U = require("classic_lua.build"), require("classic_lua.units")
    ai.units = function() return {} end
    U.class_tech = function() return {producible = true} end
    U.ledger_cost = function(class) return class end
    U.cost = function() return {} end
    P.can_afford = function() return false end
    local paid = {}
    P.remove_costs = function(_, class, n) paid[#paid + 1] = {class, n} end
    local function attempt(class, spears, blocked)
        local m = {t = {epoch_count = 1}, spears = spears}
        view.epoch, view.era = 0, ERA.copper
        obstructions = {["22,21"] = blocked}
        local queue = B.state(m).q[1]
        queue[1] = {class = class, x = 21, y = 20}
        P.construct(view, m)
        return #queue
    end
    assert(attempt(C.settlement, {}, true) == 0)
    assert(attempt(C.town_center, nil, true) == 0)
    assert(attempt(C.settlement, nil, true) == 1)
    assert(attempt(C.settlement, {}, false) == 1)
    assert(#paid == 2 and paid[1][1] == C.settlement and paid[2][1] == C.town_center)
    assert(paid[1][2] == 1 and paid[2][2] == 1)
end
print("Classic storage footprint checks passed")
