-- Test attacker for siege_probe.py. Classic in seat 2 plays normally.
local M = {}
local foot, horse, guns, offset, escort = WAVE
local siege, spear = "gun_siege04_catapult", "inf02_spearman"

function M.init()
    ai.reflex{militia = false, danger = false}
end

-- A test spawn can put a Catapult in deep water or in a forest. The
-- continent lookup used by reach can snap to a nearby tile. Check the
-- exact tile as well, for both armies, before spawning any of them.
local function land(x, y, tx, ty)
    local t = ai.test_tile(x, y)
    return t and t.continent and t.continent > 0 and t.terrain ~= 1 and t.terrain ~= 10
        and t.terrain ~= 9 and t.terrain ~= 12 and ai.reach(tx, ty, x, y)
end

local function formation(tx, ty, dx, dy, side)
    local units = {}
    local function place(kind, along, across, player)
        local x = tx + along * dx - across * dy * side
        local y = ty + along * dy + across * dx * side
        if not land(x, y, tx, ty) then return false end
        units[#units+1] = {kind, x, y, player}
        return true
    end
    for i = 1, foot do if not place(spear, -2 + i % 3, 4 + i // 3, 2) then return end end
    for i = 1, horse do if not place("cav03_horseman", -3, i, 2) then return end end
    for i = 1, guns do if not place(siege, offset, i - 1, 1) then return end end
    for i = 1, escort do if not place(spear, offset - 3, i % escort - 1, 1) then return end end
    return units
end

local function prepare(memory)
    local x, y = ai.test_town(2)
    assert(x, "missing defender's town")
    memory.x, memory.y = x, y
    for _, dir in ipairs({{1,0}, {0,1}, {-1,0}, {0,-1}}) do
        for _, side in ipairs({1, -1}) do
            local units = formation(x, y, dir[1], dir[2], side)
            if units then
                memory.units = units
                memory.aim_x, memory.aim_y = x + 6 * dir[1], y + 6 * dir[2]
                print(string.format("siege.formation dx=%d dy=%d side=%d", dir[1], dir[2], side))
                return
            end
        end
    end
    error("no land formation at this town")
end

function M.step(view, memory)
    -- Pick the orientation on the initial map, before either town develops.
    if not memory.units then prepare(memory) end
    if view.time < DEPLOY_MS then return {} end
    if not memory.start then
        memory.start = view.time
        for _, u in ipairs(memory.units) do
            assert(land(u[2], u[3], memory.x, memory.y), "deployment tile no longer on land")
        end
        for _, u in ipairs(memory.units) do assert(ai.test_spawn(u[1], u[2], u[3], u[4])) end
        return {}
    end
    local ids = ai.units{type = siege}
    if not memory.deployed then
        assert(#ids == guns, "wrong number of Catapults")
        for _, id in ipairs(ids) do
            local u = ai.unit(id)
            assert(u and land(u.x, u.y, memory.x, memory.y), "Catapult outside the town's land region")
        end
        memory.deployed = true
        print("siege.wave ids=" .. table.concat(ids, ","))
        ai.take(ids)
        ai.stance(ids, 0)
    end
    if #ids == 0 then
        if not memory.done then
            memory.done = true
            print(string.format("siege.cleared ms=%d", view.time - memory.start))
        end
    elseif not memory.last or view.time - memory.last >= 7000 then
        memory.last = view.time
        local building = ai.seen{player = 2, category = "building", near = {memory.x, memory.y, 8}}[1]
        if building then
            ai.attack(ids, building)
        else
            ai.move(ids, memory.aim_x, memory.aim_y)
        end
    end
    return {}
end

function M.micro() return {} end
return M
