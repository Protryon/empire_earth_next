-- An empty destination can still be covered by a tower. Keep orders
-- through the retreat and count the cooldown from the first turn home.
package.path = "data/ai/?.lua;" .. package.path
ai = {}
local ERA = require("lib.era")
local G = require("lib.groups")
local A = require("classic_lua.army")
local S = require("classic_lua.strategy")
local view = {time=4000000, era=ERA.bronze, town_x=20, town_y=20, enemies={{player=2}}}
local a, g, tower, gun, stopped, released
local memory = {}
function ai.time() return view.time end
function ai.keys(t)
    local out = {}
    for k in pairs(t) do out[#out+1] = k end
    table.sort(out)
    return out
end
function ai.seen(q)
    assert(q.enemy and q.armed and q.limit == 1)
    assert(q.near[1] == g.cx and q.near[2] == g.cy and q.near[3] == G.ENGAGE)
    if g.task == "raid" then assert(q.category == "building") end
    return tower and {11} or {}
end
function ai.get(ids, fields)
    assert(ids == g.units and fields[1] == "type")
    -- The first member has died since the last group update.
    return {type={[2]="inf04_phalanx", [3]=gun and "gun_siege04_catapult" or "inf04_phalanx"}}
end
function ai.stop(ids) assert(ids == g.units) stopped = true end
function ai.release(ids) assert(ids == g.units) released = true end
function A.observe_spots() end
local function party()
    g = {id=4, task="raid", role="raid", target=2, state="arrived", x=61, y=46, cx=63, cy=46,
         home_x=20, home_y=20, units={1,2,3}, raid_sent=view.time-90000, raid_n=3}
    tower, gun, stopped, released = true, false, false, false
    a = {groups={[4]=g}}
    memory.army, view.era = a, ERA.bronze
end
party()
local at = view.time
assert(S.raid(view, memory) == "returning")
assert(g.task == "retreat" and g.state == "moving" and g.x == 20 and g.y == 20)
assert(g.escape_t == at and a.next_raid == at + A.RAID.gap_ms)
assert(not stopped and not released)
view.time = at + G.MOVE_MS + A.RAID.check_ms
assert(S.raid(view, memory) == "returning" and not released)
tower = false
view.time = view.time + A.RAID.check_ms
assert(S.raid(view, memory) == "released" and released and not stopped)
assert(a.next_raid == at + A.RAID.gap_ms and not a.groups[4])

local function ordinary(change)
    party()
    change()
    assert(A.follow_raid(view, memory, g) and released and stopped)
    assert(not g.escape_t)
end
ordinary(function() tower = false end)
ordinary(function() gun = true end)
ordinary(function() g.cx, g.cy = 20 + G.LEG, 20 end)
ordinary(function() g.home_x = -1 end)
ordinary(function() view.era = ERA.stone end)
ordinary(function()
    g.opening = {gx=g.x, gy=g.y, task=g.task}
    g.advance_until = view.time+1000
end)
party()
g.state = "fighting"
assert(not A.follow_raid(view, memory, g) and g.task == "raid" and not released)
print("Classic raid withdrawal checks passed")
