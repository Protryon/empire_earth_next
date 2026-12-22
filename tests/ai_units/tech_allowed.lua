-- TEST ONLY. Prehistoric, standard tech tree. These two buildings appear
-- in the tree even though the player cannot order them directly.
local P = {}

function P.step(view, memory)
    if memory.checked then return {} end
    memory.checked = true
    for _, id in ipairs({"missing", -1, 2147483647, 4294968603}) do
        assert(ai.tech_allowed(id) == false, "invalid technology accepted")
    end
    assert(ai.tech_allowed(nil) == false)
    local restricted, storage = 0, 0
    for _, t in ipairs(ai.techs{epoch = 0}) do
        if t.name == "b_town_center" or t.name == "b_capitol" then
            assert(t.available and not ai.tech_allowed(t.id))
            restricted = restricted + 1
        elseif t.id == 1307 or t.id == 1308 then
            assert(ai.tech_allowed(t.id))
            storage = storage + 1
        end
    end
    assert(restricted == 2 and storage == 2)
    print("tech_allowed.check passed")
    return {}
end

return P
