-- Test-only deployment helpers shared by the two island fixtures.
local function water(x, y)
    local t = ai.test_tile(x, y)
    return t and t.sea > 0 and t.sea
end

local function land(x, y)
    local t = ai.test_tile(x, y)
    if t and t.continent > 0 and t.terrain ~= 1 and t.terrain ~= 9 and t.terrain ~= 10 and t.terrain ~= 12 then
        return t.continent
    end
end

-- Find a strip of coast with room for the initial formation.
local function coast(x, y, dx, dy, width)
    local sea = water(x + dx, y + dy)
    if not sea then return end
    for i = -width, width do
        local u, v = x - i * dy, y + i * dx
        for j = 0, 6 do
            if not land(u - j * dx, v - j * dy) then return end
        end
        for j = 1, 3 do
            if water(u + j * dx, v + j * dy) ~= sea then return end
        end
    end
    return sea
end

local function site(player, width)
    local x, y = ai.test_town(player)
    if not x then return end
    local home = ai.test_tile(x, y).continent
    for sweep = 0, 30 do
        local offset = (sweep % 2 == 0 and -1 or 1) * ((sweep + 1) // 2)
        for _, dir in ipairs({{1,0},{-1,0},{0,1},{0,-1}}) do
            local dx, dy = dir[1], dir[2]
            for r = 5, 40 do
                local u, v = x - offset * dy + r * dx, y + offset * dx + r * dy
                if water(u, v) then
                    u, v = u - dx, v - dy
                    if r >= 13 and land(u, v) == home then
                        local sea = coast(u, v, dx, dy, width)
                        if sea then return {x=u, y=v, dx=dx, dy=dy, sea=sea, home=home} end
                    end
                    break
                end
            end
        end
    end
end

local function put(s, name, depth, across)
    local x, y = s.x + s.dx * depth - s.dy * across, s.y + s.dy * depth + s.dx * across
    assert(ai.test_spawn(name, x, y, 1), "could not deploy " .. name)
end

return {site=site, put=put}
