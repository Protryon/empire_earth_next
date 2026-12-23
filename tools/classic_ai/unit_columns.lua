-- Match ai.get for tests that already supply a fixture's ai.unit.
-- Keep the input indexes even when a unit or one of its fields is missing.
return function(ids, fields)
    local columns = {}
    for _, field in ipairs(fields) do columns[field] = {} end
    for i, id in ipairs(ids) do
        local unit = ai.unit(id)
        if unit then
            for _, field in ipairs(fields) do columns[field][i] = unit[field] end
        end
    end
    return columns
end
