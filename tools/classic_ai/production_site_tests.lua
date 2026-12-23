-- From the repository root, check the options and order of Classic site searches.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local B = require("classic_lua.build")
local C = require("classic_lua.tune").C
local view = {time = 60000, town_x = 20, town_y = 20}
local memory = {t = {behavior = {drop_off_distance = 9}}}
ai = {}
local centres = R.state(memory).centres
centres[1] = {x = 16, y = 20, active = true, u = {1}}
centres[2] = {x = 28, y = 20, active = true, u = {2}}
B.centre_drop = function(_, c) return c end
-- The first hospital goes near the guards. An additional hospital
-- uses the regular support site search exercised below.
local has_hospital = false
ai.units = function(opts)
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

-- A settlement stays attached to its resource cluster.
B.centre_drop = function() return nil end
ai.find_site = function(class, x, y, opts)
    assert(class == C.settlement and opts.margin and opts.max == 8 and not opts.safe)
    return x, y
end
assert(B.find_site(view, memory, C.settlement) == 16)
print("Classic production and support placement checks passed")
