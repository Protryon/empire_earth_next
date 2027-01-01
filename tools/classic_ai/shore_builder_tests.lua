-- A navy yard search on 49022 tested the same unreachable shore
-- against the entire workforce until the callback ran out of time.
package.path = "data/ai/?.lua;" .. package.path
local B = require("classic_lua.build")
local R = require("classic_lua.resource")
local T = require("classic_lua.tune")
local D = require("classic_lua.dispatch")
local workers, sites, land, shore, checks
local view = {time=60000, town_x=1, town_y=1}
ai = {
    reach = function(x, y, tx, ty)
        checks = checks + 1
        return land[x] ~= nil and land[x] == land[tx]
    end,
    shore = function(x, y)
        local tile = shore[x]
        if tile then return tile, 10, 1, land[tile] end
    end,
    water_sites = function() return sites end,
    can_place = function() return true end,
    tile = function() return {} end,
    keys = function() return {} end,
    units = function() return {} end,
}
function R.enemy_near() return false end
function R.class_of() return {size=1} end
function B.available_citizens() return workers end
function D.can_join(id) return id ~= 999 end
local function search()
    checks = 0
    R.begin_step(view)
    local m = {t={epoch_count=1}}
    return B.find_site(view, m, T.C.navy_yard)
end

workers, sites, land, shore = {}, {}, {}, {}
for i = 1, 208 do
    workers[i] = {id=i, x=1, y=10, action="idle"}
end
land[1], land[2] = 1, 2
for i = 1, 48 do
    sites[i] = {10*i, 20}
    shore[10*i] = 2
end
assert(search() == nil)
assert(checks < 5 * #workers, "one isolated coastline cannot cost 48 workforce scans")

-- The final site can be on the common land or reachable through its
-- footprint even if the water tile itself belongs to another region.
land[480] = 1
assert(search() == 480)
land[480], shore[480] = 2, 1
assert(search() == 480)
shore[480] = 2
-- A worker on another island may be the only valid builder. The
-- nearest-worker check must still respect the command reservation.
shore[10] = nil
workers[#workers+1] = {id=999, x=2, y=10, action="idle"}
assert(search() == nil)
workers[#workers].id = 1000
assert(search() == 20)
workers = {}
assert(search() == nil)

-- An alarm can make a reachable coast unsafe. Screen every starting
-- tile once per candidate, even when many idle citizens share it.
land[2] = 1
for i = 1, 48 do land[10*i] = 1 end
workers[1] = {id=999, x=1, y=10, action="idle"}
for i = 2, 208 do
    workers[i] = {id=i, x=1, y=10, action="idle"}
end
workers[209] = {id=1001, x=1, y=11, action="idle"}
local routes, allow = 0, 0
function R.travel_clear(_, w, b, kind, inspect)
    assert(w.id ~= 999 and kind == "build" and inspect)
    routes = routes + 1
    return w.y == 11 and b.x == allow
end
local m = {t={epoch_count=1}, dispatch={}}
R.begin_step(view)
assert(B.find_site(view, m, T.C.dock) == nil)
assert(routes == 96, "two distinct origins across 48 rejected sites")
allow, routes = 480, 0
assert(B.find_site(view, m, T.C.navy_yard) == 480 and routes == 96)
assert(B.find_builder(m, 480, 20, T.C.navy_yard).id == 1001)
-- At 78% the next site is still available. A higher charge ends
-- this search without spending the rest of the turn on routes.
local charge = 1560000
ai.used = function() return charge, 2000000 end
routes, allow = 0, 20
assert(B.find_site(view, m, T.C.dock) == 20 and routes == 4)
charge, routes = 1560001, 0
assert(B.find_site(view, m, T.C.dock) == nil and routes == 2)
-- The first narrow shore was usable. Keep it when the search
-- for a wider launch is cut short.
routes, allow = 0, 10
local tile = ai.tile
ai.tile = function() return nil end
assert(B.find_site(view, m, T.C.dock) == 10 and routes == 2)
ai.tile = tile
-- On the next turn a full search can still reach the final site.
charge, routes, allow = 0, 0, 480
R.begin_step(view)
assert(B.find_site(view, m, T.C.navy_yard) == 480 and routes == 96)
ai.used = nil
-- Reservation of one worker must not hide a free worker on the tile.
workers[2].y = 11
workers[1].y = 11
workers[209] = nil
assert(B.find_site(view, m, T.C.navy_yard) == 480)
assert(B.find_builder(m, 480, 20, T.C.navy_yard).id == 2)
-- Like map 60409, use many distinct worker tiles, with one smaller
-- community on another island and a third, uninhabited shoreline.
-- The first 47 sites are unreachable. The last one is reachable from
-- island two, but only its second worker has a safe walk.
workers, land, shore = {}, {}, {}
for i = 1, 208 do
    local x = 500 + i
    land[x] = i % 10 == 0 and 2 or 1
    workers[i] = {id=i, x=x, y=10, action="idle"}
end
land[1], land[2], land[3] = 1, 2, 3
for i = 1, 48 do shore[10*i] = 3 end
assert(search() == nil)
assert(checks < 5 * #workers, "two islands must not restore a full worker scan per site")
shore[480] = 2
checks, routes = 0, 0
function R.travel_clear(_, w, b)
    routes = routes + 1
    assert(b.x == 480 and w.id == routes * 10)
    return w.id == 20
end
R.begin_step(view)
assert(B.find_site(view,m,T.C.navy_yard) == 480)
assert(checks < 5 * #workers and routes == 2)
-- An unconnected origin compares unequal even to itself. It cannot
-- stand in for a worker with a real route through the footprint.
land[510] = nil
function R.travel_clear(_, w) return w.id == 20 end
R.begin_step(view)
assert(B.find_site(view,m,T.C.navy_yard) == 480)

do
    local used, place = ai.used, ai.can_place
    -- A crowded coast can reject all 128 sites before reaching the
    -- builder check. The scan must still respect the turn budget.
    local denied = 0
    ai.can_place = function() denied = denied + 1 return false end
    ai.used = function() return denied < 3 and 0 or 1700000, 2000000 end
    R.begin_step(view)
    assert(B.find_site(view,m,T.C.navy_yard) == nil)
    assert(denied == 8, "do not scan every unusable tile on a busy turn")
    ai.used, ai.can_place = used, place
end

-- On a Modern deathmatch island, a legal shallow site can trap
-- a large ship. Score only charted water and keep all ordinary
-- reach, safety and turn limits in force.
view.era = require("lib.era").atomic_modern
workers = {{id=20, x=1, y=10, action="idle"}}
sites, shore = {{10,20},{20,20},{30,20}}, {[10]=1,[20]=1,[30]=1}
ai.tile = function(x)
    if x >= 39 then return {} end
    if x < 9 then return {sea=0,terrain=1} end
    return {sea=1, terrain=x < 18 and 10 or 1}
end
assert(B.water_room(10,20)==16 and B.water_room(20,20)==32)
assert(B.water_room(40,20)==0 and B.water_room(1,20)==0)
local function yard(island, deathmatch)
    R.begin_step(view)
    return B.find_site(view, {t={epoch_count=1, island=island, deathmatch=deathmatch}}, T.C.navy_yard)
end
assert(yard(true,true)==20, "use the nearest open yard")
assert(yard(false,true)==10 and yard(true,false)==10, "leave ordinary coasts alone")
local can_place = ai.can_place
ai.can_place = function(_,x) return x==10 end
assert(yard(true,true)==10, "retain a constrained yard when nothing else fits")
ai.can_place = can_place
ai.used = function() return 1560001, 2000000 end
assert(yard(true,true)==10, "keep the best site so far when the search runs out of time")
ai.used = nil

print("Classic shore builder choice ok")
