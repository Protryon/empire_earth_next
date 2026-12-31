-- From the repository root, check the options and order of Classic site searches.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local C = require("classic_lua.tune").C
local view = {time = 60000, town_x = 20, town_y = 20}
local memory = {t = {behavior = {drop_off_distance = 9}, personality = {demand_split = true}}}
ai = {}
local centres = R.state(memory).centres
centres[1] = {x = 16, y = 20, active = true, u = {1}}
centres[2] = {x = 28, y = 20, active = true, u = {2}}
B.centre_drop = function(_, c) return c end
-- The first hospital goes near the guards. An additional hospital
-- uses the regular support site search exercised below.
local has_hospital, has_factory = false, true
ai.units = function(opts)
    if opts.type == C.siege_factory then
        assert(opts.limit == 1 and not opts.built)
        return has_factory and {43} or {}
    end
    assert(view.era >= ERA.copper and opts.type == C.hospital and opts.limit == 1)
    assert(opts.near[1] == 20 and opts.near[2] == 20 and opts.near[3] == 12)
    return has_hospital and {42} or {}
end
view.era = ERA.copper
R.begin_step(view)
ai.find_site = function(class, x, y, opts)
    assert(class == C.hospital and x == 20 and y == 20)
    assert(opts.min == 3 and opts.max == 12 and opts.margin and opts.safe)
    return 23, 24
end
local hx, hy = B.find_site(view, memory, C.hospital)
assert(hx == 23 and hy == 24)
has_hospital = true
local function find(class, era, far, succeeds)
    view.era = era
    R.begin_step(view)
    local tries = 0
    ai.find_site = function(name, x, y, opts)
        tries = tries + 1
        assert(name == class and opts.margin and opts.min == 2 and opts.max == 14)
        assert((opts.far or false) == far)
        assert(opts.safe == (era >= ERA.copper))
        if tries == succeeds then return x, y end
    end
    local x, y = B.find_site(view, memory, class)
    assert(tries == (succeeds or (far and 3 or 2)))
    assert(x == ({16, 28, 20})[succeeds] and y == (succeeds and 20 or nil))
end
for _, class in ipairs({C.hospital, C.university, C.temple}) do
    find(class, ERA.stone, false, 1)
    find(class, ERA.copper, false, 2)
    find(class, ERA.bronze, false, nil)
end
for _, class in ipairs({C.barracks, C.archery_range, C.stable, C.siege_factory, C.tank_factory, C.cyber_factory,
                        C.cyber_lab}) do
    find(class, ERA.stone, true, 1)
    find(class, ERA.copper, true, 2)
    find(class, ERA.bronze, true, 3)
    find(class, ERA.bronze, true, nil)
end

-- A failed probe at the limit ends the search. The last allowed
-- probe may still succeed. Further trainers skip the centre list
-- until a new step provides a fresh allowance.
do
    local drop, town = B.centre_drop, R.town
    local probes, scans, visits = 0, 0, 0
    function B.centre_drop(m, c)
        scans = scans + 1
        return drop(m, c)
    end
    function R.town(v)
        visits = visits + 1
        return town(v)
    end
    function ai.find_site(name, x, y)
        probes = probes + 1
        if probes == 16 then return x, y end
    end
    R.begin_step(view)
    for _ = 1, 15 do assert(not R.find_site(C.barracks, 0, 0, {})) end
    assert(B.find_site(view, memory, C.barracks) == 16)
    assert(probes == 16 and not R.site_budget_spent())
    local before = visits
    assert(not B.find_site(view, memory, C.stable) and R.site_budget_spent())
    assert(visits == before + 1, "do not retry the town after the budget runs out")
    assert(not B.find_site(view, memory, C.tank_factory))
    assert(probes == 16 and scans == 4 and visits == before + 1)
    B.centre_drop, R.town = drop, town
    find(C.stable, ERA.bronze, true, 1)
end

-- The first factory can fit in a crowded town. Reject the corner
-- outside the radius, both sites overlapping a blocked corner, and
-- the one closing a pocket with three trees below the foundation.
view.era, has_factory = ERA.bronze, false
R.begin_step(view)
local attempts = 0
ai.tile = function(x, y)
    local tree = y == 22 and (x == 27 or x == 29) or y == 23 and x == 28
    return {continent = tree and 0 or 1}
end
R.class_of = function(class) assert(class == C.siege_factory) return {size=2} end
ai.can_place = function(class, x, y)
    assert(class == C.siege_factory)
    return x ~= 27 or y ~= 21
end
ai.find_site = function(class, x, y, opts)
    attempts = attempts + 1
    assert(class == C.siege_factory and x == 20 and y == 20 and opts.safe)
    if attempts == 1 then
        assert(opts.min == 4 and opts.max == 12 and opts.margin)
        return 30, 30
    end
    assert(not opts.margin and opts.min == opts.max and opts.min == 4 + attempts)
    return 20 + opts.min, 20
end
local fx, fy = B.find_site(view, memory, C.siege_factory)
assert(fx == 29 and fy == 20 and attempts == 5)

-- One additional search per completed pass, cycling around the town.
-- An exhausted budget must not advance past an untried area.
memory.t.epoch_count = ERA.space + 1
local probe = 0
local old_enemy, old_danger = R.enemy_near, R.danger_at
R.enemy_near = function(x, y) return x == 20 and y == 12 end
R.danger_at = function(_, x, y) return x == 24 and y == 12 end
ai.reach = function(a, b, x, y)
    assert(a == 20 and b == 20)
    return x ~= 16 or y ~= 12
end
ai.can_place = function(_, x, y) return x ~= 29 or y ~= 13 end
ai.find_site = function(class, x, y, opts)
    assert(class == C.siege_factory and opts.safe)
    if opts.max ~= 2 then return end
    assert(x == 12 + 4 * (probe % 5) and y == 12 + 4 * (probe // 5))
    probe = probe + 1
    -- An out-of-radius anchor, disconnected land, a visible enemy,
    -- remembered danger, a blocked corner, then a usable site.
    if probe == 1 then return 10, 10 end
    return x, y
end
R.begin_step(view)
for i = 1, 8 do R.find_site(C.siege_factory, 0, 0, {max=10, safe=true}) end
assert(not B.find_site(view, memory, C.siege_factory) and R.site_budget_spent())
assert(probe == 0 and not B.state(memory).factory_probe)
for i = 1, 5 do
    R.begin_step(view)
    assert(not B.find_site(view, memory, C.siege_factory))
    assert(probe == i)
end
R.begin_step(view)
fx, fy = B.find_site(view, memory, C.siege_factory)
assert(fx == 12 and fy == 16 and probe == 6)
R.enemy_near, R.danger_at = old_enemy, old_danger
memory.t.deathmatch = true
find(C.siege_factory, ERA.bronze, true, 1)
memory.t.deathmatch = false

-- A hospital tucked between shoreline and barracks can close a
-- three-cell strip along one face of an otherwise accessible factory.
do
    local town = {time=130000, era=ERA.dark, town_x=25, town_y=55}
    local buildings = {
        [1] = {type=C.siege_factory, x=19, y=50},
        [2] = {type=C.barracks, x=23, y=48},
    }
    local gap, scans = false, 0
    function ai.tile(x, y)
        if gap and x == 20 and y == 47 then return {continent=1} end
        return {continent=x+y >= 68 and 1 or 0}
    end
    function ai.units(opts)
        if opts.type == C.hospital then return {} end
        if opts.type == C.siege_factory then
            assert(opts.near[3] == 6)
            if opts.near[1] ~= 21 then return {} end
            return buildings[3] and {3} or {1}
        end
        assert(opts.category == "building" and opts.near[3] == 10)
        scans = scans + 1
        return buildings[3] and {1, 2, 3} or {1, 2}
    end
    function ai.find_site(class, x, y, opts)
        assert(class == C.hospital and opts.safe)
        if not opts.margin and opts.min == 7 then return 21, 48 end
        if not opts.margin and opts.min == 8 then return 26, 47 end
    end
    function ai.can_place() return true end
    function R.unit(id) return buildings[id] end
    function R.class_of() return {size=2} end
    R.begin_step(town)
    local x, y = B.find_site(town, memory, C.hospital)
    assert(x == 26 and y == 47 and scans == 1)
    gap = true
    R.begin_step(town)
    assert(B.find_site(town, memory, C.hospital) == 21, "an open route still fits")
    gap = false
    buildings[1].type = C.university
    buildings[3] = {type=C.siege_factory, x=19, y=53}
    R.begin_step(town)
    assert(B.find_site(town, memory, C.hospital) == 21, "a separate pocket does not seal this factory")
end

-- A settlement stays attached to its resource cluster.
B.centre_drop = function() return nil end
ai.find_site = function(class, x, y, opts)
    assert(class == C.settlement and opts.margin and opts.max == 8 and not opts.safe)
    return x, y
end
assert(B.find_site(view, memory, C.settlement) == 16)
print("Classic production and support placement checks passed")
