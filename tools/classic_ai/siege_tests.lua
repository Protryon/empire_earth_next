-- Classic's siege orders use the same group and event tables as a running game.
package.path = "data/ai/?.lua;" .. package.path
local G = require("lib.groups")
local S = require("classic_lua.siege")
local A = require("classic_lua.army")

local view, g, mem, army, actors, seen, orders, fog, covered
local function visible(q)
    if q.category and q.category ~= "building" then return {} end
    return seen
end
local function record(command, ids, target, y, forced)
    for _, id in ipairs(ids) do
        assert(not orders[id], "double order for " .. id)
        orders[id] = {command=command, target=target, y=y, forced=forced}
    end
    return "ok"
end
ai = {
    me=function() return 1 end,
    time=function() return view.time end,
    unit=function(id) return actors[id] end,
    get=function(ids) assert(#ids == 0); return {} end,
    seen=visible,
    class=function() return {range=600, attack=35} end,
    memory=function()
        return covered and {{x=17, y=10, type="b_guard_tower_middle"}} or {}
    end,
    tile=function() return {visible=not fog, explored=true} end,
    reach=function() return true end,
    can_hurt=function(attacker) return attacker ~= "inf02_sampson" end,
    attack=function(ids, target) return record("attack", ids, target) end,
    move=function(ids, x, y, opt) return record("move", ids, x, y, opt.forced) end,
    keys=function(t)
        local keys = {}
        for k in pairs(t) do keys[#keys+1] = k end
        table.sort(keys)
        return keys
    end,
}

local function enemy(id, x, category, kind, range)
    local u = {id=id, player=2, x=x, y=10, category=category, type=kind, hp=300,
               armed=range>0, range=range, attack=range>0 and 8 or 0}
    actors[id] = u
    seen[#seen+1] = id
    return u
end
local function tower(id, x)
    return enemy(id, x, "building", "b_guard_tower_bronze", 600)
end
local function next_step(dt)
    view = {time=(view and view.time or 100000)+dt, town_x=2, town_y=10}
    orders, G.committed = {}, {}
end
local function reset()
    view, fog, covered = nil, false, false
    next_step(0)
    actors, seen, army = {}, {}, {}
    for i = 1, 6 do
        local gun = i == 1
        army[i] = {id=i, x=gun and 10 or 15, y=10, hp=140, range=gun and 800 or 100,
                   player=1, attack=18, category="soldier", armed=true,
                   type=gun and "gun_siege04_catapult" or "inf02_spearman"}
        actors[i] = army[i]
    end
    g = {id=1, units={1,2,3,4,5,6}, task="attack", target=2, x=30, y=10, cx=14, cy=10,
         home_x=2, home_y=10, strength=15120, aims={}, way_t=0}
    mem = {groups={[1]=g}}
end

-- The hit on an escort takes priority over a closer tower. A militia
-- commitment is untouched. An armed worker does not cancel the volley.
reset()
tower(20, 17)
tower(21, 18)
enemy(23, 13, "citizen", "citizen", 200)
G.committed[4] = true
A.on_events(view, {me=1}, {{kind="attacked", unit=3, attacker=21, damage=40}})
assert(view.guard_hits[3] == 21)
G.step(view, mem, nil, true, S)
assert(g.state == "fighting" and orders[1].command == "attack" and orders[1].target == 21)
assert(orders[4] == nil)
for _, id in ipairs({2,3,5,6}) do
    assert(orders[id].forced and orders[id].command == "move" and orders[id].target < 10)
end
assert(S.raid_goal(g, view.time) == g.line)
assert(not S.raid_goal(g, view.time+3000))
next_step(1000)
army[1].action, army[1].target = "attack", 21
army[2].x, army[2].action = 8, "attack"
assert(S.battery(g, army, view) == "hold")
assert(not orders[1] and orders[2].forced)
g.x = 42
assert(not S.raid_goal(g, view.time))
next_step(1000)
assert(not S.battery(g, army, view) and not next(orders))

-- A stray hit does not make a gun pace. At half health under
-- sustained tower fire it moves away once, then resumes its shot.
reset()
local gun = army[1]
local guard = tower(20, 17)
gun.px, gun.py, gun.hp_max = 1050, 1050, 140
guard.px, guard.py = 1750, 1050
local function struck(hp, elapsed)
    next_step(elapsed)
    gun.hp = hp
    view.guard_hits = {[gun.id]=guard.id}
    assert(S.battery(g, army, view) == "hold")
end
struck(120, 1000)
assert(orders[1].command == "attack")
gun.action, gun.target = "attack", guard.id
struck(90, 3000)
assert(not orders[1])
struck(70, 10000)
assert(not orders[1])
struck(65, 4000)
assert(orders[1].forced and orders[1].target < gun.x)
gun.action, gun.tx, gun.ty = "move", orders[1].target, orders[1].y
struck(60, 3000)
assert(not orders[1])
gun.x, gun.action, gun.tx = gun.tx, "idle", nil
struck(55, 3000)
assert(orders[1].command == "attack" and orders[1].target == guard.id)

-- Normal combat retains control in these cases.
for _, change in ipairs({
    function() g.task = "defend" end,
    function() g.task = "retreat" end,
    function() g.sea = true end,
    function() g.target = 3 end,
    function() G.committed[1] = true end,
    function() G.committed[2], G.committed[3], G.committed[4] = true, true, true end,
    function() army[1].range = 650 end,
    function() army[1].type = "siege04_ram" end,
    function() enemy(24, 13, "soldier", "cav03_horseman", 100) end,
    function() enemy(24, 21, "soldier", "inf02_spearman", 100).hp = 9999 end,
}) do
    reset()
    tower(20, 17)
    change()
    assert(not S.battery(g, army, view) and not next(orders))
end

-- Preserve an active move when the spotter pulls back. A hidden
-- target cannot receive an attack order or count as a passage.
reset()
tower(20, 22)
assert(S.battery(g, army, view) == "hold")
assert(orders[1].command == "move" and orders[1].forced)
army[1].action, army[1].tx, army[1].ty = "move", orders[1].target, orders[1].y
assert(army[1].tx > 10 and army[1].tx < 16)
seen, actors[20], fog = {}, nil, true
next_step(2000)
assert(S.battery(g, army, view) == "hold" and not next(orders) and not g.opening)
next_step(26000)
assert(not S.battery(g, army, view) and not next(orders))

-- A wall along the march is a target. After a visible breach the
-- party must stop peeling neighboring pieces off the same wall.
reset()
g.route = true
enemy(30, 16, "building", "b_wall_bronze", 0)
assert(S.battery(g, army, view) == "hold" and orders[1].target == 30)
next_step(1000)
actors[30], seen, fog = nil, {}, true
assert(not S.battery(g, army, view) and not g.opening)
next_step(1000)
fog = false
local side = enemy(31, 16, "building", "b_wall_bronze", 0)
side.y = 11
assert(S.battery(g, army, view) == "hold" and g.opening and orders[1].forced)
assert(S.passed(g, side, view.time))
assert(not S.passed(g, {x=23,y=11}, view.time))
assert(not S.passed(g, side, view.time+180000))
assert(S.raid_goal(g, view.time) == g.opening)
next_step(9500)
G.step(view, mem, nil, true, S)
assert(g.state == "moving" and orders[2].forced and orders[2].target > 16)
g.task = "defend"
assert(not S.passed(g, side, view.time) and not S.raid_goal(g, view.time))

-- The first wall is still open three minutes later. A foundation
-- on the same tile is a new obstacle. Fog does not refresh the timer.
reset()
side = enemy(31, 16, "building", "b_wall_bronze", 0)
side.y = 11
g.opening = {x=16,y=10,gx=g.x,gy=g.y,task=g.task,at=view.time}
next_step(170000)
assert(not S.battery(g, army, view) and not orders[1])
assert(S.passed(g, side, view.time+20000))
fog = true
next_step(12000)
assert(not S.battery(g, army, view))
assert(not S.passed(g, side, view.time+170000))
fog = false
local rebuilt = enemy(32, 16, "building", "b_wall_bronze", 0)
rebuilt.built = false
next_step(6000)
assert(S.battery(g, army, view) == "hold" and not g.opening)
assert(orders[1].command == "attack" and orders[1].target == rebuilt.id)

-- Support another party only when its weapon can actually cover this tower.
reset()
local t = tower(20, 17)
S.battery(g, army, view)
local h = {id=2, x=30, y=10, cx=13, cy=10, target=2, task="attack", aims={}}
mem.groups[2] = h
local patrol = {army[2],army[3]}
next_step(1000)
assert(not S.escort(h, patrol, mem, {{kind="tower",u={id=45}}}, view))
assert(S.escort(h, patrol, mem, {{kind="tower",u=t}}, view) == "hold")
assert(orders[2].forced and h.wait_gun.group == g.id)
next_step(1000)
actors[1].player = 2
assert(not S.escort(h, patrol, mem, {{kind="tower",u=t}}, view))
assert(not next(orders))
next_step(1000)
g.opening = {x=16, y=10, at=view.time}
assert(S.escort(h, patrol, mem, {}, view) == "hold" and h.opening.x == 16)

-- A hit on the gun must not draw the whole party under a tower.
reset()
local rider = enemy(25, 12, "soldier", "cav03_horseman", 100)
view.guard_hits = {[1]=rider.id}
army[3].type = "inf02_sampson"
covered = true
S.escort(g, army, mem, {}, view)
assert(not next(orders))
covered = false
S.escort(g, army, mem, {}, view)
assert(not orders[3] and not orders[1])
for _, id in ipairs({2,4,5,6}) do
    assert(orders[id].target == 25 and G.committed[id])
end
next_step(9000)
S.escort(g, army, mem, {}, view)
assert(not next(orders))

print("Classic siege checks passed")
