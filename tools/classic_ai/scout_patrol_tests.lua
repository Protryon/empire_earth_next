-- The exploration budget can stay off longer than an upgrade's
-- forwarding window. Keep an owned scout, even during that gap.
package.path = "data/ai/?.lua;" .. package.path
local S = require("classic_lua.strategy")
local X = require("classic_lua.explore")
local R = require("classic_lua.resource")
local U = require("classic_lua.units")
local ERA = require("lib.era")
local scout = {id=7, player=1, category="ship", type="s13_juggernaut_frigate", action="move",
              held="lua", x=91, y=44, attack=120, sight=1320}
local target = {id=12, player=2, category="priest", type="emissary", x=95, y=53, attack=0}
local visible, knows_town, hurts = true, false, true
local units = {[2]=scout, [3]=scout, [4]={id=19,player=2}, [7]=scout, [12]=target}
local view = {time=30000, era=ERA.digital, enemies={{player=2, town_x=87, town_y=51}}, threat_strength=0}
local m = {me=1, ex={ids={2,3,4,5}, next=0}, cp={explore_enabled=false}, t={behavior={}, difficulty=1}}
ai = {}
local explored, attacked, reachable, moves = 0, 0, false, 0
function ai.move(ids, x, y)
    assert(#ids == 1 and ids[1] == scout.id and x == 91 and y == 44)
    moves = moves + 1
    return "ok"
end
function ai.reach() return reachable end
function ai.unit(id) return units[id] end
function ai.class() return {domain="sea"} end
function ai.explore(ids)
    assert(#ids == 1 and ids[1] == scout.id)
    explored = explored + 1
end
function ai.seen(q)
    assert(q.player == 2 and q.enemy and q.near[1] == scout.x and q.near[2] == scout.y and q.near[3] == 13)
    return visible and {12} or {}
end
function ai.memory(q)
    assert(q.player == 2 and q.buildings and q.limit == 1)
    return knows_town and {{id=16}} or {}
end
function ai.can_hurt(from, to)
    assert(from == scout.type and to == target.type)
    return hurts
end
function ai.attack(ids, id)
    assert(#ids == 1 and ids[1] == scout.id and id == target.id)
    attacked = attacked + 1
    return "ok"
end
function U.class_tech() return nil end

R.begin_step(view)
X.step(view, m)
assert(#m.ex.ids == 1 and m.ex.ids[1] == 7, "one current ID, no converts or dead units")
assert(m.ex.next == 0 and explored == 0, "bookkeeping cannot order or postpone a patrol")
units[2], units[3] = nil, nil
view.time = view.time + 660000
local function sweep()
    R.begin_step(view)
    S.sweep(view, m)
end
knows_town = true
sweep()
knows_town = false
visible = false
sweep()
visible, hurts = true, false
sweep()
hurts = true
view.threat_strength = 1
sweep()
view.threat_strength = 0
m.dispatch = {time=view.time, alert=view.time+1000}
sweep()
m.dispatch = {time=view.time, paused={{x=94,y=54,until_ms=view.time+1000}}}
sweep()
m.dispatch = nil
view.enemies[2] = {player=3}
sweep()
view.enemies[2] = nil
view.enemies[1].town_x = -1
sweep()
view.enemies[1].town_x = 87
scout.action = "attack"
sweep()
scout.action, scout.player = "move", 2
sweep()
scout.player, scout.attack = 1, 0
sweep()
scout.attack, scout.category = 120, "soldier"
sweep()
scout.category = "ship"
target.attack = 20
sweep()
target.attack = 0
scout.inside = 37
sweep()
scout.inside = nil
assert(attacked == 0, "preserve the scout and let home defense take priority")
sweep()
assert(attacked == 1, "a ship can shoot the unarmed survivor it sees")
visible = false
scout.action = "idle"
sweep()
sweep()
assert(explored == 1, "resume once after losing sight, even during a recruitment pause")

-- An armed land scout in the explore action can intercept only a
-- reachable survivor. Never spend a different scout's orders.
visible = true
scout.category, scout.type, scout.action = "soldier", "inf05_barbarian", "explore"
sweep()
assert(attacked == 1)
reachable = true
sweep()
assert(attacked == 2)
visible = false
units[9] = scout
scout.id, scout.action, scout.x = 9, "idle", 101
view.time = view.time + 30000
R.begin_step(view)
X.step(view, m)
assert(m.ex.ids[1] == 9)
sweep()
assert(moves == 1 and explored == 1, "come back to the encounter after the chase and upgrade")
sweep()
assert(moves == 1 and explored == 2, "resume exploring even if the return fell short")
units[7] = nil
m.cp.explore_enabled = true
R.begin_step(view)
X.step(view, m)
assert(explored == 3, "ordinary exploration is still scheduled")
sweep()
assert(explored == 3, "regular orders do not need a second patrol")
print("Classic scout ownership and pursuit ok")
