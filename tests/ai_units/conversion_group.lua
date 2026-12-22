-- Run with seed 2, two computers, the next engine, EE_AI_NEXT_SCRIPT=conversion_group
-- and EE_AI_TEST_SPAWN=1. The witness keeps the converted soldier in sight.
local G = require("lib.groups")
local M = {}
local CLASS = "inf01_clubman"

function M.step(view, mem)
    if view.time < 15000 or mem.done then return {} end
    if view.player == 2 then
        local x, y = view.town_x, view.town_y
        if not mem.spawned and x >= 0 then
            assert(ai.test_spawn("priest", x + 4, y))
            assert(ai.test_spawn(CLASS, x + 7, y + 1, 3))
            assert(ai.test_spawn(CLASS, x + 8, y + 1, 3))
            mem.spawned = true
        elseif mem.spawned and view.time >= 18500 then
            local ids = ai.units{type = "priest"}
            local target = ai.seen{player = 3, type = CLASS, near = {x + 4, y, 6}}[1]
            assert(target and ai.attack(ids, target) == "ok")
            mem.done = true
        end
    elseif view.player == 3 then
        local g = G.role(mem, "witness")
        if not g then
            local x, y = ai.test_town(2)
            local ids = ai.units{type = CLASS, near = {x + 7, y, 4}}
            if #ids < 2 then
                assert(view.time < 22000, "missing test soldiers")
                return {}
            end
            g = G.create(mem, {role = "witness", task = "defend", manual = true})
            g.state = "moving"
            G.add(mem, g, ids)
            ai.stance(ids, 1)
            ai.stop(ids)
            assert(#g.units == 2)
            mem.first, mem.second = g.units[1], g.units[2]
        end
        local first, second = ai.unit(mem.first), ai.unit(mem.second)
        G.step(view, mem)
        if first and second and first.player ~= second.player then
            local mine, other = first, second
            if first.player == 2 then mine, other = second, first end
            print(string.format("conversion.check mine=%d other=%d size=%d lost=%d", mine.id, other.id, #g.units, g.lost))
            assert(mine.player == 3 and other.player == 2)
            assert(#g.units == 1 and g.units[1] == mine.id and g.lost == 1)
            assert(g.cx == mine.x and g.cy == mine.y and g.strength == mine.hp * mine.attack)
            mem.done = true
            print("conversion.pass")
        end
        assert(view.time < 70000 or mem.done, "expected a visible conversion")
    end
    return {}
end

return M
