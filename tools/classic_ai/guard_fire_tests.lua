-- Run with Lua in the repository root. Exercise the full group step
-- including the fallback move after mixed orders.
package.path = "data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local musket, rider = "inf08_musketeer", "cav07_carabineers_gun"
local foot, enemy = "inf08_halberdier", "inf09_grenadier"
local view = {time=1000, town_x=47, town_y=51, claim_range=25}
local units, mem, g, orders, blocked
local function add(id, name, player, x, range, category)
    local u = {id=id, type=name, player=player, x=x, y=51, category=category or "soldier",
        range=range, attack=44, hp=325, hp_max=325, armed=true, built=true, action="idle"}
    units[id] = u
    return u
end
local function select_units(q, player)
    local ids = {}
    for id, u in pairs(units) do
        local p = q.near
        if u.player == player and (not q.category or u.category == q.category) and (not q.armed or u.armed)
                and (not q.built or u.built) and (not p or (u.x-p[1])^2+(u.y-p[2])^2 <= p[3]^2) then
            ids[#ids+1] = id
        end
    end
    table.sort(ids)
    return ids
end
ai = {
    unit=function(id) return units[id] end,
    me=function() return 3 end,
    time=function() return view.time end,
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1] = k end
        table.sort(keys)
        return keys
    end,
    seen=function(q) assert(q.enemy) return select_units(q, 1) end,
    units=function(q) return select_units(q, 3) end,
    get=function(ids) assert(#ids == 0) return {} end,
    memory=function() return {} end,
    reach=function(_, _, x) return x ~= blocked end,
    can_hurt=function(_, t) return t ~= "immune" end,
    attack=function(ids, target)
        for _, id in ipairs(ids) do
            assert(not orders[id], "attack overwrote another order")
            orders[id] = target
        end
        return "ok", nil, #ids
    end,
    move=function(ids, x, y, opts)
        assert(opts.forced and y == 51)
        for _, id in ipairs(ids) do
            assert(not orders[id], "walk overwrote an attack")
            orders[id] = -x
        end
        return "ok", nil, #ids
    end,
}
local function start(role, count)
    units, mem, G.committed, blocked = {}, {}, {}, nil
    g = G.create(mem, {task="defend", role=role or "pool", x=47, y=51, radius=25})
    g.units, g.state = {1, 2}, "arrived"
    add(1, musket, 3, 47, 500)
    add(2, rider, 3, 47, 400)
    add(10, "b_guard_tower_imperial", 3, 55, 600, "building")
    for id=101,100+(count or 8) do add(id, enemy, 1, 66, 600).y = 51 + (id-101)%4 end
end
local function step(classic)
    orders = {}
    G.step(view, mem, nil, classic ~= false)
end

-- The post sees a line nineteen tiles away. A fresh pair rallies
-- behind the tower. Neither a live walk nor an idle post needs a retry.
start()
step()
assert(orders[1] == -55 and orders[2] == -55 and not next(g.aims))
units[1].action, units[1].tx, units[1].ty = "move", 55, 51
units[2].x = 55
step()
assert(not next(orders))
-- Two other soldiers arriving at the front change the local odds.
add(3, foot, 3, 63, 100)
add(4, foot, 3, 63, 100)
step()
assert(orders[1] > 0 and orders[2] > 0)

-- A reserve can include stragglers half a map away. They count when
-- they arrive, not when the army adds their IDs to the same roster.
start()
add(3, musket, 3, 16, 500)
add(4, foot, 3, 19, 100)
g.units = {1, 2, 3, 4}
step()
for id=1,4 do assert(orders[id] == -55, "distant members released the pair early") end
for id=1,4 do units[id].x = 55 end
step()
for id=1,4 do assert(orders[id] > 0, "a formed reserve should engage") end

-- Don't count our own member twice. He takes a shot now, while a
-- colleague under an old attack order returns to safety.
start("army", 6)
units[1].x = 61
units[1].action, units[1].target, g.aims[1] = "attack", 104, 104
units[2].action, units[2].target, g.aims[2] = "attack", 104, 104
step()
assert(orders[1] == 101 and g.aims[1] == 101 and orders[2] == -55 and not g.aims[2])
-- The simulator has already selected a different enemy in reach.
units[1].x, units[1].target = 62, 102
units[2].action, units[2].x = "idle", 55
step()
assert(not next(orders) and g.aims[1] == 102)
-- A mounted shooter's actual range and sub-tile distance matter.
units[1].x, units[1].action = 55, "idle"
units[2].x, units[2].px = 62, 6200
units[101].px, units[105].px = 6601, 6600
g.aims[2] = 104
step()
assert(orders[2] == 105)
-- Militia retain their separate orders. A soldier already in the
-- enemy's range can close, and a longer gun can start the approach.
start()
G.committed[2] = true
units[1].x = 60
step()
assert(orders[1] > 0 and not orders[2])
units[1].x, units[1].range = 47, 800
g.aims = {}
step()
assert(orders[1] > 0 and not orders[2])

-- An exposed, disconnected or unfinished tower offers no shelter.
for _, change in ipairs({
    function() units[10].x = 57 end,
    function() blocked = 55 end,
    function() units[10].built = false end,
}) do
    start()
    units[1].x = 55
    change()
    step()
    assert(orders[1] == -47 and not orders[2])
end

-- Don't link dispersed enemies, ignore a small raid, or abandon
-- close defense when the line reaches the town. Other scripts,
-- outposts, naval groups and offensive missions keep their orders.
for _, change in ipairs({
    function() for i=105,108 do units[i].x = 30 end end,
    function() for i=106,108 do units[i] = nil end end,
    function() units[101].x = 59 end,
    function() g.role = "other"; units[1].x, units[2].x = 48, 48 end,
    function() g.x = 64 end,
    function() g.sea = true; units[1].x, units[2].x = 48, 48 end,
    function() g.task = "attack"; units[1].x, units[2].x = 56, 56 end,
}) do
    start()
    change()
    step()
    assert(orders[1] > 0 and orders[2] > 0)
end
start()
units[1].x, units[2].x = 48, 48
step(false)
assert(orders[1] > 0 and orders[2] > 0)
-- A reinforcement can see an enemy both around its centroid and
-- around the post. Do not chase it under a known tower. The shooter
-- within five tiles can fire while the other soldier holds position.
local stopped = {}
ai.stop = function(ids) for _, id in ipairs(ids) do stopped[id] = true end end
start("army", 0)
g.mission = 3
local tower = add(12, "b_guard_tower_imperial", 1, 72, 600, "building")
local lure = add(101, enemy, 1, 67, 300)
units[1].x = 62
step()
assert(orders[1] == lure.id and not orders[2])
for _, id in ipairs({1, 2}) do
    units[id].action, units[id].target, g.aims[id] = "attack", lure.id, lure.id
end
step()
assert(not stopped[1] and stopped[2] and not next(orders))
-- A retreating target leaves range. The first soldier should stop
-- chasing and the second belongs to an independent militia order.
lure.x = 68
units[1].x, stopped = 47, {}
g.aims[2], G.committed[2] = lure.id, true
step()
assert(stopped[1] and not stopped[2] and not next(orders))
-- The same danger survives loss of sight of the building.
units[12] = nil
ai.memory = function() return {tower} end
ai.class = function(name) assert(name == tower.type) return tower end
step()
assert(not next(orders))
-- A guard still answers a threat inside the town core.
lure.x, tower.x = 63, 70
G.committed[2] = nil
step()
assert(orders[1] == lure.id and orders[2] == lure.id)
ai.memory = function() return {} end

-- A Stone guard has followed a lure beyond its post. The tower
-- protects the lure but leaves the post safe. Send the guard one
-- leg home without taking a soldier from a militia order.
local function pursuit()
    start("army", 0)
    units[1].x, units[2].x = 68, 68
    g.state = "fighting"
    add(12, "b_guard_tower_imperial", 1, 76, 600, "building")
    add(101, enemy, 1, 71, 300)
    g.aims[1] = 101
end
pursuit()
step(false)
assert(orders[1] == 101 and orders[2] == 101)
view.stone_guard = true
pursuit()
G.committed[2] = true
step(false)
assert(orders[1] == -(68 - G.LEG) and not orders[2] and g.state == "moving")
assert(not next(g.aims))
step(false)
assert(not next(orders), "keep the first move while it is in progress")
-- No recall when the post itself needs defense.
pursuit()
units[101].x = 74
add(102, enemy, 1, 48, 300)
step(false)
assert(orders[1] == 102 or orders[2] == 102)
-- At home both defenders keep their ordinary target choices.
pursuit()
units[1].x, units[2].x, units[101].x, units[12].x = 61, 61, 66, 72
step(false)
assert(orders[1] == 101 and orders[2] == 101)
-- A forward post has its own protection radius. The group is
-- exactly one move from that post and farther from the town.
pursuit()
g.x = 68 - G.LEG
step(false)
assert(orders[1] == 101 and orders[2] == 101)
-- A town defender in the pool follows the same recall. An attack
-- group keeps its own target selection under the same conditions.
pursuit()
g.role = "pool"
step(false)
assert(orders[1] == -(68 - G.LEG) and orders[2] == orders[1])
pursuit()
g.task = "attack"
step(false)
assert(orders[1] == 101 and orders[2] == 101)
view.stone_guard = nil

-- A guard returning to its post after a fight must be reviewable.
-- It should get one walking order, even on a long or blocked trip.
start("army", 0)
g.state = "fighting"
units[1].x, units[2].x = 59, 59
local walks = 0
ai.move = function(ids, x, y, opts)
    assert(#ids == 2 and not opts.forced and x == 47 and y == 51)
    walks = walks + 1
end
step()
assert(g.state == "moving" and walks == 1)
view.time = view.time + 1000
step()
assert(g.state == "moving" and walks == 1, "keep the current waypoint")
units[1].x, units[2].x = 47, 47
step()
assert(g.state == "arrived")
print("Classic home guard fire checks passed")
