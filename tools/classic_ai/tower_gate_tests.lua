-- Exercise both paths that can place a guard tower at a gate.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local B = dofile(arg[1] or "data/ai/classic_lua/build.lua")
package.loaded["classic_lua.build"] = B
local P = require("classic_lua.purchasing")

local function start_request(...)
    for i = 1, math.huge do
        local key, value = debug.getupvalue(P.construct, i)
        assert(key, "no building request handler")
        if key == "start_building" then return value(...) end
    end
end

local view, memory, records, towers, placements, class, danger, enemy, blocked
local function piece(kind, x, y)
    local id = #records+1
    records[id] = {id=id, x=x, y=y, type="b_"..kind.."_bronze", built=true}
    if kind == "guard_tower" then towers[#towers+1] = id end
    return records[id]
end
local function reset(dx, dy)
    view = {era=ERA.bronze, time=4000, town_x=20, town_y=28, enemies={{town_x=20, town_y=2}}}
    memory = {walls={gate_x=20}, t={epoch_count=ERA.space+1}, rm={centres={}}}
    R.begin_step(view)
    records, towers, placements = {}, {}, {}
    class, danger, enemy, blocked = T.tower_class(view.era), false, false, false
    piece("gate", 20, 20)
    piece("wall", 20+2*dx, 20+2*dy)
    piece("wall", 20-2*dx, 20-2*dy)
end
local function order(extra)
    local request = {class=class, x=0, y=0}
    for k, v in pairs(extra or {}) do request[k] = v end
    assert(start_request(view, memory, request))
    assert(#placements == 1)
    return placements[1].x, placements[1].y
end

local function ids()
    local all = {}
    for i = 1, #records do all[i] = i end
    return all
end
ai = {
    units=function(q)
        if q.type then return towers end
        assert(q.category == "building" and q.built)
        return ids()
    end,
    class=function() return {base_range=500,range=600} end,
    seen=function(q)
        assert(q.armed and q.enemy)
        return danger and {101} or {}
    end,
    memory=function(q)
        assert(q.armed and q.buildings)
        return enemy and {102} or {}
    end,
    reach=function() return not blocked end,
    find_site=function(name, x, y, opts)
        assert(name == class and opts.max == 0 and opts.margin)
        return x, y
    end,
    build=function(workers, name, x, y)
        assert(#workers == 1 and workers[1] == 90 and name == class)
        placements[#placements+1] = {x=x,y=y}
        return "ok"
    end,
    keys=function(t)
        local a = {}
        for k in pairs(t) do a[#a+1] = k end
        return a
    end,
}
R.unit = function(id) return records[id] end
R.class_of = ai.class
R.touch = function() end
B.available_citizens = function() return {{id=90}} end
B.find_builder = function() return {id=90} end
local site = B.find_site
B.find_site = function() return 6, 7 end

-- Flipping the home side flips the normal, including diagonals.
for _, dir in ipairs({{1,0}, {0,1}, {1,1}, {1,-1}}) do
    for _, flip in ipairs({1,-1}) do
        local dx, dy = dir[1], dir[2]
        reset(dx, dy)
        local a, b = -dy*flip, dx*flip
        view.town_x, view.town_y = 20-9*a, 20-9*b
        view.enemies[1] = {town_x=20+16*a, town_y=20+16*b}
        local x, y = order()
        local u, v = x-20, y-20
        assert(u*a + v*b > 0 and u*dx + v*dy ~= 0 and u*u+v*v <= 25)
    end
end

-- A named crew, an explicit site, a protected approach and an ambiguous
-- wall all keep the ordinary placement decision.
for _, change in ipairs({
    function() return {guard=888} end,
    function() view.enemies = {} end,
    function() view.enemies[1].town_y = -1 end,
    function() view.town_x = -1 end,
    function() view.enemies[1].town_y = 36 end,
    function() view.town_y = 20 end,
    function() view.town_y = 51 end,
    function() records[3] = nil end,
    function() piece("wall",20,18) piece("wall",20,22) end,
    function() piece("guard_tower",21,24) end,
    function() memory.walls = nil end,
    function() danger = true end,
    function() enemy = true end,
    function() blocked = true end,
    function() memory.t.deathmatch = true end,
    function() memory.t.island = true end,
    function() memory.t.planets = true end,
    function() view.era = ERA.stone class = T.tower_class(view.era) end,
    function() class = T.C.priest_tower end,
}) do
    reset(1,0)
    local x, y = order(change())
    assert(x == 6 and y == 7)
end
-- Skip a previously stalled front site and try the other side of the road.
reset(1,0)
B.state(memory).stalls = {{class=class, n=2, x=22, y=17, t=view.time}}
local x, y = order()
assert(x == 18 and y == 17)

reset(1,0)
x, y = order({x=32,y=33})
assert(x == 32 and y == 33)

-- The fallback gate search should preserve an outside site it already
-- found, and move an inside one to the exposed side.
reset(1,0)
R.find_site = function() return 23, 17 end
x, y = site(view, memory, class)
assert(x == 23 and y == 17)
R.find_site = function() return 23, 23 end
x, y = site(view, memory, class)
assert(x ~= 20 and y < 20)
-- On a long shore the placement pass can try hundreds of tiles.
-- Query the class once per step and see new towers on the next.
reset(1,0)
local read, count = ai.units, 0
ai.units = function(q)
    if q.type then
        assert(q.type == class)
        count = count + 1
    end
    return read(q)
end
piece("guard_tower", 20, 24)
for i = 1, 200 do
    assert(B.tower_near(view, 20, 20, 16))
    assert(not B.tower_near(view, 20, 20, 15))
end
assert(count == 1)
view.time = view.time + 1000
towers = {}
R.begin_step(view)
assert(not B.tower_near(view, 20, 20, 16))
assert(count == 2)
print("Gate approach checks passed")
