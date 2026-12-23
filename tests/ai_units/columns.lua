-- ai.get gives what ai.unit gives, field by field. Run with seed 2, two computers, the next engine and
-- EE_AI_NEXT_SCRIPT=columns, for 1800 s or more: both players play Classic, and every 20 s check their own units, the
-- enemies they see and the resources near their town.
local AI = require("classic_lua.main")
local P = {}
for name, value in pairs(AI) do P[name] = value end

local FIELDS = {
    "id", "type", "category", "player", "x", "y", "px", "py", "kind", "amount", "untapped", "workers", "has_room",
    "hp", "hp_max", "attack", "range", "sight", "speed", "armed", "built", "pending", "action", "tx", "ty", "gathers",
    "waiting", "stalled", "target", "inside", "base", "crosses_forest", "crosses_cliff", "cargo", "garrisoned", "queue",
    "producing", "queued", "stance", "held", "power", "power_max", "attacker",
}
local KNOWN = {}
for _, name in ipairs(FIELDS) do KNOWN[name] = true end

local function same(a, b)
    if type(a) ~= "table" or type(b) ~= "table" then return a == b end
    if #a ~= #b then return false end
    for i = 1, #a do if a[i] ~= b[i] then return false end end
    return true
end

local function check(ids, records, fields, seen)
    local cols = ai.get(ids, fields)
    for _, name in ipairs(fields) do
        local col = assert(cols[name], name)
        for i in ipairs(ids) do
            local want = (records[i] or {})[name]
            if not same(col[i], want) then
                error(string.format("%s of %d: get %s, unit %s", name, ids[i], tostring(col[i]), tostring(want)))
            end
            if want ~= nil then seen[name] = (seen[name] or 0) + 1 end
        end
    end
end

function P.step(view, mem)
    local orders = AI.step(view, mem)
    local test = mem.columns or {next = 0, seen = {}}
    mem.columns = test
    if view.town_x < 0 or view.time < test.next then return orders end
    test.next = view.time + 20000
    local ids = {}
    local function add(list) for _, id in ipairs(list) do ids[#ids + 1] = id end end
    add(ai.units{limit = 120})
    add(ai.seen{limit = 30})
    add(ai.resources{near = {view.town_x, view.town_y, 30}, limit = 30})
    ids[#ids + 1] = 999999999 -- no such unit
    local records = {}
    for i, id in ipairs(ids) do
        records[i] = ai.unit(id) or false
        for name in pairs(records[i] or {}) do assert(KNOWN[name], name .. " is not in the test's list") end
    end
    check(ids, records, FIELDS, test.seen)
    for _, name in ipairs(FIELDS) do check(ids, records, {name}, {}) end
    check(ids, records, {"x", "x", "hp", "y"}, {})
    local odd = ai.get(ids, {"no_such_field", "hp"})
    assert(next(odd.no_such_field) == nil and odd.hp[1] == records[1].hp)

    local names = {}
    for _, name in ipairs(FIELDS) do if test.seen[name] then names[#names + 1] = name .. "=" .. test.seen[name] end end
    print("columns ok units=" .. #ids .. " " .. table.concat(names, " "))
    return orders
end

return P
