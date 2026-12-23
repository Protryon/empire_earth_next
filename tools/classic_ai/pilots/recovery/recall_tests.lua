-- Pass the candidate militia.lua to Lua from the root of the repository.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local selected, outcome, orders, units, workers, raider
local R = require("classic_lua.resource")
local M = dofile(assert(arg[1]))
ai = {
    keys = function(t)
        local keys = {}
        for id in pairs(t) do keys[#keys + 1] = id end
        table.sort(keys)
        return keys
    end,
    unit = function(id) return units[id] end,
    units = function(q) return q.category == "citizen" and workers or {} end,
    seen = function() return {3} end,
    move = function(ids, x, y, opts)
        assert(opts.forced)
        orders[#orders+1] = table.concat(ids, ",") .. "@" .. x .. "," .. y
        return outcome, nil, selected or #ids
    end,
    attack = function(ids, target)
        assert(target == 3)
        orders[#orders+1] = "fight " .. table.concat(ids, ",")
        return "ok", nil, #ids
    end,
}

local function fresh(era, deathmatch)
    workers, selected, outcome = {1, 2}, nil, "ok"
    raider = {id=3, player=3, x=2, y=1, attack=1, hp=1000, category="soldier"}
    units = {[3]=raider}
    for i = 1, 2 do
        units[i] = {id=i, player=2, x=i, y=1, hp=100, attack=1, category="citizen", action="gather"}
    end
    return {me=2, town_x=30, town_y=1, cp={era=era or ERA.copper},
            t={deathmatch=deathmatch, personality={militia=true}}}
end

local function hit(m, ms, expected)
    orders = {}
    M.on_events(m, {{kind="attacked", unit=1, attacker=3}}, ms)
    local result = table.concat(orders, "+")
    assert(result == expected, ms .. " expected [" .. expected .. "], got [" .. result .. "]")
end

local function moving()
    for i = 1, 2 do
        units[i].action, units[i].tx, units[i].ty = "move", 30+i, 2
    end
end

if arg[2] == "course" or arg[2] == "holdcourse" then
    local function change(x)
        local m = fresh()
        hit(m, 0, "1,2@30,1")
        moving()
        m.town_x = x
        hit(m, 4000, "1,2@" .. x .. ",1")
        moving()
        m.town_x = 30
        return m
    end
    -- The victim still retreats. A worker heading to a safe place
    -- keeps going if told to return to the previous, distant goal.
    local m = change(60)
    hit(m, 8000, "1@30,1")
    assert(m.militia.retreat[2] == 4000)
    hit(change(42), 8000, "1,2@30,1")
    hit(change(60), 16000, "1,2@30,1")
    m = change(60)
    units[2].action = "gather"
    hit(m, 8000, "1,2@30,1")
    m = change(60)
    m.town_x = 84
    hit(m, 8000, "1,2@84,1")
    m = change(60)
    local zones = R.state(m).danger
    zones[#zones+1] = {x=60, y=1, time=5000}
    hit(m, 8000, "1,2@30,1")
    m = change(60)
    m.town_x = 60
    hit(m, 8000, arg[2] == "course" and "1,2@60,1" or "")
    m.town_x = 30
    hit(m, 12000, "1@30,1")
    print("Verified victim, return, danger, repeated goals, alternative goals and expiry")
    return
end

-- The individual formation tiles differ from the group destination.
local m = fresh()
hit(m, 0, "1,2@30,1")
moving()
hit(m, 4000, "")
assert(m.militia.retreat[1] == 0 and #R.state(m).danger == 2)
units[2].action = "gather"
hit(m, 8000, "2@30,1")
moving()
hit(m, 12000, "1@30,1")
m.town_x = 34
hit(m, 16000, "1,2@34,1")

-- A failed or partial retreat does not establish a destination.
for _, trial in ipairs({{"refused",0}, {"ok",1}}) do
    m = fresh()
    outcome, selected = trial[1], trial[2]
    hit(m, 0, "1,2@30,1")
    moving()
    outcome, selected = "ok", nil
    hit(m, 4000, "1,2@30,1")
    units[2].tx = nil
    hit(m, 8000, "2@30,1")
end

-- Do not retain obsolete refuge information after joining a fight.
m = fresh()
workers = {1}
hit(m, 0, "1@30,1")
moving()
raider.hp = 25
hit(m, 8000, "fight 1")
assert(not m.militia.retreat[1] and not m.militia.refuge[1])

for _, rule in ipairs({{ERA.stone, false}, {ERA.copper, true}}) do
    m = fresh(rule[1], rule[2])
    hit(m, 0, "1,2@30,1")
    moving()
    hit(m, 4000, "1,2@30,1")
    assert(not m.militia.refuge)
end
print("Verified group goals, partial retreats, redirects, expiration, combat and opening rules")
