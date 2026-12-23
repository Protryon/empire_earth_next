-- Exercise the actual placement and population loops on a crowded town.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local C = T.C
local B = dofile(assert(arg[1]))
package.loaded["classic_lua.build"] = B
local count = arg[2] and dofile(arg[2])
local view, memory, site, calls
local function reset()
    view = {era=ERA.copper, town_x=20, town_y=15, epoch=2, stock={food=100, wood=500, stone=200, gold=10, iron=10}}
    memory = {t={behavior={drop_off_distance=10}, personality={}}}
    site, calls = {}, 0
end
local rm = {centres={{x=37, y=22, u={3}}}}
R.state = function() return rm end
B.centre_drop = function() return 3 end
R.class_of = function() return {size=2} end
R.site_budget_spent = function() return site.exhausted end
R.find_site = function(class, x, y, opt)
    calls = calls + 1
    assert(opt.safe == (view.era >= ERA.copper))
    if x == 37 then assert(y == 22 and opt.margin) return 38, 24 end
    assert(x == 20 and y == 15 and class == C.hospital)
    if opt.margin then
        if site.open then return 23, 19 end
        if site.corner then return 31, 26 end
        return nil
    end
    assert(opt.min == opt.max)
    if site.stop then site.exhausted = true return nil end
    if site.cramped and opt.min == 5 then return 15, 10 end
    if site.cramped and opt.min == 6 then return 14, 15 end
end
ai = {
    units = function(q)
        assert(q.near[1] == 20 and q.near[2] == 15 and q.near[3] == 12 and not q.built)
        return site.present and {55} or {}
    end,
    can_place = function(class, x, y) return x ~= 16 or y ~= 11 end,
}
local function pick(class, x, y, n)
    local actual, b = B.find_site(view, memory, class)
    assert(x == actual and y == b, "wrong hospital location " .. tostring(actual))
    assert(calls == n, "unexpected number of site searches " .. calls)
end
reset(); site.open = true; pick(C.hospital, 23, 19, 1)
reset(); site.cramped = true; pick(C.hospital, 14, 15, 3)
reset(); site.corner = true; pick(C.hospital, 38, 24, 9)
reset(); site.stop = true; pick(C.hospital, nil, nil, 2)
reset(); site.present = true; pick(C.hospital, 38, 24, 1)
reset(); memory.t.deathmatch = true; pick(C.hospital, 38, 24, 1)
reset(); view.era = ERA.stone; pick(C.hospital, 38, 24, 1)
reset(); view.town_x = -1; pick(C.hospital, 38, 24, 1)
reset(); pick(C.temple, 38, 24, 1)
reset(); pick(C.university, 38, 24, 1)
reset(); rm.centres = {}; pick(C.hospital, nil, nil, 0)
if count then
    local U = require("classic_lua.units")
    local check
    for i=1,99 do
        local key, f = debug.getupvalue(count.update, i)
        if key == "check_building_counts" then check = f; break end
    end
    assert(check)
    local queued, have
    B.queue = function(v, m, class) assert(class == C.hospital); queued = queued + 1 end
    B.is_queued = function() return false end
    U.cost = function() return {wood=250, stone=100} end
    U.tree = function() return {} end
    U.class_tech = function(_, class)
        if class == C.hospital then return {available=true, epoch=2} end
    end
    ai.units = function(q)
        if q.type then return have and {1} or {} end
        return {11, 12, 13, 14}
    end
    R.unit = function() return {type=C.citizen} end
    local function request(dm, existing, stone, expected)
        reset()
        memory.t.deathmatch = dm
        memory.t.behavior.units_per_hospital = 2
        memory.t.behavior.hospital_max = 4
        count.state(memory).counts_enabled = true
        view.stock.stone = stone
        queued, have = 0, existing
        check(view, memory)
        assert(queued == expected, "unexpected hospital order count " .. queued)
    end
    request(false, false, 100, 1)
    request(false, false, 99, 0)
    request(false, true, 100, 0)
    request(true, true, 100, 1)
end
print("Checked Classic hospital placement, site budget and order limits")
