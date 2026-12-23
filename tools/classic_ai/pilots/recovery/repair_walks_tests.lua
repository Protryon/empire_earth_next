-- Pass the installed module or one of the repair trials, plus its mode.
package.path = "data/ai/?.lua;" .. package.path
local C = dofile(assert(arg[1]))
local mode = assert(arg[2])
local ERA = require("lib.era")
local R = require("classic_lua.resource")
local function get_repair()
    for i = 1, math.huge do
        local name, fn = debug.getupvalue(C.update, i)
        assert(name, "missing repair_buildings")
        if name == "repair_buildings" then return fn end
    end
end
local repair = get_repair()
local view, memory, units, buildings, idle, tried, result
ai = {
    keys = function(t)
        local ids = {}
        for id in pairs(t) do ids[#ids + 1] = id end
        table.sort(ids)
        return ids
    end,
    unit = function(id) return units[id] end,
    units = function(query)
        if query.category == "building" then return buildings end
        assert(query.category == "citizen" and query.idle)
        return idle
    end,
    reach = function() return true end,
    repair = function(ids, target)
        tried[#tried + 1] = {worker = ids[1], target = target}
        return result
    end,
}
local function start(era)
    view = {time = 1000000, era = era or ERA.copper}
    memory = {civ = {}, rm = {}}
    units = {
        [1] = {id = 1, x = 11, y = 20}, [2] = {id = 2, x = 9, y = 20},
        [3] = {id = 3, x = 35, y = 20},
        [100] = {id = 100, x = 50, y = 20, hp = 1, hp_max = 1200,
                 type = mode == "walljobs" and "b_wall_copper" or "b_granary", built = false},
        [101] = {id = 101, x = 12, y = 20, hp = 20, hp_max = 200, type = "b_house", built = true},
    }
    idle, buildings, tried, result = {2, 1}, {100}, {}, "ok"
end
local function pass(ms)
    view.time = view.time + (ms or 31000)
    R.begin_step(view)
    tried = {}
    repair(view, memory)
    return #tried
end
local function walking()
    assert(pass() == 1 and tried[1].worker == 1)
    units[1].action, units[1].tx, units[1].ty = "move", 7, 60
    idle = {2}
end

if mode ~= "zonefix" then
    start()
    walking()
    assert(pass() == 0)
    -- The same worker is still available to help the nearby house.
    buildings = {100, 101}
    assert(pass() == 1 and tried[1].target == 101 and tried[1].worker == 2)
    buildings, idle = {100}, {3}
    assert(pass() == 1 and tried[1].worker == 3)

    start()
    walking()
    assert(pass(180001) == 1)
    start()
    walking()
    units[1] = nil
    assert(pass() == 1)
    start()
    walking()
    units[1].action, units[1].target = "gather", 10
    assert(pass() == 1)
    start()
    walking()
    units[1].action, units[1].target = "build", 100
    assert(pass() == (mode == "joinfix" and 0 or 1))
    if mode == "followfix" or mode == "joinfix" or mode == "frontbuild" or mode == "frontstore"
            or mode == "walljobs" then
        idle = {2}
        units[1].action, units[1].target = "move", nil
        assert(pass() == 0)
    end

    if mode == "walljobs" then
        for _, class in ipairs({"b_gate_copper", "b_wall_copper", "b_guard_tower_copper", "b_granary", "b_house"}) do
            start()
            units[100].type = class
            walking()
            local wall = class == "b_wall_copper" or class == "b_gate_copper"
            assert(pass() == (wall and 0 or 1))
            units[100].built = true
            assert(pass() == 1)
        end
    elseif mode == "frontbuild" or mode == "frontstore" then
        for _, class in ipairs({"b_granary", "b_dock", "b_settlement", "b_capitol", "b_town_center", "b_house"}) do
            start()
            units[100].type = class
            walking()
            assert(pass() == 0)
            units[100].built = true
            assert(pass() == ((mode == "frontbuild" or class ~= "b_house") and 1 or 0))
        end
    end

    start()
    result = "refused"
    walking()
    result = "ok"
    assert(pass() == 1)
    start(ERA.stone)
    walking()
    assert(pass() == 1)
end

if mode == "walkzone" or mode == "zonefix" then
    start()
    memory.rm.danger = {{x = 50, y = 30}}
    assert(pass() == 0)
    idle = {3}
    assert(pass() == 1)
    memory.rm.danger = {}
    idle = {1}
    assert(pass() == 1)
end

start()
units[100].pending = true
assert(pass() == 0)
units[100].pending, units[100].type = false, "b_farm"
assert(pass() == 0)
print("Classic repair checks passed for " .. mode)
