-- Run with Lua 5.5 and the candidate directory containing the patched resource.lua.
local root = assert(arg[1], "supply a patched classic_lua directory")
local crossing = arg[2] ~= "site"
package.loaded["classic_lua.tune"] = {C = {}}
local R = dofile(root .. "/resource.lua")
local function point(x, y) return {x=x, y=y} end
local memory = {}
local tower = {x=20, y=20, range=550}
local function risk(x, y, tx, ty)
    return R.tower_risk(memory, point(x, y), point(tx, ty))
end
R.begin_step{time=0}
assert(not risk(10,20,20,20))
R.note_tower(memory, tower, 0)
assert(risk(10,20,27,20)) -- round up to six tiles, plus one
assert(not risk(10,20,10,20))
assert(risk(20,20,20,20))
assert(not risk(15,20,10,20)) -- already under fire, heading out
assert(not risk(5,20,10,20)) -- beyond the end of the segment
assert(risk(5,20,35,20) == crossing)
assert(risk(20,5,20,35) == crossing)
assert(risk(5,27,35,27) == crossing)
assert(not risk(5,28,35,28))
assert(risk(35,35,5,5) == crossing)
R.note_tower(memory, tower, 5000)
assert(#memory.worker_towers == 1)
R.begin_step{time=120000}
assert(risk(5,20,20,20))
R.begin_step{time=125000}
assert(not risk(5,20,20,20))
R.note_tower(memory, {x=50, y=50, range=400}, 125001)
assert(#memory.worker_towers == 1)

-- The worker can already be absent. The killer must still be visible and hostile.
if arg[3] == "death" then
    package.loaded["classic_lua.resource"] = R
    local militia = dofile(root .. "/militia.lua")
    local visible = {
        [4] = {x=20, y=20, type="b_guard_tower_bronze", player=3, range=500},
        [5] = {x=20, y=20, type="b_guard_tower_bronze", player=4, range=500},
        [6] = {x=20, y=20, type="inf04_short_sword", player=3, range=100},
    }
    ai = {unit=function(id) return visible[id] end}
    local function noted(kind, killer)
        local m = {me=2, allies={[4]=true}, t={personality={}}}
        militia.on_events(m, {{kind="died", type=kind, unit=99, killer=killer}}, 1000)
        return m.worker_towers ~= nil
    end
    assert(noted("citizen", 4) and noted("female_citizen", 4))
    assert(not noted("citizen", 5) and not noted("citizen", 6))
    assert(not noted("citizen", nil) and not noted("citizen", 7))
    assert(not noted("inf04_short_sword", 4))
end

if arg[4] == "recall" then
    package.loaded["classic_lua.resource"] = R
    local militia = dofile(root .. "/militia.lua")
    local m, count = {}, 0
    local rm = R.state(m)
    rm.lists.stone = {1, 2, 3, 4}
    local units = {
        {action="gather", x=15, y=19},
        {action="move", x=16, y=20},
        {action="idle", x=17, y=20, inside=50},
        {action="build", x=19, y=20},
    }
    ai = {
        units = function(q)
            assert(q.category == "citizen")
            return {1, 2, 3, 4}
        end,
        unit = function(id) return units[id] end,
        reach = function(x) return x ~= 19 end,
        move = function(ids, x, y, options)
            assert(#ids == 1 and ids[1] == 1 and x == 1 and y == 2 and options.forced)
            count = count + 1
        end,
    }
    R.note_tower(m, tower, 0)
    R.note_tower(m, {x=21, y=20, range=550}, 0)
    militia.flee({time=100, town_x=20, town_y=20}, m)
    assert(count == 0)
    militia.flee({time=200, town_x=1, town_y=2}, m)
    assert(count == 1 and rm.lists.idle[1] == 1 and #rm.lists.stone == 3)
    militia.flee({time=120000, town_x=1, town_y=2}, m)
    assert(count == 1 and #m.worker_towers == 0)
end
