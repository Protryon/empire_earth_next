-- Test-only Classic overlay. One click, no follow-up commands or other AI.
local M = {}
local config = require("path_fixture")
local mode = config.mode

function M.init(view, memory)
    ai.reflex{militia = false, danger = false}
end

-- ai.reach accepts nearby land, even at the edge of a body of water.
-- In exact mode require the actual region of each tile as well.
local function connected(u, x, y)
    local land = ai.tile(u.x, u.y).continent
    for dx = -2, 2 do
        for dy = -2, 2 do
            if config.exact then
                local tile = ai.tile(x + dx, y + dy)
                if not tile or not land or land == 0 or tile.continent ~= land then
                    return false
                end
            end
            if not ai.reach(u.x, u.y, x + dx, y + dy) then
                return false
            end
        end
    end
    return true
end

local function target(u)
    local a, b = config.distance, (config.distance * 707 + 500) // 1000
    for _, d in ipairs({{a,0}, {-a,0}, {0,a}, {0,-a}, {b,b}, {-b,b}, {b,-b}, {-b,-b}}) do
        local x, y = u.x + d[1], u.y + d[2]
        if connected(u, x, y) then
            return x, y
        end
    end
end

function M.step(view, memory)
    if memory.done then return {} end
    if not memory.ids then
        local ids = ai.units{category = "citizen"}
        local x, y = target(ai.unit(ids[1]))
        if not x then
            print("PF skip")
            memory.done = true
            return {}
        end
        memory.ids = mode == "solo" and {ids[1]} or ids
        local code, reason, n = ai.move(memory.ids, x, y, {forced = true, formation = mode == "formation"})
        print(string.format("PF order %s %d %d %d %s %d", mode, x, y, #memory.ids, code, n))
        memory.start = view.time
    end
    local line = "PF sample " .. (view.time - memory.start)
    for _, id in ipairs(memory.ids) do
        local u = ai.unit(id)
        line = line .. string.format(" %d:%d:%d", id, u and u.x or -1, u and u.y or -1)
    end
    print(line)
    if view.time - memory.start >= 120000 then memory.done = true end
    return {}
end

return M
