    -- Game three map. Read the queues and nearby recruits once per step.
    if view.time >= 4627000 and view.time <= 4770000 then
        for _, id in ipairs(ai.units{type="b_barracks", built=true}) do
            local b = ai.unit(id)
            local nearby = {}
            for _, who in ipairs(ai.units{type={"inf02_spearman","inf03_maceman"}, near={b.x,b.y,6}}) do
                local u = ai.unit(who)
                nearby[#nearby+1] = string.format("%d:%s:%d,%d", who, u.type, u.x, u.y)
            end
            print(string.format("classic_lua queue.recruits id=%d x=%d y=%d current=%s queue=%d units=%s",
                id, b.x, b.y, tostring(b.producing), b.queue, table.concat(nearby, "/")))
        end
    end
