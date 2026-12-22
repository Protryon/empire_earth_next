-- Measurement fixture only. Small Continental, seed 256558855. Move to the
-- same bush, use the same builders, then start all six at minute three.
local M = {}
local x, y = ANCHOR

function M.init()
    ai.reflex{militia = false, danger = false}
end

function M.step(view, m)
    local ids = ai.units{category = "citizen"}
    if not m.began then
        assert(ai.train(ai.units{type = "b_capitol"}[1], "citizen", 1) == "ok")
        assert(ai.move(ids, 79, 77) == "ok")
        m.began = true
    end
    if #ids == 6 and not m.patch then
        for _, id in ipairs(ai.resources{kind = "food"}) do
            local u = ai.unit(id)
            if u and u.type == "res_forage_bush" and u.x == 79 and u.y == 79 then
                assert(ai.build(ids, "b_town_center", x, y) == "ok")
                m.patch = id
                break
            end
        end
    end
    if view.time < 180000 then
        return {}
    end
    if not m.started then
        local centers = ai.units{type = "b_town_center", built = true}
        assert(#centers == 1 and #ids == 6 and m.patch)
        local center = ai.unit(centers[1])
        assert(center.x == x and center.y == y)
        assert(ai.gather(ids, m.patch) == "ok")
        print(string.format("forage start store=%d bush=%d at=%d,%d", center.id, m.patch, x, y))
        m.started = true
    end
    if view.time >= (m.next or 0) then
        local moving = 0
        for _, id in ipairs(ids) do
            local u, last = ai.unit(id), m[id]
            if last and (last.x ~= u.x or last.y ~= u.y) then
                moving = moving + 1
            end
            m[id] = {x = u.x, y = u.y}
        end
        print(string.format("forage moved=%d workers=%d", moving, #ids))
        m.next = view.time + 1000
    end
    return {}
end

function M.micro() return {} end

return M
