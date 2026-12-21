    if view.time >= (memory.report_ores or 0) then
        memory.report_ores = view.time + 60000
        memory.seenpatch = memory.seenpatch or {}
        local function record(id)
            if not memory.seenpatch[id] then
                local u = ai.unit(id)
                if u then
                    print(string.format("classic_lua mapsites id=%d kind=%s type=%s pos=%d,%d",id,tostring(u.kind),u.type,u.x,u.y))
                    memory.seenpatch[id] = true
                end
            end
        end
        for _, kind in ipairs({"gold","iron","stone"}) do
            for _, id in ipairs(ai.resources{kind=kind}) do record(id) end
        end
        for _,id in ipairs({228,231,232,239,266,300,301,308,309,445,447,448,454})do record(id)end
        if view.time<60000 then print(string.format("classic_lua mapindex at=%d count=%d",view.time,#ai.resources{kind="iron"}))end
    end
