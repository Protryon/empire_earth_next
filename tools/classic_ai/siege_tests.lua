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

-- The guns can answer a battery without ordering a chase or pulling
-- their whole escort out of the ordinary fight.
reset()
local function artillery(id, x, hp)
    local u = enemy(id, x, "soldier", "gun_siege04_catapult", 800)
    u.hp = hp
    return u
end
artillery(21, 17, 90)
artillery(22, 18, 20)
artillery(23, 19, 1)  -- outside this gun's reach
artillery(24, 15, 1).inside = true
artillery(25, 18, 10).y = 11 -- diagonally outside
assert(not S.battery(g, army, view))
assert(orders[1] and orders[1].command == "attack" and orders[1].target == 22)
assert(g.aims[1] == 22 and G.committed[1] and not G.committed[2])
next_step(1000)
army[1].action, army[1].target = "attack", 22
G.step(view, mem, nil, true, S)
assert(G.committed[1] and not orders[1])
assert(not G.committed[2] and orders[2])
next_step(1000)
actors[22].hp = 0
G.committed[1] = true
S.battery(g, army, view)
assert(not orders[1])
next_step(1000)
army[1].range = 700
S.battery(g, army, view)
assert(orders[1].target == 21)
next_step(1000)
army[1].range = 699
S.battery(g, army, view)
assert(not orders[1] and not G.committed[1])

-- Respect the live ranges of individual guns. Keep the ordinary
-- decision for a gun whose shot the simulator declines.
reset()
artillery(22, 18, 150)
artillery(21, 17, 150)
army[2].type, army[2].range, army[2].x = army[1].type, 700, 9
S.battery(g, army, view)
assert(orders[1].target == 21 and not G.committed[2] and not orders[2])
next_step(1000)
local attack_order = ai.attack
ai.attack = function() return "refused" end
g.aims[1] = nil
S.battery(g, army, view)
assert(not G.committed[1] and not g.aims[1])
ai.attack = attack_order
for _, task in ipairs({"push", "raid", "defend", "retreat"}) do
    g.task = task
    S.battery(g, army, view)
    assert(not orders[1] and not G.committed[1])
end

-- A guard or the reserve can answer an approaching battery with
-- the guns already in range, even when only one is left.
for _, role in ipairs({"army", "pool"}) do
    reset()
    g.task, g.role, g.x = "defend", role, 10
    artillery(21, 17, 90)
    artillery(22, 19, 20)
    assert(not S.battery(g, {army[1]}, view))
    assert(orders[1] and orders[1].target == 21 and G.committed[1])
    next_step(1000)
    army[1].action, army[1].target = "attack", 21
    S.battery(g, army, view)
    assert(not orders[1] and G.committed[1] and not G.committed[2])
    next_step(1000)
    actors[21].hp = 0
    S.battery(g, army, view)
    assert(not orders[1] and not G.committed[1])
end
for _, flag in ipairs({"sea", "air", "crossing"}) do
    reset()
    g.task, g.role, g[flag] = "defend", "army", true
    artillery(21, 17, 90)
    S.battery(g, army, view)
    assert(not orders[1] and not G.committed[1])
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

-- A tower on the edge of our range keeps its volley even when
-- the nearer tower hits a different escort on the next step.
local function two_towers()
    reset()
    tower(20, 17)
    tower(21, 18)
    view.guard_hits = {[3]=21}
    assert(S.battery(g, army, view) == "hold" and g.line.id == 21)
    next_step(1000)
    army[1].action, army[1].target = "attack", 21
    view.guard_hits = {[4]=20}
end
two_towers()
assert(S.battery(g, army, view) == "hold" and g.line.id == 21 and not orders[1])
next_step(25000)
view.guard_hits = {[3]=20}
assert(not S.battery(g, army, view) and not g.line and not orders[1])

-- Keep the normal priority if the old target falls outside gun range
-- or goes down. A sortie still takes priority over either building.
two_towers()
army[1].x = 9
assert(S.battery(g, army, view) == "hold" and g.line.id == 20)
two_towers()
actors[21], seen[2] = nil, nil
assert(S.battery(g, army, view) == "hold" and g.line.id == 20)
two_towers()
enemy(23, 14, "soldier", "cav03_horseman", 100)
assert(not S.battery(g, army, view) and not orders[1])

-- Projectile reach includes the firing tower's collision radius.
-- This diagonal used to order the gun within sqrt(45) tiles of
-- a six-tile tower. With no safe tile, let the attack approach.
reset()
army[1].range = 700
local diagonal = tower(20, 20)
diagonal.y = 15
assert(S.battery(g, army, view) == "hold")
assert(orders[1].command == "attack" and orders[1].target == diagonal.id)
assert(not g.line.px)

-- Check the advance from eight bearings. If the AI picks an
-- intermediate post, the gun can shoot from outside tower range.
local posts = 0
for _, offset in ipairs({{10,0},{10,5},{0,10},{-5,10},{-10,0},{-10,-5},{0,-10},{5,-10}}) do
    reset()
    local t = tower(20, army[1].x+offset[1])
    t.y = army[1].y+offset[2]
    assert(S.battery(g, army, view) == "hold")
    if orders[1].command == "move" then
        posts = posts+1
        local distance2 = (orders[1].target-t.x)^2 + (orders[1].y-t.y)^2
        assert(distance2 > 49 and distance2 < 64)
    else
        assert(orders[1].command == "attack" and orders[1].target == t.id)
    end
end
assert(posts > 0)

-- Even a good angle on the visible tower can be covered by
-- another remembered tower.
reset()
covered = true
local second = tower(20, 20)
assert(S.battery(g, army, view) == "hold")
assert(not g.line.px and orders[1].command == "attack" and orders[1].target == second.id)


-- A close sortie interrupts the coordinated shot. Only the soldier
-- hit by the tower should withdraw. The escort can still fight.
reset()
local post = tower(20, 17)
local sortie = enemy(21, 12, "soldier", "cav03_horseman", 100)
view.guard_hits = {[2]=post.id}
-- The other soldiers are already engaging the rider. The group
-- can advance towards it while the gun stands and fires.
for i=2,6 do
    army[i].action, army[i].target = "attack", sortie.id
    g.aims[i] = sortie.id
end
G.committed[4] = true
G.step(view, mem, nil, true, S)
assert(orders[2].forced and orders[2].target < 10 and G.committed[2])
assert(not g.aims[2] and not orders[4])
assert(orders[1].command == "attack" and orders[1].target == sortie.id and G.committed[1])
assert(orders[3].command == "move" and orders[3].target == sortie.x and not orders[3].forced)

-- A forced move to cover must survive the next group step. Once in
-- position, wait for the gun. A new order to leave cover must be stopped.
local x, y = orders[2].target, orders[2].y
next_step(1000)
army[2].action, army[2].tx, army[2].ty = "move", x, y
S.escort(g, army, mem, {}, view)
assert(G.committed[2] and not orders[2])
next_step(1000)
army[2].x, army[2].y, army[2].action = x, y, "idle"
S.escort(g, army, mem, {}, view)
assert(G.committed[2] and not orders[2])
next_step(1000)
army[2].action, army[2].tx = "move", 21
S.escort(g, army, mem, {}, view)
assert(G.committed[2] and orders[2].forced and orders[2].target == x)
next_step(5000)
S.escort(g, army, mem, {}, view)
assert(not G.committed[2] and not orders[2] and not g.shelter)

-- Cover ends on a new task, a changed destination or loss of the gun.
for _, change in ipairs({
    function() g.task = "raid" end, function() g.x = g.x+1 end,
    function() army[1].type = "inf02_spearman" end,
}) do
    reset()
    g.task = "push"
    view.guard_hits = {[2]=tower(20, 17).id, [3]=20}
    S.escort(g, army, mem, {}, view)
    assert(orders[2].forced and orders[3].forced and not orders[5])
    next_step(1000)
    change()
    S.escort(g, army, mem, {}, view)
    assert(not G.committed[2] and not next(orders) and not g.shelter)
end

-- An unusable or distant gun, a friendly or hidden tower, a defensive
-- assignment and a rejected order cannot take a soldier out of the fight.
for _, change in ipairs({
    function() army[1].range = 600 end,
    function() army[1].x = 35 end,
    function() G.committed[1] = true end,
    function() actors[20].player = 1 end,
    function() actors[20] = nil end,
    function() g.task = "defend" end,
    function() g.sea = true end,
    function() ai.reach = function() return false end end,
    function() ai.move = function() return "fail" end end,
}) do
    reset()
    local move, reach = ai.move, ai.reach
    view.guard_hits = {[2]=tower(20, 17).id}
    change()
    S.escort(g, army, mem, {}, view)
    assert(not G.committed[2] and not next(orders))
    ai.move, ai.reach = move, reach
end

-- Once the firing tower leaves sight a ship can be the only
-- remaining target. The retreat still has its own destination.
reset()
view.guard_hits = {[2]=tower(20,17).id}
S.escort(g, army, mem, {}, view)
local px, py = orders[2].target, orders[2].y
next_step(1000)
army[2].action, army[2].tx, army[2].ty = "move", px, py
actors[20], seen = nil, {}
enemy(21,12,"ship","ship_war01",400)
G.step(view, mem, nil, true, S)
assert(G.committed[2] and not orders[2], "ship overrode shelter")
assert(orders[3] and orders[3].command=="move")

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

-- A second gun can keep firing. Hits on two different guns do not
-- count as repeated fire, and each has its own move and cooldown.
reset()
guard = tower(20, 17)
guard.px, guard.py = 1750, 1050
army[2].type, army[2].range, army[2].x = army[1].type, 800, 10
for i=1,2 do
    army[i].px, army[i].py, army[i].hp_max = 1050, 1050, 140
end
gun = army[2]
struck(70, 1000)
assert(orders[2].command == "attack" and orders[2].target == guard.id)
gun = army[1]
struck(60, 2000)
assert(orders[1].command == "attack")
gun = army[2]
struck(55, 2000)
assert(orders[2].forced and orders[2].target < gun.x)
assert(orders[1].command == "attack" and orders[1].target == guard.id)
gun.action, gun.tx, gun.ty = "move", orders[2].target, orders[2].y
gun = army[1]
struck(50, 2000)
assert(orders[1].forced and orders[1].target < gun.x)
assert(not orders[2])
gun = army[2]
gun.x, gun.action, gun.tx = gun.tx, "idle", nil
struck(45, 2000)
assert(orders[2].command == "attack" and orders[2].target == guard.id)

-- Keep firing at a rapidly falling tower. A gap in the incoming
-- fire starts a new observation, and a repaired tower can force a
-- withdrawal. Leave the other gun on its existing target.
reset()
guard = tower(20, 17)
guard.px, guard.py = 1750, 1050
gun = army[1]
gun.px, gun.py, gun.hp_max = 1050, 1050, 140
army[2].type, army[2].range, army[2].x = gun.type, 800, 10
army[2].action, army[2].target = "attack", guard.id
struck(70, 1000)
gun.action, gun.target = "attack", guard.id
guard.hp = 90
struck(60, 4000)
assert(not orders[1] and not orders[2])
struck(55, 9000)
assert(not orders[1])
guard.hp = 100
struck(50, 4000)
assert(orders[1].forced and orders[1].target < gun.x and not orders[2])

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

-- A pair of surviving guns can finish the same wall without a
-- screen. The second gun stays on its target while the first joins.
local function survivors()
    reset()
    army[2].type, army[2].range, army[2].x = army[1].type, 800, 10
    g.units, g.cx = {1,2}, 10
    army = {army[1],army[2]}
    enemy(30, 16, "building", "b_wall_bronze", 0)
    enemy(31, 16, "building", "b_wall_bronze", 0).y = 12
end
survivors()
army[2].action, army[2].target = "attack", 30
assert(S.battery(g, army, view) == "hold" and orders[1].target == 30 and not orders[2])
next_step(1000)
actors[30].hp = 100
army[1].action, army[1].target = "attack", 30
assert(S.battery(g, army, view) == "hold" and not next(orders))
next_step(1000)
actors[30], seen = nil, {31}
assert(S.battery(g, army, view) == "hold" and g.opening)
assert(orders[1].forced and orders[2].forced and S.passed(g, actors[31], view.time))

-- Even a weak or distant visible sortie hands control back to
-- ordinary combat. Never borrow a committed gun to complete a pair.
for _, change in ipairs({
    function() tower(20, 17) end,
    function() enemy(20, 22, "soldier", "cav03_horseman", 100) end,
    function() enemy(20, 14, "soldier", "inf02_spearman", 100) end,
    function() G.committed[2] = true end,
    function() army[2] = nil end,
    function() army[2].type = "inf02_spearman" end,
    function() g.cx = 18 end,
    function() g.task = "defend" end
}) do
    survivors()
    change()
    assert(not S.battery(g, army, view) and not next(orders))
end
survivors()
assert(S.battery(g, army, view) == "hold")
next_step(1000)
enemy(20, 21, "soldier", "cav03_horseman", 100)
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

-- A rider reaches the battery just as its shot destroys the wall.
local function interrupted_breach()
    reset()
    enemy(30, 16, "building", "b_wall_bronze", 0)
    assert(S.battery(g, army, view) == "hold" and orders[1].target == 30)
    next_step(1000)
    actors[30], seen = nil, {}
    enemy(31, 12, "soldier", "cav03_horseman", 100)
    g.aims[2], g.way_t, g.path = 31, view.time, {}
end

local function fight_at_breach()
    interrupted_breach()
    assert(not S.battery(g, army, view) and not next(orders))
    assert(not g.line and g.opening and g.opening.move_guns)
    assert(g.aims[2] == 31 and g.way_t == 0 and not g.path)
end

-- After a quick fight a gun can still approach the near edge.
-- Recheck the gap even inside the five-second observation interval.
fight_at_breach()
next_step(1000)
assert(not S.battery(g, army, view))
actors[31], seen = nil, {}
next_step(1000)
assert(S.battery(g, army, view) == "hold" and orders[1].command == "move")
assert(orders[1].target == 15 and not orders[2] and not g.opening.move_guns)
next_step(1000)
assert(S.battery(g, army, view) == "hold" and not next(orders))

-- The sortie can outlast the volley timeout. Keep the opening, but
-- never call a gun back to the near edge after the group moves on.
for _, elapsed in ipairs({9000, 26000}) do
    fight_at_breach()
    local opened = g.opening.at
    next_step(elapsed - 1000)
    assert(not S.battery(g, army, view) and not next(orders))
    assert(g.opening.at == opened and not g.retry_at)
    next_step(1000)
    actors[31], seen = nil, {}
    assert(S.battery(g, army, view) == "advance" and not next(orders))
end

-- No move into fog or through a rebuilt gate. A tower can still
-- demand a shot even when we know where the opening was.
for _, change in ipairs({
    function() fog = true end,
    function() enemy(34, 16, "building", "b_gate_bronze", 0).built = false end,
    function() g.x = 52 end,
    function() g.task = "defend" end,
}) do
    interrupted_breach()
    change()
    assert(not S.battery(g, army, view) and not next(orders) and not g.opening)
    fight_at_breach()
    next_step(1000)
    assert(not S.battery(g, army, view))
    next_step(1000)
    actors[31], seen = nil, {}
    change()
    S.battery(g, army, view)
    assert(not orders[1] or orders[1].command ~= "move")
end
fight_at_breach()
next_step(1000)
actors[31], seen = nil, {}
tower(20, 17)
assert(S.battery(g, army, view) == "hold" and orders[1].target == 20)
assert(not g.opening.move_guns)

-- At an angle the next gate on the same wall can look like a second
-- line of defence. Only a raid crossing a known straight wall skips it.
local function slant(task, built, row, column, goal_y, combat, gun_y)
    reset()
    if gun_y then army[1].y = gun_y end
    g.task, g.x, g.y = task, 28, goal_y or 20
    enemy(30, 16, "building", "b_wall_bronze", 0).built = built
    assert(S.battery(g, army, view) == "hold" and orders[1].target == 30)
    next_step(1000)
    actors[30], seen = nil, {}
    if row then enemy(31, 17, "building", "b_wall_bronze", 0) end
    if column then enemy(32, 16, "building", "b_gate_bronze", 0).y = 11 end
    if combat then enemy(33, 12, "soldier", "cav03_horseman", 100) end
    S.battery(g, army, view)
    assert(g.opening)
    return g.opening.axis
end
local gate = {x=24,y=10}
for _, fighting in ipairs({false, true}) do
    assert(slant("raid", true, true, false, 20, fighting) == "x")
    assert(S.passed(g, gate, view.time))
    assert(S.passed(g, {x=16+G.ENGAGE,y=10}, view.time))
    assert(not S.passed(g, {x=17+G.ENGAGE,y=10}, view.time))
    assert(not S.passed(g, {x=24,y=11}, view.time))
    g.opening.confirmed = view.time + 170000
    assert(not S.passed(g, gate, view.time+180000))
    assert(S.passed(g, g.opening, view.time+180000))
    assert(slant("raid", true, false, true, 20, fighting) == "y")
    assert(S.passed(g, {x=16,y=18}, view.time) and not S.passed(g, gate, view.time))
end
for _, task in ipairs({"attack", "push"}) do
    assert(not slant(task, true, true, false) and not S.passed(g, gate, view.time))
end
assert(not slant("raid", false, true, false))
assert(not slant("raid", true, true, false, 10))
assert(not slant("raid", true, false, false))
assert(not slant("raid", true, true, true))
assert(slant("raid", true, true, false))
next_step(5000)
enemy(34, 16, "building", "b_gate_bronze", 0).built = false
S.battery(g, army, view)
assert(not g.opening and not S.passed(g, gate, view.time))

-- A town push choosing a different building can still use the gap.
-- Do not restart the wait, open another wall tile or waive a second line.
local function turn_after_breach(row, column, x, y, adjust, elapsed)
    slant("push", true, row, column, nil, false, 7)
    local h, wait, advance = g.opening, g.wait_until, g.advance_until
    next_step(elapsed or 12000)
    g.x, g.y = x, y
    if adjust then adjust() end
    S.battery(g, army, view)
    assert(g.opening == h and wait == g.wait_until and advance == g.advance_until)
    return h
end
for _, row in ipairs({true, false}) do
    local h = turn_after_breach(row, not row, 24, 16)
    assert(h.axis == (row and "x" or "y") and h.at == view.time-12000)
    assert(h.gx == 24 and h.gy == 16 and h.ax == 20 and h.ay == 13)
    assert(not orders[1] and S.passed(g, row and gate or {x=16,y=18}, view.time))
    assert(not S.passed(g, {x=24,y=16}, view.time))
    next_step(5000)
    enemy(34, 16, "building", "b_gate_bronze", 0).built = false
    S.battery(g, army, view)
    assert(not g.opening)
end
local function reject_turn(...)
    local h = turn_after_breach(...)
    assert(not h.axis and h.gx == 28 and h.gy == 20)
end
reject_turn(true, false, 24, 8)
reject_turn(false, true, 14, 20)
reject_turn(true, false, 24, 10)
reject_turn(true, true, 24, 16)
reject_turn(false, false, 24, 16)
reject_turn(true, false, 24, 16, nil, 180000)
reject_turn(true, false, 24, 16, function() fog = true end)
reject_turn(true, false, 24, 16, function() g.cx = 16 + G.ENGAGE + 1 end)
reject_turn(true, false, 24, 16, function() g.task = "attack" end)
reject_turn(true, false, 24, 16, function() g.opening.task = "raid" end)
reject_turn(true, false, 24, 16, function() g.opening.sy = 14 end)
reject_turn(false, true, 24, 16, function() g.opening.sx = 16 end)
reject_turn(false, true, 24, 16, function() g.opening.sx = nil end)
reject_turn(true, false, 24, 16, function() enemy(34, 16, "building", "b_wall_bronze", 0).built = false end)

-- Two towers can hit different escorts during one update. Cover
-- each soldier behind the gun relative to the tower that hit him.
local function crossed_fire()
    reset()
    tower(20, 17)
    tower(21, 10).y = 17
    view.guard_hits = {[2]=20, [3]=21}
end

local function take_cover()
    local soldier = {id=22, type="inf04_phalanx", x=18, y=12, attack=20}
    S.escort(g, army, mem, {{kind="soldier", u=soldier}}, view)
end

crossed_fire()
take_cover()
assert(orders[2] and orders[2].forced and orders[2].target == 7 and orders[2].y == 10,
    "a hit from the second tower cancelled the first withdrawal")
assert(orders[3] and orders[3].forced and orders[3].target == 10 and orders[3].y == 7)
assert(G.committed[2] and G.committed[3] and not next(g.aims))
assert(not orders[1] and not orders[4] and not G.committed[1])

-- Switching towers mid-retreat must respect both the earlier move
-- and its own expiry. A soldier hit by both gets just one order.
crossed_fire()
view.guard_hits[3] = nil
take_cover()
next_step(4000)
army[2].action, army[2].tx, army[2].ty = "move", 7, 10
view.guard_hits = {[3]=21}
take_cover()
assert(not orders[2] and G.committed[2] and orders[3].forced)
next_step(4000)
take_cover()
assert(not G.committed[2] and G.committed[3] and orders[3].forced)
next_step(4000)
take_cover()
assert(not g.shelter and not next(orders))

crossed_fire()
take_cover()
next_step(1000)
view.guard_hits = {[2]=21}
take_cover()
assert(orders[2].target == 10 and orders[2].y == 7 and orders[3].target == 10)

-- A hidden, out-of-reach or unanswerable second tower cannot
-- cancel an otherwise valid retreat from the first one.
for _, change in ipairs({
    function() actors[21] = nil end,
    function() actors[21].player = 3 end,
    function() actors[21].range = 800 end,
    function() ai.reach = function(_, _, _, y) return y == 10 end end,
    function() ai.move = function(ids, x, y, opt)
        if y == 7 then return "fail" end
        return record("move", ids, x, y, opt.forced)
    end end,
}) do
    crossed_fire()
    local move, reach = ai.move, ai.reach
    change()
    take_cover()
    assert(orders[2].forced and G.committed[2] and not G.committed[3] and not orders[3])
    ai.move, ai.reach = move, reach
end

-- An in-progress withdrawal from a save made with a single tower.
crossed_fire()
g.shelter = {gx=g.x, gy=g.y, task=g.task, gun=1, id=20, x=7, y=10,
             until_ms=view.time+8000, waiting={[2]=true}}
view.guard_hits = {[3]=21}
take_cover()
assert(orders[2].target == 7 and orders[3].target == 10)

-- A hit from the first tower at its old deadline starts fresh.
crossed_fire()
view.guard_hits[3] = nil
take_cover()
next_step(4000)
view.guard_hits = {[3]=21}
take_cover()
next_step(4000)
view.guard_hits = {[4]=20}
take_cover()
assert(not G.committed[2] and not orders[2] and orders[3].forced and orders[4].forced)


-- The gun's movement can put the first post too far away to use.
-- Keep any other post that still lies within the return distance.
crossed_fire()
take_cover()
next_step(1000)
army[1].x, army[1].y = 16, 7
take_cover()
assert(not G.committed[2] and not orders[2] and G.committed[3] and orders[3].forced)

-- A different task or a new lead weapon ends the old withdrawals.
for _, change in ipairs({
    function() g.x = g.x + 1 end,
    function() g.task = "push" end,
    function() army[1].id = 18 end,
    function() G.committed[1] = true end,
}) do
    crossed_fire()
    take_cover()
    next_step(1000)
    change()
    take_cover()
    assert(not g.shelter and not next(orders) and not G.committed[2] and not G.committed[3])
end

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

-- The threatened gun can cross behind an escort that will meet
-- the rider. Keep its current trip without replacing the order.
reset()
do
    local horse = enemy(25, 11, "soldier", "cav03_horseman", 60)
    local gun = army[1]
    army[2].x = 8
    view.guard_hits = {[1]=horse.id}
    S.escort(g, army, mem, {}, view)
    assert(orders[1].command == "move" and orders[1].target == 6 and orders[1].forced)
    assert(orders[2].target == horse.id and G.committed[1])
    gun.action, gun.tx, gun.ty = "move", 6, 10
    next_step(1000)
    S.escort(g, army, mem, {}, view)
    assert(not orders[1] and G.committed[1])
    gun.x = 6
    next_step(1000)
    S.escort(g, army, mem, {}, view)
    assert(not G.committed[1] and not g.gun_cover)
end

-- Two guns may need cover together, or while one is still moving.
-- Keep one intercept order and release each gun on its own arrival.
for _, delay in ipairs({0, 1000}) do
    reset()
    local first, second = army[1], army[4]
    second.type, second.range, second.x, second.y = first.type, first.range, 10, 17
    army[2].x, army[5].x, army[5].y = 8, 8, 17
    enemy(25, 11, "soldier", "cav03_horseman", 60)
    enemy(26, 11, "soldier", "cav03_horseman", 60).y = 17
    view.guard_hits = {[1]=25, [4]=delay == 0 and 26 or nil}
    S.escort(g, army, mem, {}, view)
    assert(orders[1].target == 6 and orders[1].y == 10)
    assert(orders[2].target == 25 and g.rescue.gun == 1)
    first.action, first.tx, first.ty = "move", 6, 10
    if delay > 0 then
        assert(not orders[4])
        next_step(delay)
        view.guard_hits = {[4]=26}
        S.escort(g, army, mem, {}, view)
        assert(not orders[1] and g.rescue.gun == 4)
    end
    assert(orders[4].target == 6 and orders[4].y == 17)
    assert(G.committed[1] and G.committed[4])
    second.action, second.tx, second.ty = "move", 6, 17
    next_step(1000)
    S.escort(g, army, mem, {}, view)
    assert(G.committed[1] and G.committed[4] and not orders[1] and not orders[4])
    first.x = first.tx
    next_step(1000)
    S.escort(g, army, mem, {}, view)
    assert(not G.committed[1] and G.committed[4] and not orders[4])
    second.x = second.tx
    next_step(1000)
    S.escort(g, army, mem, {}, view)
    assert(not G.committed[4] and not g.gun_cover)
end

-- A running game may still have the previous single-gun record.
reset()
g.gun_cover = {task=g.task, gx=g.x, gy=g.y, gun=1, x=6, y=10}
army[1].action, army[1].tx, army[1].ty = "move", 6, 10
S.escort(g, army, mem, {}, view)
assert(G.committed[1] and not orders[1])
next_step(1000)
army[1].tx = 19
S.escort(g, army, mem, {}, view)
assert(not G.committed[1] and not g.gun_cover)

-- Keep the intercept if a gun cannot move. The screen must be
-- behind the gun, accessible and safe from other visible weapons.
for _, check in ipairs({"range", "archer", "tower", "path", "fog", "ahead", "rejected", "unarmed"}) do
    reset()
    local move, reach, tile = ai.move, ai.reach, ai.tile
    local horse = enemy(25, 11, "soldier", "cav03_horseman", check == "range" and 600 or 60)
    army[2].x = check == "ahead" and 12 or 8
    view.guard_hits = {[1]=horse.id}
    if check == "archer" then enemy(52, 3, "soldier", "arch03_simple_bowman", 400) end
    if check == "tower" then tower(51, 4) end
    if check == "unarmed" then army[2].attack = 0 end
    if check == "path" then ai.reach = function() return false end end
    if check == "fog" then ai.tile = function() return {explored=false} end end
    if check == "rejected" then ai.move = function() return "blocked" end end
    S.escort(g, army, mem, {}, view)
    assert(not orders[1] and not g.gun_cover and not G.committed[1], check)
    if check == "rejected" then assert(orders[2].target == horse.id) end
    ai.move, ai.reach, ai.tile = move, reach, tile
end

-- Use another escort when a rider covers the nearest exit.
reset()
army[2].x, army[3].y, army[3].x = 8, 13, 10
enemy(25, 11, "soldier", "cav03_horseman", 60)
enemy(26, 5, "soldier", "cav03_horseman", 60)
view.guard_hits = {[1]=25}
S.escort(g, army, mem, {}, view)
assert(orders[1].target == 10 and orders[1].y == 15 and G.committed[1])
army[1].action, army[1].tx, army[1].ty = "move", 10,15
g.x = g.x + 4
next_step(1000)
S.escort(g, army, mem, {}, view)
assert(not G.committed[1] and not g.gun_cover)

-- Keep one full volley on a nearly finished tower. Take a shot
-- at a current repairer only when that gun is already in range.
do
    local old = ai.seen
    ai.damage = function() return 300 end
    ai.seen = function(q)
        if q.category == "citizen" then return {22, 23} end
        return old(q)
    end
    local function battery(hp, action, site, x, single)
        reset()
        if not single then
            army[2].type, army[2].range, army[2].x = army[1].type, 800, 10
        end
        local t = tower(20, 17)
        t.hp_max, t.hp = 1750, hp
        for _, id in ipairs({22, 23}) do
            local w = enemy(id, x, "citizen", "citizen", 200)
            w.action, w.target = action, site
        end
        assert(S.battery(g, army, view) == "hold")
        if not single then assert(orders[2].target == 20) end
        return orders[1].target
    end
    assert(battery(800, "repair", 20, 17) == 22)
    assert(battery(108, "repair", 20, 17) == 20)
    assert(battery(800, "repair", 21, 17) == 20)
    assert(battery(800, "busy", nil, 17) == 20)
    assert(battery(800, "repair", 20, 19) == 20)
    assert(battery(800, "repair", 20, 17, true) == 20)
    ai.seen, ai.damage = old, nil
end

print("Classic siege checks passed")
