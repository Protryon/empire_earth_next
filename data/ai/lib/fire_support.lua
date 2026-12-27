-- A local firing line, from visible soldiers only. Army candidates
-- wrap each record in .u. The worker defense uses the records directly.
local M = {RADIUS = 8, RANGE = 400}

-- Weapon ranges and precise positions are in hundredths of a tile.
function M.distance2(a, b)
    local dx = (a.px or 100*a.x) - (b.px or 100*b.x)
    local dy = (a.py or 100*a.y) - (b.py or 100*b.y)
    return dx*dx + dy*dy
end

-- Both callers supply the nearest enemies first. Count the shooters
-- around that front, including those behind a melee escort.
function M.line(visible, minimum)
    if #visible < minimum then return end
    local front, guns, reach, counts = nil, 0, 0, {}
    for _, entry in ipairs(visible) do
        local u = entry.u or entry
        if u.category == "soldier" and not u.inside and (u.attack or 0) > 0 then
            front = front or u
            if (u.range or 0) >= M.RANGE and M.distance2(u, front) <= (100*M.RADIUS)^2 then
                guns, reach = guns + 1, math.max(reach, u.range)
                counts[u.type] = (counts[u.type] or 0) + 1
            end
        end
    end
    if guns >= minimum then
        return {front=front, guns=guns, reach=reach, counts=counts, minimum=minimum, exposed={}}
    end
end

-- A halberdier takes 170% from musket fire. A cuirassier takes 100%.
-- Check each class pair once per assessment, using the live rules.
function M.exposed(line, u)
    if not line or (u.range or 0) >= 150 then return false end
    if line.exposed[u.type] == nil then
        local n = 0
        for _, name in ipairs(ai.keys(line.counts)) do
            if ai.damage(name, u.type) > 100 then n = n + line.counts[name] end
        end
        line.exposed[u.type] = n >= line.minimum
    end
    return line.exposed[u.type]
end

return M
