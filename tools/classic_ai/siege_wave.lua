-- Test attacker for siege_probe.py. Classic in seat 2 plays normally.
local M = {}
local foot, horse, guns, offset, escort = WAVE
local siege, spear = "gun_siege04_catapult", "inf02_spearman"

function M.init()
    ai.reflex{militia = false, danger = false}
end

function M.step(view, memory)
    if view.time < 20000 then return {} end
    if not memory.start then
        local x, y = ai.test_town(2)
        assert(x, "missing defender's town")
        memory.start, memory.x, memory.y = view.time, x, y
        for i = 1, foot do assert(ai.test_spawn(spear, x - 2 + i % 3, y + 4 + i // 3, 2)) end
        for i = 1, horse do assert(ai.test_spawn("cav03_horseman", x - 3, y + i, 2)) end
        for i = 1, guns do assert(ai.test_spawn(siege, x + offset, y + i - 1, 1)) end
        for i = 1, escort do assert(ai.test_spawn(spear, x + offset - 3, y + i % 4 - 1, 1)) end
        return {}
    end
    local ids = ai.units{type = siege}
    if not memory.deployed then
        assert(#ids == guns, "wrong number of Catapults")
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
            ai.move(ids, memory.x + 6, memory.y)
        end
    end
    return {}
end

function M.micro() return {} end
return M
