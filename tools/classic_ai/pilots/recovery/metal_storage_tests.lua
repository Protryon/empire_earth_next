-- Run in the repository root, with a prepared goldretry econ.lua.
package.path = "data/ai/?.lua;" .. package.path
local C = require("classic_lua.tune").C
local R = require("classic_lua.resource")
local econ = dofile(assert(arg[1], "expected the experimental econ.lua"))
local function upvalue(fn, key)
    for i = 1, math.huge do
        local name, v = debug.getupvalue(fn, i)
        assert(name, key .. " missing")
        if name == key then return v end
    end
end
local site = upvalue(upvalue(econ.update, "settlement_for"), "drop_site")
local view = {time = 600000, town_x = 25, town_y = 20}
local memory = {spears = {}, bm = {stalls = {}}}
local target = {id = 17, type = "deposit", x = 20, y = 20}
local edge, corner, fallback = true, nil, nil
ai = {
    keys = function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys + 1] = k end
        table.sort(keys)
        return keys
    end,
    can_place = function() return edge end,
}
R.class_of = function(class) return {size = class == "deposit" and 1 or 2} end
R.find_site = function() return fallback, 20 end
package.loaded["lib.place"] = {
    spot = function(_, ids, _, _, blocked)
        assert(ids[1] == target.id)
        assert(blocked and blocked["21,20"] and not blocked["21,21"])
        return corner, 21
    end,
}
local function expect(kind, class, x, y, direct)
    target.kind = kind
    local a, b = site(view, memory, class, target, 5, not direct)
    assert(a == x and b == y, string.format("%s %s got %s,%s", kind, class, tostring(a), tostring(b)))
end
for _, class in ipairs({C.settlement, C.town_center}) do
    local record = {n = 1, class = class, t = 0, x = 21, y = 20}
    view.time, edge, corner, fallback = 600000, true, nil, nil
    memory.bm.stalls = {}
    expect("gold", class, 21, 20)
    memory.bm.stalls.last = record
    expect("gold", class, 20, 21)
    if arg[2] == "plangold" then
        expect("gold", class, 21, 20, true)
    else
        expect("gold", class, 20, 21, true)
    end
    expect("iron", class, 20, 21)
    expect("iron", class, 20, 21, true)
    expect("stone", class, 21, 20)
    expect("wood", class, 21, 20)
    expect("gold", class == C.settlement and C.town_center or C.settlement, 21, 20)
    edge, corner = false, 21
    expect("gold", class, 21, 21)
    corner, fallback = nil, 21
    expect("gold", class, nil, nil)
    fallback = 22
    expect("gold", class, 22, 20)
    edge, view.time = true, 600001
    expect("gold", class, 21, 20)
end
memory.spears = nil
memory.bm.stalls.last = {n = 1, class = C.settlement, t = 9000, x = 21, y = 20}
fallback = 21
expect("gold", C.settlement, 21, 20)
print("Classic metal drop site checks passed")
