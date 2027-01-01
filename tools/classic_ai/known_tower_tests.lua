-- Run from the repository root with Lua 5.5.
package.path = "data/ai/?.lua;" .. package.path
local R = require("classic_lua.resource")
local function point(x, y) return {x=x, y=y} end
-- After two minutes a new wave was sent to chop under the same
-- tower on 62304. The tile was fogged but the tower was on our map.
do
    local militia = require("classic_lua.militia")
    local m = {me=1}
    local live = {id=91, x=20, y=20, player=2, type="b_guard_tower_bronze", range=550}
    local visible, remembered, changed = false, {live}, {}
    ai = {
        tile=function(x,y) assert(x==20 and y==20); return {visible=visible} end,
        memory=function(q)
            assert(not visible and q.enemy and q.armed and q.buildings and q.near[1]==20 and q.near[2]==20)
            return remembered
        end,
        seen=function() assert(visible); return changed end,
        unit=function(id) assert(visible); if id==92 then return live end end,
    }
    local function check(ms)
        R.begin_step{time=ms}
        militia.flee({time=ms, town_x=26, town_y=20}, m)
        return R.tower_risk(m, point(12,20), point(20,20))
    end
    R.note_tower(m,live,0)
    assert(check(111000) and check(122000))
    assert(m.worker_towers[1].held)
    visible, changed = true, {92}
    live = {id=92, x=20, y=20, player=2, type="b_guard_tower_dark", range=800}
    assert(check(133000) and m.worker_towers[1].id==92 and m.worker_towers[1].radius==9)
    live, changed = nil, {}
    assert(not check(144000) and #m.worker_towers==0)

    visible = false
    R.note_tower(m,remembered[1],150000)
    remembered = {{player=2,x=20,y=20,type="b_fortress"}, {player=2,x=21,y=20,type="b_guard_tower_dark"}}
    assert(check(261000))
    assert(not check(270000) and #m.worker_towers==0)
    -- A sighting from before a change of allies can remain on the map.
    remembered = {{player=2,id=92,x=20,y=20,type="b_guard_tower_dark",range=800}}
    R.note_tower(m,remembered[1],300000)
    m.allies = {[2]=true}
    assert(check(411000))
    assert(not check(420000) and #m.worker_towers==0)
end
print("Classic tower memory tests passed")
