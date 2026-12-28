-- One farm crew can return to an existing guard tower after an
-- outnumbered home alarm. Use the same hit and step as ordinary play.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local C = require("classic_lua.tune").C
local M = require("classic_lua.militia")
local R = require("classic_lua.resource")

local view = {era=ERA.copper, time=3838000, town_x=47, town_y=82}
local units, people, foes = {}, {}, {}
for id=1,14 do
    people[id] = id
    units[id] = {id=id, type=C.citizen, player=1, category="citizen", action="gather",
                 held="lua", x=44, y=63, hp=60, attack=1, target=50}
end
units[2].target, units[3].action, units[4].x = 51, "build", 49
units[5].inside, units[6].held, units[7].target = 20, "engine", 52
units[50], units[51], units[52] = {type=C.farm}, {type="forage", kind="food"}, {kind="iron"}
units[60] = {x=43, y=70, attack=10, type="b_aa13_missile_tower"}
units[61] = {x=46, y=78, attack=20, type="b_guard_tower_copper"}
units[62] = {x=45, y=65, attack=20, type="b_guard_tower_copper"}
for i=1,6 do
    foes[i] = 70+i
    units[70+i] = {id=70+i, type="spear", player=2, category="soldier",
                   x=44, y=60, hp=180, attack=20}
end

local memory, moves, clear, connected, complete
local function reset()
    memory = {me=1, t={personality={militia=true}}, cp={era=view.era},
              town_x=view.town_x, town_y=view.town_y,
              dispatch={time=view.time, alert=view.time+24000, logs={}}}
    R.state(memory)
    moves, clear, connected, complete = {}, true, true, true
end
R.unit = function(id) return units[id] end
R.travel_clear = function(m, worker, site, kind, inspect)
    assert(m == memory and kind == "return" and inspect and site.x == 46 and site.y == 78)
    return clear and worker.id ~= 8
end
ai = {
    unit = R.unit,
    get = dofile("tools/classic_ai/unit_columns.lua"),
    units = function(q)
        if q.category == "building" then
            assert(q.built)
            return {60, 61, 62}
        end
        return q.category == "citizen" and people or {}
    end,
    seen = function() return foes end,
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids+1] = id end
        table.sort(ids)
        return ids
    end,
    reach = function() return connected end,
    move = function(ids, x, y, opts)
        assert(x == 46 and y == 78 and opts.forced)
        moves[#moves+1] = table.concat(ids, ",")
        return "ok", "none", complete and #ids or #ids-1
    end,
}
local function hit(t)
    M.on_events(memory, {{kind="attacked", unit=1, attacker=71}}, t or view.time)
end
local function step()
    R.begin_step(view)
    M.flee(view, memory)
end

reset()
hit()
assert(memory.militia.home_evacuation == view.time and #moves == 0)
step()
assert(#moves == 1 and moves[1] == "1,9,10,11,12,13")
assert(memory.militia.farm_return == view.time)
assert(not memory.dispatch.wood_return)
step()
assert(#moves == 1)
local function later(ms)
    view.time = view.time + ms
    memory.dispatch.time, memory.dispatch.alert = view.time, view.time+24000
    hit()
    step()
end
later(295000)
assert(#moves == 1)
later(5000)
assert(#moves == 2)

-- A single farmer keeps working. The town alarm stays active, and a
-- second worker can make the crew eligible on the next alarm.
reset()
for i=9,14 do units[i].target = 51 end
hit()
step()
assert(#moves == 0 and not memory.militia.farm_return)
assert(memory.militia.home_evacuation == view.time)
units[9].target = 50
later(5000)
assert(#moves == 1 and moves[1] == "1,9")
for i=10,14 do units[i].target = 50 end

-- Keep the alarm even when the player step declines the move.
for _, change in ipairs({
    function() memory.dispatch.alert = nil end,
    function() connected = false end,
    function() clear = false end,
    function() memory.t.deathmatch = true end,
    function() units[61].attack = 0 end,
}) do
    reset()
    change()
    hit()
    step()
    assert(#moves == 0 and not memory.militia.farm_return)
    assert(memory.militia.home_evacuation == view.time)
end
units[61].attack = 20
reset()
hit(view.time - 4000)
step()
assert(#moves == 0)
reset()
complete = false
hit()
step()
assert(#moves == 1 and not memory.militia.farm_return)
print("Classic home farm shelter ok")
