-- Select the destination of a Classic army landing. Only the player's
-- sightings may veto a site. A weak but armed beach can still kill a
-- transport before its passengers can fight.
local M = {}
local N = require("lib.navy")
local siege = require("lib.tactics").SIEGE
local SUBMARINE = 0x15

-- Do not use the first point inland blindly. The beach can be
-- clear while the road into the town is covered by several towers.
function M.rally(zone)
    if not zone.rx then return end
    local G = require("lib.groups")
    local fire = G.defences_near(zone.x, zone.y, 30, 2)
    if not G.defended(fire, zone.rx, zone.ry) then return end
    local ox, oy, best = zone.rx, zone.ry
    zone.rx, zone.ry = nil, nil
    for d = 1, 5 do
        for _, side in ipairs({0, 2, -2, 4, -4, 6, -6}) do
            local x = zone.x + d*zone.dx - side*zone.dy
            local y = zone.y + d*zone.dy + side*zone.dx
            local dist = d*d + side*side
            if (not best or dist < best) and not G.defended(fire, x, y) then
                local t = ai.tile(x, y)
                if t and t.terrain and t.terrain ~= 1 and t.terrain ~= 10
                        and t.terrain ~= 9 and t.terrain ~= 12 and N.same_island(x,y,zone.x,zone.y) then
                    zone.rx, zone.ry, best = x, y, dist
                end
            end
        end
    end
    print(string.format("classic_lua embark.rally from=%d,%d at=%d,%d cover=%d",
        ox, oy, zone.rx or -1, zone.ry or -1, #fire))
end

function M.launch(ids, x, y)
    if #ids ~= 2 then return false end
    for _, id in ipairs(ids) do
        local plane = ai.unit(id)
        if not plane or plane.player ~= ai.me() or not plane.inside then return false end
    end
    local code, _, sent = ai.move(ids, x, y, {forced=true})
    return code == "ok" and (sent or 2) == 2
end

-- Keep the relief pair parked. The scouts already airborne can
-- engage an interceptor without launching every fighter at the base.
function M.patrol(wing, x, y, now)
    if now < (wing.check or 0) then return end
    wing.check = now + 3000
    local threats = ai.seen{enemy=true, category="air", near={x,y,14}}
    for _, id in ipairs(wing.units) do
        local u = ai.unit(id)
        if u and not u.inside and u.player == ai.me() then
            for _, foe in ipairs(threats) do
                local v = ai.unit(foe)
                if v and not v.inside and ai.can_hurt(u.type, v.type) then
                    if u.action ~= "attack" or u.target ~= foe then ai.attack({id}, foe) end
                    break
                end
            end
        end
    end
end

function M.batteries(target, margin)
    local guns, seen = {}, {}
    for _, t in ipairs(ai.memory{buildings=true, armed=true, enemy=true}) do
        if not seen[t.type] then
            local c = ai.class(t.type)
            -- Allow for the hull, the tower footprint and upgrades.
            local range = c and ((c.range or 0) + 99) // 100 or 0
            seen[t.type] = range > 0 and ai.can_hurt(t.type, target) and range + (margin or 3) or 0
        end
        if seen[t.type] > 0 then
            local r = seen[t.type]
            guns[#guns+1] = {x=t.x,y=t.y,r=r,r2=r*r,id=t.id,type=t.type}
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
    local guns = M.batteries(ship.type)
    local function safe(x,y)
        for _, gun in ipairs(guns) do
            local dx, dy = x-gun.x, y-gun.y
            if dx*dx+dy*dy <= gun.r2 then return false, gun end
        end
        return true
    end
    local x, y = L.site_x, L.site_y
    local clear, tower = safe(x,y)
    if clear then L.blocker = nil return end
    local changed = N.divert(L, safe)
    local prev = L.blocker
    if changed then L.blocker = nil else
        L.blocker = {id=tower.id, type=tower.type, x=tower.x, y=tower.y, sea=L.sea}
    end
    if prev and not changed and prev.id == tower.id then return "blocked" end
    print(string.format("classic_lua army.shore id=%d phase=%s from=%d,%d gun=%d to=%d,%d",
        id,L.state,x,y,tower.id,changed and L.site_x or -1,changed and L.site_y or -1))
    return changed and "divert" or "blocked"
end

-- Screen the approach for submarines. A destroyer can see a
-- contact before it reaches the beach. Fight on the approach
-- instead of moving through it.
function M.screen(wing, L, now)
    if now < (wing.review or 0) then return end
    wing.review = now + 3000
    local x,y = L.water_x,L.water_y
    for _, id in ipairs(wing.units) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and not u.inside then
            local best, range
            for _, enemy in ipairs(ai.seen{category="ship",enemy=true,armed=true,near={u.x,u.y,13}}) do
                local t = ai.unit(enemy)
                if t and ai.class(t.type).ai_kind == SUBMARINE and ai.can_hurt(u.type,t.type) then
                    local d = (u.x-t.x)^2 + (u.y-t.y)^2
                    if not range or d < range then best,range = enemy,d end
                end
            end
            if best then
                if u.action ~= "attack" or u.target ~= best then
                    local ok = ai.attack({id},best)
                    print(string.format("classic_lua embark.screen id=%d unit=%d sub=%d code=%s",
                        wing.objective,id,best,ok))
                end
            elseif (u.x-x)^2+(u.y-y)^2 > 36 and (u.action ~= "move" or wing.x ~= x or wing.y ~= y) then
                ai.move({id},x,y,{forced=true})
            end
        end
    end
    wing.x, wing.y = x,y
end

-- Put the assigned escort in anti-air range of the landing before
-- calling in a transport. Never chase an aircraft away from the site.
function M.guard(escort, L, now)
    if now < (escort.next_guard or 0) then return end
    escort.next_guard = now + 3000
    local x, y = L.water_x, L.water_y
    local nearby = ai.seen{enemy=true, category="air", near={x,y,12}}
    local moving, ready = {}, 0
    for _, id in ipairs(escort.units) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and not u.inside then
            local dx, dy = x-u.x, y-u.y
            local target
            if dx*dx + dy*dy <= 64 then
                ready = ready + 1
                for _, foe in ipairs(nearby) do
                    local v = ai.unit(foe)
                    if v and ai.can_hurt(u.type, v.type) then target = foe break end
                end
            end
            if target then
                if u.action ~= "attack" or u.target ~= target then ai.attack({id}, target) end
            elseif dx*dx + dy*dy > 36 and (u.action ~= "move" or x ~= escort.gx or y ~= escort.gy) then
                moving[#moving+1] = id
            end
        end
    end
    if #moving > 0 then ai.move(moving, x, y, {forced=true}) end
    if escort.cover ~= ready or escort.gx ~= x or escort.gy ~= y then
        print(string.format("classic_lua embark.cover group=%d at=%d,%d ready=%d sent=%d", escort.id, x, y, ready, #moving))
    end
    escort.cover, escort.gx, escort.gy = ready, x, y
end

-- The defenders may not appear until they see the troops. Ask
-- for fire on a visible anti-tank gun or artillery piece near the
-- formation. Keep a target while it remains in sight and in reach
-- of the troops. Never send the navy inland after a contact.
function M.counterfire(g)
    local beach, x, y = g.landing, g.cx, g.cy
    if not beach or not beach.sea or g.crossing or not x or #g.units == 0
            or (beach.sx-x)^2 + (beach.sy-y)^2 > 20^2 then return end
    local target, score
    for _, id in ipairs(ai.seen{enemy=true, category="soldier", armed=true, near={x,y,15}}) do
        local u = ai.unit(id)
        if u and not u.inside and u.hp > 0 and (u.type:match("^gun_at") or siege[u.type]) then
            local weight = (u.x-x)^2 + (u.y-y)^2
            if beach.counter == id then weight = -1 end
            if not score or weight < score then target, score = u, weight end
        end
    end
    beach.counter = target and target.id
    if target then
        return {x=target.x,y=target.y,id=target.id,type=target.type,sea=beach.sea,mobile=true}
    end
end

-- Find the nearest explored water on the requested arc. The same
-- search serves submarine firing positions and surface assembly.
function M.station(u, gun, outer, inner)
    local best, sx, sy
    for _, d in ipairs({{10,0},{7,7},{0,10},{-7,7},{-10,0},{-7,-7},{0,-10},{7,-7},
                       {9,4},{4,9},{-4,9},{-9,4},{-9,-4},{-4,-9},{4,-9},{9,-4}}) do
        for r=outer,inner,-4 do
            local x, y = gun.x+d[1]*r//10, gun.y+d[2]*r//10
            local t = ai.tile(x,y)
            if t and t.sea == gun.sea and (t.terrain == 1 or t.terrain == 10) then
                local value = (x-u.x)^2+(y-u.y)^2
                if not best or value < best then sx,sy,best = x,y,value end
            end
        end
    end
    return sx, sy
end

function M.shoot(sub, gun, now)
    if now < (sub.next_salvo or 0) and sub.aim == gun.id then return end
    local same = sub.aim == gun.id
    sub.next_salvo, sub.aim = now + 9000, gun.id
    -- A building may disappear before its last sighting expires.
    -- After a refusal, wait for sight of the target before retrying.
    if same and sub.code == "refused" and not ai.unit(gun.id) then return end
    if not same then sub.code, sub.firing = nil, nil end
    local ready = {}
    for _, id in ipairs(sub.units) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and not u.inside and ai.can_hurt(u.type, gun.type) then
            local range = (u.range or 0)//100
            local distance = (gun.x-u.x)^2 + (gun.y-u.y)^2
            local go = not (same and u.action == "move") and distance > (range-1)^2
            local sx, sy
            if go then sx,sy=M.station(u,gun,range-2,14) end
            if sx then
                ai.move({id},sx,sy,{forced=true})
            elseif distance <= (range-1)^2 and (u.action ~= "attack" or u.target ~= gun.id) then
                ready[#ready+1] = id
            elseif go and not gun.mobile then
                ready[#ready+1] = id
            end
            if sx then
                print(string.format("classic_lua embark.gun id=%d unit=%d gun=%d range=%d move=%d,%d",
                    sub.objective, id, gun.id, range, sx, sy))
            end
        end
    end
    if #ready == 0 then return end
    local code = ai.attack(ready, gun.id)
    if same and sub.code == code and sub.firing == #ready then return end
    sub.code, sub.firing = code, #ready
    print(string.format("classic_lua embark.salvo id=%d gun=%d type=%s n=%d code=%s",
        sub.objective, gun.id, gun.type, #ready, code))
end

return M
