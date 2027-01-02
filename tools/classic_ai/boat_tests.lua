-- From the repository root, exercise the real damage event and boat assignment paths.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local T = require("classic_lua.tune")
local militia = require("classic_lua.militia")
local econ = require("classic_lua.econ")

local assign
for i = 1, math.huge do
    local name, value = debug.getupvalue(econ.update, i)
    assert(name, "missing economy assignment pass")
    if name == "assign_gatherers" then assign = value; break end
end

local boat, ship, tower, units, orders, sent, memory, water, ready, can_hurt, used, status
local function reset()
    boat = {id=1, category="boat", player=2, held="lua", x=20, y=5, speed=70, action="move"}
    ship = {id=2, category="ship", player=3, type="frigate", x=23, y=5, range=500}
    tower = {id=3, category="building", player=2, x=10, y=4, range=600, attack=5}
    units, orders, sent = {[1]=boat,[2]=ship,[3]=tower}, {}, {}
    ready, can_hurt, used, status = {3}, true, 0, "ok"
    water = function(x, y) return y >= 5 and 1 or 0 end
    memory = {cp={epoch=4,era=ERA.stone}, me=2, allies={}, t={personality={naval_flee=true}}}
    R.begin_step{time=0}
end
ai = {
    seen = function(q)
        assert(q.enemy and q.armed and q.category == "ship")
        return {}
    end,
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids + 1] = id end
        table.sort(ids)
        return ids
    end,
    unit = function(id) return units[id] end,
    units = function(q)
        if q.type then
            assert(q.type == T.tower_class(memory.cp.era) and q.built)
            assert(q.near[1] == boat.x and q.near[2] == boat.y and q.near[3] == 30)
            return ready
        end
        return {1}
    end,
    used = function() return used, 1000 end,
    can_hurt = function(class, enemy)
        assert(class == T.tower_class(memory.cp.era) and enemy == ship.type)
        return can_hurt
    end,
    tile = function(x,y) return {sea=water(x,y)} end,
    move = function(ids, x, y, opts)
        assert(#ids == 1 and ids[1] == boat.id and opts.forced)
        orders[#orders + 1] = {x=x,y=y}
        return status
    end,
    get = function(ids, fields)
        local cols = {}
        for _, field in ipairs(fields) do
            cols[field] = {}
            for i, id in ipairs(ids) do cols[field][i] = units[id][field] end
        end
        return cols
    end,
}
R.refresh_lists = function(m)
    local ids = units[1] and {1} or {}
    if units[5] then ids[#ids + 1] = 5 end
    R.state(m).lists.idle = ids
    return ids
end
local select_fish = R.find_fish
R.nearest_dock = function(b) return {id=9} end
R.find_fish = function(m, dock) return {id=10} end
R.send_to_gather = function(m, id, target)
    assert(units[id].category == "boat" and target.id == 10)
    sent[#sent + 1] = id
end

local function hit(t)
    militia.on_events(memory, {{kind="attacked", unit=1, attacker=2}}, t or 1000)
end
local function step(t)
    assign({time=t, era=memory.cp.era}, memory)
end

reset()
hit()
assert(#orders == 1 and memory.boat_escape[1].tower == 3)
local move = orders[1]
assert(water(move.x,move.y) == 1 and R.d2(move.x,move.y,tower.x,tower.y) <= 36)
assert(move.x < boat.x and #memory.rm.danger == 1)
hit(6000)
step(11000)
assert(#orders == 1 and #sent == 0, "do not interrupt a boat already retreating")
boat.x, boat.y = move.x, move.y
step(21000)
assert(not memory.boat_escape and #sent == 1, "resume fishing under cover")

reset()
units[5] = {id=5, category="boat", player=2, held="lua", x=20, y=6, action="idle"}
hit()
step(11000)
assert(#orders == 1 and #sent == 1 and sent[1] == 5, "keep the other fishing boat working")
assert(memory.boat_escape[1] and not memory.boat_escape[5])

reset()
hit()
step(45999)
assert(memory.boat_escape and #sent == 0)
step(46000)
assert(not memory.boat_escape and #sent == 1, "release a stalled boat")
for _,id in ipairs({1,3}) do
    reset()
    hit()
    units[id] = nil
    step(11000)
    assert(not memory.boat_escape and #sent == (id == 3 and 1 or 0))
end

reset()
hit()
tower.player = 3
step(11000)
assert(not memory.boat_escape and #sent == 1, "a captured tower offers no shelter")

reset()
status = "busy"
hit()
assert(not memory.boat_escape and #orders == 1)
status = "ok"
hit(4999)
assert(#orders == 1)
hit(5000)
assert(memory.boat_escape and #orders == 2, "retry on the next naval response")
reset()
units[4] = {id=4, x=10, y=4, range=600, attack=5}
ready = {4, 3}
hit()
assert(memory.boat_escape[1].tower == 3, "stable choice for equidistant towers")

local function stays(reason, change)
    reset()
    change()
    hit()
    assert(not memory.boat_escape and #orders == 0, reason)
end
stays("prehistory", function() memory.cp.era = ERA.prehistoric end)
stays("disabled", function() memory.t.personality.naval_flee = false end)
for _, map in ipairs({"island","planets","deathmatch"}) do
    reset()
    memory.t[map] = true
    hit()
    assert(#orders == 1, "a fishing boat can still reach a tower on " .. map)
end
stays("ally", function() memory.allies[ship.player] = true end)
stays("neutral", function() ship.player = 0 end)
stays("attacker out of sight", function() units[2] = nil end)
stays("no finished tower", function() ready = {} end)
stays("not our boat", function() boat.player = 4 end)
stays("not a warship", function() ship.category = "boat" end)
stays("not held", function() boat.held = nil end)
stays("inside", function() boat.inside = 12 end)
stays("no finished tower", function() ready = {} end)
stays("no damage", function() can_hurt = false end)
stays("inactive tower", function() tower.attack = 0 end)
stays("equal range", function() tower.range = ship.range end)
stays("enemy outranges tower", function() tower.range = ship.range - 100 end)
stays("too far", function() boat.speed = 10 end)
stays("budget", function() used = 351 end)
stays("different sea", function() water = function(x,y) return x < 16 and 2 or 1 end end)
stays("cape across route", function() water = function(x,y) return x == 16 and 0 or 1 end end)
stays("unsafe firing line", function()
    -- Only the edge facing the attacker has water. The ship could
    -- stop outside the guard tower's range and keep shooting.
    water = function(x,y) return x >= 13 and 1 or 0 end
end)

-- A fishing boat in game 8 repeatedly went idle beside good fish
-- while being sent to a school on the far side of the coast.
R.find_fish = select_fish
R.nearest_dock = function() return {id=9,x=34,y=54} end
local ships, capacity
function ai.class() return {category="ship"} end
function ai.memory() return ships end
function ai.gatherers() return {[11]=capacity} end
function R.send_to_gather(m, id, fish)
    assert(id == boat.id)
    sent[#sent + 1] = fish.id
    return status == "ok"
end
local function check_boat(change, expected)
    reset()
    ships, capacity = {}, 0
    boat.action, boat.x, boat.y = "idle", 57, 36
    units[10] = {id=10,x=59,y=54,amount=234}
    units[11] = {id=11,x=60,y=40,amount=450}
    memory.spears, memory.t.behavior = {}, {mining_limit=6}
    R.state(memory).fish = {11,10}
    local function employ(t)
        R.begin_step{time=t}
        step(t)
    end
    change("first")
    employ(10000)
    assert(#sent == 1 and sent[1] == 10)
    change("again")
    employ(20000)
    assert(sent[2] == expected, "check closer fish after a failed assignment")
    if expected == nil then
        memory.spears.launch = nil
        employ(30000)
        assert(sent[2] == 10, "a trip interrupted by the launch expired")
    end
end
check_boat(function() end, 11)
check_boat(function(when) if when == "again" then units[10].amount = 214 end end, 10)
check_boat(function() boat.action = "move" end, 10)
check_boat(function() status = "refused" end, 10)
check_boat(function() ships = {{type="frigate",x=59,y=39}} end, 10)
check_boat(function() capacity = 6 end, 10)
check_boat(function() water = function(x) return x == 60 and 2 or 1 end end, 10)
check_boat(function() boat.y = 51 end, 10)
check_boat(function(when)
    if when == "again" then memory.spears.launch = {boat=boat.id,resume=25000} end
end, nil)
-- The internal gather goal is authoritative even though the unit
-- columns can say "move" with no target. A competing free slot at
-- the dock should not turn an approaching boat around.
local function sail()
    reset()
    ships, capacity = {}, 0
    boat.action, boat.x, boat.y = "idle", 57, 36
    units[10] = {id=10,x=59,y=54,amount=234}
    units[11] = {id=11,x=60,y=40,amount=450}
    memory.spears, memory.t.behavior = {}, {mining_limit=6}
    R.state(memory).fish = {11,10}
    ai.gatherers = function() return {[10]=6}, {} end
    step(10000)
    assert(sent[1] == 11)
    boat.action, boat.y = "move", 38
    ai.gatherers = function() return {[11]=6}, {[1]=11} end
end
local function update()
    R.begin_step{time=20000}
    step(20000)
end
sail()
update()
assert(#sent == 1 and R.gatherers(11) == 6, "leave an approaching boat in its reserved place")
assert(memory.rm.fishing_orders[1].y == 38, "measure the next leg from here")
R.begin_step{time=30000}
step(30000)
assert(sent[2] == 10, "a boat that stopped closing is eligible again")
for _,change in ipairs({
    function() ai.gatherers = function() return {} end end,
    function() ai.gatherers = function() return {[10]=1}, {[1]=10} end end,
    function() units[11].amount = 0 end,
    function() units[11] = nil end,
    function() boat.y = 34 end,
    function() ships = {{type="frigate",x=60,y=39}} end,
    function() water = function(x) return x == 60 and 2 or 1 end end,
    function() memory.rm.fishing_orders[1].x = nil end,
}) do
    sail()
    change()
    update()
    assert(sent[2] == 10, "a stale or unsafe approach must release the boat")
end
-- A dock on one side of a defensive line can see intact fish on
-- the other. Check the outbound and repeated legs separately.
local gun = {type="coast_gun", id=23, building=true, x=47, y=54}
local stopped, fires, looks
function ai.class(name)
    if name=="coast_gun" then return {category="building",attack=30,range=500} end
    return {category="ship"}
end
function ai.can_hurt(name, target)
    assert(name == gun.type and target == boat.type)
    looks = looks + 1
    return fires
end
function ai.memory(q)
    assert(q.enemy and q.armed)
    return ships
end
function ai.stop(ids)
    assert(#ids == 1 and ids[1] == boat.id)
    stopped = stopped + 1
    return status
end
function ai.explore() error("do not explore through known fire") end
local function fishery()
    reset()
    stopped, fires, looks = 0, true, 0
    ships = {gun}
    boat.type, boat.x, boat.y = "s04_fishing_boat_bronze", 57, 36
    boat.action = "idle"
    units[10] = {id=10,x=59,y=54,amount=234}
    units[11] = {id=11,x=60,y=40,amount=450}
    memory.spears, memory.t.behavior = {}, {mining_limit=6}
    R.state(memory).fish = {10}
    ai.gatherers = function() return {}, {} end
    R.begin_step{time=10000}
end
fishery()
step(10000)
assert(#sent == 0 and looks == 1, "a clear first leg still crosses fire on the return")
ships = {}
update()
assert(sent[1] == 10, "reopen the job when the gun is gone")
fishery()
fires = false
step(10000)
assert(sent[1] == 10, "ignore buildings that cannot hit a boat")
fishery()
gun.x, gun.y = 58, 45
step(10000)
assert(#sent == 0, "the boat will cross fire before it reaches the fish")
fishery()
gun.x, gun.y = 64, 40
R.state(memory).fish = {10,11}
boat.action, boat.target, boat.gathers = "gather", 11, "food"
units[10].x = 32
ai.gatherers = function() return {[11]=1},{[1]=11} end
step(10000)
assert(#sent == 1 and sent[1] == 10 and #orders == 0, "redirect the working crew to safe fish")
fishery()
gun.x, gun.y = 58, 45
boat.action = "move"
ai.gatherers = function() return {[10]=1},{[1]=10} end
step(10000)
assert(stopped == 1 and R.gatherers(10) == 0, "stop short and release the threatened job")
fishery()
status = "refused"
boat.action = "move"
step(10000)
assert(stopped == 0, "do not interrupt an unrelated move")
ai.gatherers = function() return {[10]=1},{[1]=10} end
update()
assert(stopped == 1 and R.gatherers(10) == 1, "failed stops cannot release a place")
fishery()
gun.x, gun.y = 60, 49
boat.x, boat.y, boat.action = 58, 49, "move"
ai.gatherers = function() return {[10]=1},{[1]=10} end
function ai.tile(x,y)
    if y == 49 and x >= 55 then return {sea=1, continent=2} end
    return {sea=0, continent=2}
end
step(10000)
assert(#orders == 1 and orders[1].x == 55 and orders[1].y == 49, "pull clear through shallows")
fishery()
boat.x, boat.y, boat.action = 58, 49, "idle"
ai.gatherers = function() return {}, {} end
step(10000)
assert(#orders == 1 and orders[1].x == 55 and #sent == 0, "escape before the next job")
fishery()
ships = {{id=30,type="coast_gun",building=true,x=59,y=60}, gun}
boat.x, boat.y, boat.action = 58, 49, "move"
ai.gatherers = function() return {[10]=1},{[1]=10} end
step(10000)
assert(#orders == 1 and orders[1].x == 55 and stopped == 0, "clear immediate fire ahead of a distant gun")
fishery()
function ai.tile() return {sea=1, continent=2} end
ships = {gun, {id=30,type="coast_gun",building=true,x=52,y=43}}
boat.x, boat.y, boat.action = 58, 49, "idle"
R.nearest_dock = function() return nil end
step(10000)
assert(#orders == 1 and orders[1].y > boat.y, "even after losing the dock, do not flee into a second gun")
-- A sighting can break a gathering route. Recheck as soon as the
-- ship is gone. The normal new-job buffer still uses old sightings.
fishery()
local contact, queries = true, 0
ships = {}
function ai.seen(q)
    assert(q.enemy and q.armed and q.category == "ship")
    queries = queries + 1
    return contact and {2} or {}
end
function ai.can_hurt(attacker, target)
    assert(attacker == ship.type and target == boat.type)
    return fires
end
ship.x, ship.y = 58, 45
boat.action = "move"
ai.gatherers = function() return {[10]=1}, {[1]=10} end
local crossing = assert(R.fishing_threat(boat))
assert(crossing.id == 2 and R.fishing_threat(boat) == crossing and queries == 1)
contact = false
R.begin_step{time=20000}
assert(not R.fishing_threat(boat))
contact, fires = true, false
R.begin_step{time=30000}
assert(not R.fishing_threat(boat))
ai.gatherers = function() return {}, {} end
boat.action, ship.x, ship.y, fires = "explore", boat.x+6, boat.y, true
R.begin_step{time=40000}
assert(R.fishing_threat(boat).id == 2)
ship.x = boat.x+7
R.begin_step{time=50000}
assert(not R.fishing_threat(boat))

-- A route checked before a hull exists still needs to match the
-- hull's vulnerability and a free place at a local school.
local pier = {id=90, x=57, y=36}
ships, contact = {}, false
local load = 0
ai.gatherers = function() return {[10]=load}, {} end
local function job(scout)
    R.begin_step{time=50500}
    return R.fishing_job(memory, pier, boat.type, scout)
end
assert(job())
load = 6
assert(not job())
load = 5
assert(job())
units[10].amount = 0
assert(not job())
assert(job(true), "a scout can leave safe waters to find schools")
units[10].amount, units[10].x = 200, 105
assert(not job())
units[10].x = 59
function ai.tile(x, y) return {sea=y > 50 and 2 or 1} end
assert(not job())
function ai.tile() return {sea=1} end
ship.x, ship.y, contact = 58, 45, true
assert(not job())
assert(job(true), "the route is blocked but the dock is clear")
ship.x, ship.y = 58, 40
assert(not job(true), "a blockaded dock cannot launch even the first replacement")
contact = false
ships = {ship}
assert(not job(true), "a remembered fleet at the dock also blocks a scout")
ships = {}
assert(job())

-- A failed explorer order must not occupy the only place. On the
-- same step the activity snapshot can still show an accepted boat idle.
local scouts, rm = {}, {}
local other = {id=40, x=boat.x+3, y=boat.y, action="idle"}
local second = {id=41, x=boat.x+9, y=boat.y, action="idle"}
units[40], units[41], boat.action = other, second, "idle"
function ai.explore(ids)
    scouts[#scouts+1] = ids[1]
    return #scouts == 1 and "refused" or "ok"
end
function ai.tile(x) return {sea = x == second.x and 2 or 1} end
R.begin_step{time=60000}
R.look_for_fish(rm, boat)
R.look_for_fish(rm, other)
R.look_for_fish(rm, boat)
R.look_for_fish(rm, second)
assert(#scouts == 3 and scouts[2] == other.id and scouts[3] == second.id)
other.action = "explore"
R.begin_step{time=70000}
R.look_for_fish(rm, boat)
assert(#scouts == 3)
other.action = "gather"
R.begin_step{time=80000}
R.look_for_fish(rm, boat)
assert(#scouts == 4 and scouts[4] == boat.id)
print("Classic boat withdrawal and fishing checks passed")
