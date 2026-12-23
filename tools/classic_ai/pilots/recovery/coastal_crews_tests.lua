-- Exercise a naval strike and the following land recall through the live handlers.
package.path = "data/ai/?.lua;" .. package.path
local ERA = require("lib.era")
local units = {}
package.loaded["classic_lua.resource"] = {
    RES = {"wood"},
    d2 = function(x, y, a, b) return (x - a)^2 + (y - b)^2 end,
    unit = function(id) return units[id] end,
    state = function(m) return m.rm end,
    add_idle_batch = function() end,
}
local M = dofile(assert(arg[1]))

local function strike(test, expected)
    local victim = test.victim or "boat"
    local memory = {
        me=1, town_x=test.home and 20 or 45, town_y=10, cp={era=test.era or ERA.copper},
        t={deathmatch=test.dm, personality={naval_flee=true}},
        rm={lists={wood={3,4,5,6,7,8,9},gold={},iron={}}},
    }
    units[1] = {id=1, player=1, type="fishing", category=victim, x=20, y=10}
    units[2] = {id=2, player=2, type="frigate", category="ship", x=14, y=10, range=test.range or 600}
    local result = {}
    ai = {
        unit = function(id) return units[id] end,
        units = function() return {1} end,
        get = function()
            -- 3 and 4 are on the far side, 5 is within four of the boat,
            -- 6 is inside the ship's range, 7 is just outside the boat's
            -- zone, 8 is garrisoned, and 9 is five tiles from both.
            return {x={25,28,24,13,11,16,17}, y={10,10,10,10,10,10,14},
                category={"citizen","citizen","citizen","citizen","citizen","citizen","citizen"},
                inside={[6]=1}}
        end,
        move = function(ids, x, y, options)
            assert(options.forced and x==memory.town_x and y==memory.town_y)
            result[#result+1] = table.concat(ids, ",")
        end,
    }
    M.on_events(memory, {{kind="attacked", unit=1, attacker=2}}, 0)
    local zones = assert(memory.rm.danger)
    for _, v in pairs(zones[1]) do
        assert(type(v) ~= "number" or math.type(v) == "integer", "non-integer danger memory")
    end
    if test.legacy then zones[1] = {x=20, y=10, t=0} end
    if test.other then zones[2] = {x=29, y=10, t=0, flee_radius2=16} end
    M.flee({time=900, town_x=memory.town_x, town_y=10}, memory)
    assert(table.concat(result, " ") == expected, "expected retreat " .. expected .. ", got " .. table.concat(result, " "))
end

strike({}, "5,6,9")
strike({range=300}, "5,6,9")
strike({range=299}, "5,6")
strike({other=true}, "3,4,5,6,9")
strike({home=true}, "5")
strike({range=0}, "3,4,5,6,9")
strike({victim="citizen"}, "3,4,5,6,9")
strike({dm=true}, "3,4,5,6,9")
strike({era=ERA.stone}, "3,4,5,6,9")
strike({legacy=true}, "3,4,5,6,9")
print("Checked coastal recalls, overlapping zones and saved integer fields")
