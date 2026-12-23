-- Per-unit binding check. Run with seed 2, two computers, the next
-- engine, EE_AI_NEXT_SCRIPT=powers and EE_AI_TEST_SPAWN=1.
local P = {}

function P.step(view, mem)
    if view.player ~= 2 or view.town_x < 0 or view.time < 15000 or mem.done then return {} end
    if not mem.start then
        local x, y = view.town_x, view.town_y
        assert(ai.test_spawn("prophet", x + 4, y))
        assert(ai.test_spawn("prophet", x + 6, y + 1, 3))
        assert(ai.test_spawn("citizen", x + 7, y, 3))
        mem.start = view.time
        return {}
    end

    local id = assert(ai.units{type = "prophet"}[1])
    local caster = assert(ai.unit(id))
    local enemy = assert(ai.seen{player = 3, type = "prophet", near = {caster.x, caster.y, 6}}[1])
    local worker = assert(ai.units{category = "citizen"}[1])
    local fields = ai.get({id, enemy, worker}, {"power", "power_max"})
    assert(caster.power >= 0 and caster.power <= caster.power_max)
    assert(fields.power[1] == caster.power and fields.power_max[1] == caster.power_max)
    for i, other in ipairs({enemy, worker}) do
        local u = assert(ai.unit(other))
        assert(u.power == nil and u.power_max == nil)
        assert(fields.power[i + 1] == nil and fields.power_max[i + 1] == nil)
    end

    if not mem.before then
        if view.time >= mem.start + 3000 and caster.power >= 100 then
            local target = assert(ai.seen{player = 3, category = "citizen", near = {caster.x, caster.y, 6}}[1])
            local u = assert(ai.unit(target))
            mem.before = caster.power
            assert(ai.cast({id}, "zzzfamine_leprosy", u.x, u.y) == "ok")
        end
    elseif caster.power < mem.before then
        print(string.format("powers charged before=%d after=%d max=%d", mem.before, caster.power, caster.power_max))
        mem.done = true
    end
    assert(mem.done or view.time - mem.start < 45000, "expected a successful cast and a power charge")
    return {}
end

return P
