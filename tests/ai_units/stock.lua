-- TEST ONLY. Check a fresh balance after a successful command within a single AI step.
local P = {}
function P.step(view, memory)
    if memory.paid then return {} end
    local before = assert(ai.stock())
    local keys = {"food", "wood", "stone", "gold", "iron"}
    for _, k in ipairs(keys) do
        assert(math.type(before[k]) == "integer" and view.stock[k] == before[k], k)
    end
    local edit = ai.stock()
    edit.food = -1
    assert(ai.stock().food == before.food and before.food > 0)
    local producer = assert(ai.units{type={"b_town_center", "b_capitol"}, built=true}[1])
    local cost = assert(ai.class("citizen").cost)
    local code, reason, n = ai.train(producer, "citizen", 1)
    assert(code == "ok" and n == 1, tostring(reason))
    local after = ai.stock()
    assert(after.food < before.food)
    for _, k in ipairs(keys) do
        assert(before[k] == view.stock[k] and after[k] == before[k] - (cost[k] or 0), k)
    end
    memory.paid = true
    print("stock.check passed")
    return {}
end
return P
