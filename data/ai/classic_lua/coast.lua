-- Select the destination of a Classic army landing. Only the player's
-- sightings may veto a site. A weak but armed beach can still kill a
-- transport before its passengers can fight.
local M = {}
local N = require("lib.navy")

local function batteries(target)
    local guns, seen = {}, {}
    for _, t in ipairs(ai.memory{buildings=true, armed=true, enemy=true}) do
        if not seen[t.type] then
            local c = ai.class(t.type)
            -- Allow for the hull, the tower footprint and upgrades.
            local range = c and ((c.range or 0) + 99) // 100 or 0
            seen[t.type] = range > 0 and ai.can_hurt(t.type, target) and (range+3)^2 or 0
        end
        if seen[t.type] > 0 then
            guns[#guns+1] = {x=t.x,y=t.y,r2=seen[t.type],id=t.id}
        end
    end
    return guns
end

-- Ask for a new site on the same island when the landing is exposed.
-- Do not change course after the first unload order.
function M.check(L, now, id)
    if not L.site_x or L.state == "unload" or now < (L.check_after or 0) then return end
    L.check_after = now + 3000
    local ship = ai.unit(L.ships[1])
    if not ship then return end
    local guns = batteries(ship.type)
    local function safe(x,y)
        for _, gun in ipairs(guns) do
            local dx, dy = x-gun.x, y-gun.y
            if dx*dx+dy*dy <= gun.r2 then return false, gun.id end
        end
        return true
    end
    local x, y = L.site_x, L.site_y
    local clear, tower = safe(x,y)
    if clear then return end
    local changed = N.divert(L, safe)
    print(string.format("classic_lua army.shore id=%d phase=%s from=%d,%d gun=%d to=%d,%d",
        id,L.state,x,y,tower,changed and L.site_x or -1,changed and L.site_y or -1))
    return changed and "divert" or "blocked"
end

return M
