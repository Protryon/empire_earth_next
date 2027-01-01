-- One helicopter lift. Strategy supplies the objective, the transports
-- and the decision to launch, hold or recall. A landing zone has
-- a known point x/y, an inland direction dx/dy and a rally point.
local N = require("lib.navy")
local M = {}

local function distance(u, x, y)
    local dx, dy = u.x - x, u.y - y
    return dx * dx + dy * dy
end

function M.plan(lift, zone, home)
    if #lift.units == 0 or #lift.ships == 0 then return end
    local flight = {state="board", started=ai.time(), zone=zone, home=home, aircraft={},
                    ids=lift.units, sent={}, aboard=0}
    for i, ship in ipairs(lift.ships) do
        flight.aircraft[i] = {id=ship.id, seats=ship.seats, attempt=0}
    end
    return flight
end

-- Aim three tiles apart, then rotate among the explored
-- positions if another aircraft or a building occupies a point.
local function approach(zone, i, attempt)
    local start = (i-1 + attempt*7) % 12
    for off = 0, 11 do
        local k = (start + off*5) % 12
        local d, w = 3 + 3*(k//4), 3*(k%4)-4
        local x, y = zone.x + d*zone.dx - w*zone.dy, zone.y + d*zone.dy + w*zone.dx
        local t = ai.tile(x, y)
        if t and (t.continent or 0) ~= 0 and (t.sea or 0) == 0 and N.same_island(x, y, zone.x, zone.y) then
            return x, y
        end
    end
    return zone.x, zone.y
end

local function unload(a, u, zone, i, now)
    local d = a.x and distance(u, a.x, a.y)
    if d and (u.cargo < a.cargo or d < a.dist) then a.last = now end
    if not d or (now - a.ordered >= 1000 and u.action ~= "unload") or now - a.last >= 6000 then
        a.x, a.y = approach(zone, i, a.attempt)
        ai.unload(a.id, a.x, a.y)
        a.attempt, a.last, a.ordered = a.attempt + 1, now, now
        d = distance(u, a.x, a.y)
    end
    a.cargo, a.dist = u.cargo, d
end

local function recall(f, now, reason)
    if f.state == "board" then
        -- Do not let an outstanding boarding order put a soldier in
        -- a helicopter after the rest of the force has stood down.
        local walking = {}
        for _, id in ipairs(f.ids) do
            local u = ai.unit(id)
            if u and u.player == ai.me() and not u.inside then walking[#walking+1] = id end
        end
        if #walking > 0 then ai.stop(walking) end
    end
    f.state, f.since, f.reason = "return", now, reason
    for _, a in ipairs(f.aircraft) do a.x, a.attempt = nil, 0 end
end

-- A recall brings back the passengers still in flight. Keep an
-- accurate roster on the far side even if the last craft turns back.
local function ashore(f)
    local arrived = {}
    for _, id in ipairs(f.ids) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and not u.inside then
            -- Early arrivals can move onto a coastal tile where the
            -- land route no longer resolves while the last craft lands.
            -- Keep their confirmed arrival for this flight only.
            if f.ashore and f.ashore[id] or N.same_island(u.x, u.y, f.zone.x, f.zone.y) then
                f.ashore = f.ashore or {}
                f.ashore[id] = true
                arrived[#arrived+1] = id
            end
        end
    end
    return arrived
end

function M.step(f, order)
    local now, me = ai.time(), ai.me()
    local aboard, waiting, lost, invalid = 0, 0, false, false
    local loading = f.state == "board" or f.state == "ready"
    local planes, loads = {}, {}
    for i, a in ipairs(f.aircraft) do
        local ship = ai.unit(a.id)
        if ship and ship.player == me then
            -- An upgrade can replace the helicopter during loading.
            -- The manifest still resolves through the old ID, while
            -- passengers already report the replacement as their carrier.
            a.id = ship.id or a.id
            planes[i] = ship
            aboard = aboard + (ship.cargo or 0)
            if loading and order ~= "recall" then
                local ids = {}
                for _, id in ipairs(a.seats) do
                    local u = ai.unit(id)
                    if u and u.player == me then
                        if not u.inside then ids[#ids+1] = id
                        elseif u.inside ~= a.id then invalid = true end
                    end
                end
                loads[i] = ids
                waiting = waiting + #ids
            end
        else
            lost = true
        end
    end
    f.aboard = aboard
    if f.state ~= "return" and order == "recall" then
        recall(f, now, "recalled")
    elseif loading then
        if invalid then
            recall(f, now, "wrong_transport")
        elseif lost or (waiting > 0 and now - f.started >= 120000) then
            recall(f, now, lost and "aircraft_lost" or "loading_timeout")
        elseif waiting > 0 then
            f.state = "board"
            for i, a in ipairs(f.aircraft) do
                if #loads[i] > 0 and (not a.load or now-a.load >= 15000) then
                    ai.load(loads[i], a.id)
                    a.load = now
                end
            end
            return
        elseif aboard == 0 then
            return "aborted", "no_passengers"
        elseif order == "go" then
            f.state, f.since, f.departed = "fly", now, true
        else
            f.state = "ready"
            return
        end
    elseif f.state == "fly" and aboard > 0 and now - f.since >= 240000 then
        recall(f, now, "landing_timeout")
    end
    local back = f.state == "return"
    local zone = back and f.home or f.zone
    for i, a in ipairs(f.aircraft) do
        local u = planes[i]
        if u and (u.cargo or 0) > 0 then
            unload(a, u, zone, i, now)
        elseif u and not back and a.cargo and not a.sent_home then
            -- An empty helicopter draws fire over the drop zone.
            -- Leave as soon as this one's passengers are clear.
            a.sent_home = ai.move({a.id}, f.home.x, f.home.y, {forced=true}) == "ok"
        end
    end
    -- Give each passenger room to disembark. Waiting until the last
    -- person is out can leave half the force circling a full beach.
    if back and aboard > 0 and now - f.since < 180000 then return end
    local arrived = (not back or f.departed) and ashore(f) or {}
    for _, id in ipairs(arrived) do
        if f.zone.rx and not f.sent[id] then
            local code = ai.move({id}, f.zone.rx, f.zone.ry, {forced=true})
            f.sent[id] = code == "ok"
        end
    end
    if back and #arrived > 0 then return "landed", arrived end
    if aboard == 0 then
        if back then return "aborted", f.reason end
        if #arrived == 0 then return "aborted", "no_landing" end
        return "landed", arrived
    end
    if back and now - f.since >= 180000 then return "aborted", "return_timeout" end
end

return M
