-- The army proposes a crossing. Check both routes with the same
-- sightings. The decision to commit or to recall belongs to strategy.
local N = require("lib.navy")
local M = {}
local FIGHTER = "a_fighter12_f_15"
local SUBMARINE = 0x15
M.cruisers = {"s13_sagitarian_cruiser", "s10_cruiser"}
M.destroyers = {"s13_juggernaut_frigate", "s11_warrington", "s10_good_hope_frigate"}
M.batteries = {"s14_triton_submarine", "s12_trident_submarine"}

-- Closest point on the actual flight leg, including the departure
-- and the destination. Work in tiles and avoid division for short legs.
local function close(a, b, t, radius)
    local dx, dy, x, y = b.x-a.x, b.y-a.y, t.x-a.x, t.y-a.y
    local l, p = dx*dx+dy*dy, x*dx+y*dy
    if p >= l then x, y = x-dx, y-dy
    elseif p > 0 then
        local v = x*dy - y*dx
        return v*v <= radius*radius*l
    end
    return x*x+y*y <= radius*radius
end

local function envelope(info)
    local margin = info.category == "air" and 12 or 4
    return ((info.range or 0)+99)//100 + margin
end

local function protection(x, y)
    local n, close_in = 0, false
    for _, id in ipairs(ai.units{armed=true,near={x,y,14}}) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and not u.inside and ai.can_hurt(u.type, FIGHTER) then
            local c = ai.class(u.type)
            if c and (c.category == "ship" or c.category == "air") then
                n = math.min(2, n+1)
                local dx, dy = u.x-x, u.y-y
                if dx*dx+dy*dy <= 16 then close_in = true end
                if n >= 2 and close_in then break end
            end
        end
    end
    return n, close_in
end

-- A clear-looking beach in the fog is insufficient for aircraft.
-- Ignore an old mobile report after it has left the player's memory.
-- Permanent structures remain until the player sees the tile again.
function M.survey(home, zone, ship, aircraft, convoy)
    local t = ai.tile(zone.x, zone.y)
    local seen = t and t.visible or false
    local cover, near = protection(zone.x, zone.y)
    local risk = {visible=seen, cover=cover, near=near}
    local stats = {}
    for _, enemy in ipairs(ai.memory{armed=true, enemy=true}) do
        local name = enemy.type
        local c = stats[name]
        if not c then
            local info = ai.class(name) or {}
            c = {sea=ai.can_hurt(name, ship), air=ai.can_hurt(name, aircraft),
                radius=envelope(info)}
            stats[name] = c
        end
        if (c.sea or c.air) and close(home,zone,enemy,c.radius) then
            if c.air then risk.aa = risk.aa or name end
            if c.sea then risk.gun = risk.gun or name end
        end
    end
    if convoy then risk.gun = M.channel(convoy, ship, ai.time()) end
    risk.air = seen and not risk.aa and risk.cover >= 2
    risk.sea = not risk.gun
    return risk
end

-- A missile battery can protect the best landing for ships while
-- leaving another part of this island open to a helicopter flight.
-- This only nominates a site. Require a fresh survey to use it.
function M.air_beach(home, target, aircraft)
    local risk, ranges = {}, {}
    for _, enemy in ipairs(ai.memory{armed=true,enemy=true}) do
        local name = enemy.type
        if not ranges[name] then
            ranges[name] = ai.can_hurt(name, aircraft) and envelope(ai.class(name) or {}) or 0
        end
        if ranges[name] > 0 then risk[#risk+1] = enemy end
    end
    local x, y = N.beach(target, nil, function(dx, dy)
        local dest = {x=dx, y=dy}
        for _, foe in ipairs(risk) do
            if close(home, dest, foe, ranges[foe.type]) then return false end
        end
        return true
    end)
    if x and N.same_island(x,y,target.x,target.y) then return M.zone(x,y,target.x,target.y) end
end

-- Sight of the shore does not mean that submerged ships have
-- been spotted. If a screen is on its way, give it a chance to
-- reach the water first. Do not chase anti-air fire for a closer look.
function M.swept(risk)
    if risk.aa then return "contact" end
    if risk.cover >= 2 and risk.visible then
        if risk.gun then return "contact" end
        if risk.near then return "close" end
    end
end

-- The escort can turn for fuel while the first passengers are
-- disembarking. Complete the drop only if all remaining passengers
-- are already over the visible beach and no threat can engage them.
function M.finish_drop(flight, risk)
    if risk.air then return true end
    if not risk.visible or risk.aa or flight.state ~= "fly" then return false end
    -- A relief escort can cover the last part of the approach
    -- while the original pair returns to refuel.
    local radius = risk.cover > 0 and 14 or 8
    for _, craft in ipairs(flight.aircraft) do
        local u = ai.unit(craft.id)
        if u and u.player == ai.me() and (u.cargo or 0) > 0 then
            local dx, dy = u.x-flight.zone.x, u.y-flight.zone.y
            if dx*dx+dy*dy > radius * radius then return false end
        end
    end
    return true
end

-- Keep both parties together until departure. Once a ship starts
-- unloading, keep its landing intact if a later sighting grounds
-- the helicopters. Emergency recalls are latched for the trip.
function M.orders(flight, convoy, ship, aircraft, abort)
    local now = ai.time()
    local pending = convoy and convoy.state == "board"
    if abort or flight.state == "return" then
        flight.stand_down = true
    elseif not flight.stand_down and now >= (flight.verify or 0) then
        flight.verify = now + 3000
        local channel = pending and convoy.expedition and convoy
        local state = M.survey(flight.home, flight.zone, ship, aircraft, channel)
        local loading = flight.state == "board" or flight.state == "ready"
        -- A patrol refuelling while the passengers are still home
        -- can be replaced. No one crosses the water in the gap.
        if loading and (not convoy or pending) and not state.air and not state.aa
                and (not pending or state.sea) then
            flight.gap = flight.gap or now
            if now - flight.gap >= 90000 then
                flight.stand_down, flight.warning = true, "cover"
            end
        elseif not M.finish_drop(flight, state) or pending and not state.sea then
            flight.stand_down = true
            flight.warning = state.aa or (pending and state.gun) or "cover"
        else
            flight.gap = nil
        end
    end
    if flight.stand_down then return "recall", pending end
    if flight.gap then
        if pending then convoy.hold = "airlift" end
        return "hold"
    end
    if pending then
        if flight.state == "ready" then convoy.hold = nil else convoy.hold = "airlift" end
        return "hold"
    end
    return "go"
end

-- Use an explored point with a cardinal direction toward the objective.
-- A helicopter that cannot find a further inland tile can use the point.
function M.zone(x, y, tx, ty)
    local dx, dy = tx-x, ty-y
    if math.abs(dx) >= math.abs(dy) then dx, dy = dx >= 0 and 1 or -1, 0
    else dx, dy = 0, dy >= 0 and 1 or -1 end
    local rx, ry = x, y
    for i = 3, 11 do
        local nx, ny = x+i*dx, y+i*dy
        local t = ai.tile(nx,ny)
        if not t or not t.continent or t.continent == 0 or (t.sea or 0) ~= 0 or not N.same_island(x,y,nx,ny) then break end
        rx, ry = nx, ny
    end
    return {x=x, y=y, dx=dx, dy=dy, rx=rx, ry=ry}
end

-- A mixed landing must carry every member on exactly one route.
-- Put units without a choice in their required seats first.
local function split(ids, ships, planes)
    local required = {}
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        local c = u and ai.class(u.type)
        if not c or (not c.can_board_air and not c.can_board_sea) then return end
        if not c.can_board_air then required[id] = true end
    end
    -- Only free seats in an actual hull can carry a passenger.
    -- Two ships with a spare seat each cannot carry another tank.
    local a = N.manifest(ids, ships, "sea", nil, required)
    local assigned, air = {}, {}
    for _, id in ipairs(a.units) do assigned[id] = true end
    for _, id in ipairs(ids) do
        if not assigned[id] then air[#air+1] = id end
    end
    local b = N.manifest(air, planes, "air")
    if #a.units > 0 and #b.units > 0 and #a.units + #b.units == #ids then return a, b end
end

-- A full convoy needs no additional committed aircraft. Use a
-- helicopter lift to bypass a guarded coast or cover a seat deficit.
function M.routes(ids, ships, planes, risk)
    local seen = {}
    for _, id in ipairs(ids) do
        if seen[id] then return end
        seen[id] = true
    end
    if #ids == 0 then return end
    local sea = N.manifest(ids, ships, "sea")
    if risk.sea and #sea.units == #ids then return sea end
    if risk.air and #planes > 0 then
        local air = N.manifest(ids, planes, "air")
        if #air.units == #ids then return nil, air end
        if risk.sea then
            local a,b = split(ids, ships, planes)
            if b then return a,b end
        end
    end
    return nil, nil, sea
end

-- A cruiser sent to give air cover can be lost before the troops
-- even leave home. Let the fighter patrol take that shore instead.
function M.submarines(L, now)
    if now < (L.listen_after or 0) then return L.submarine end
    L.listen_after, L.submarine = now + 3000, nil
    local a, b = {x=L.board_wx, y=L.board_wy}, {x=L.water_x, y=L.water_y}
    for _, foe in ipairs(ai.memory{armed=true, enemy=true, category="ship"}) do
        local info = ai.class(foe.type)
        if info and info.ai_kind == SUBMARINE and ai.can_hurt(foe.type, "s10_cruiser")
                and close(a, b, foe, ((info.range or 0)+99)//100 + 4) then
            L.submarine = foe.type
            return L.submarine
        end
    end
end

-- Planes fly directly. A transport uses the naval route around
-- the coast and the passengers fight land units after disembarking.
-- Judge the water a loaded hull has to cross. Do not count a
-- citizen, or every rifle behind a peninsula, as a blockade.
function M.channel(L, ship, now)
    if L.blocker then return L.blocker.type end
    local path = ai.route(L.board_wx,L.board_wy,L.water_x,L.water_y,{avoid=6,sea=true})
    local points = {{x=L.board_wx,y=L.board_wy}}
    for _, waypoint in ipairs(path or {}) do
        points[#points+1] = {x=waypoint[1],y=waypoint[2]}
    end
    points[#points+1] = {x=L.water_x,y=L.water_y}
    local function exposed(enemy, r)
        for i=2,#points do
            if close(points[i-1],points[i],enemy,r) then return true end
        end
    end
    local stats = {}
    for _, foe in ipairs(ai.memory{armed=true,enemy=true}) do
        local c = stats[foe.type]
        if not c then
            local info = ai.class(foe.type) or {}
            local kind, reach = info.category, ((info.range or 0)+99)//100
            local relevant = kind=="ship" or kind=="building" or kind=="air" or reach>=9
            local air = kind=="air"
            c = {danger=relevant and ai.can_hurt(foe.type,ship),
                range=reach + (air and 7 or 3), stationary=kind=="building" or kind=="ship",
                recent=air and 15000 or 30000}
            stats[foe.type] = c
        end
        if c.danger and (c.stationary or not foe.seen or now-foe.seen<=c.recent)
                and exposed(foe,c.range) then return foe.type end
    end
end

return M
