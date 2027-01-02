-- The classic's ferries in Lua (EECPResourceManager::RequestFerry / FerryGatherers / TransportIdle,
-- EEComputerPlayer::IsIslandExpansionDue / SetNextIslandExpansionTime, EECPCivilizationManager::ChooseTransportClass;
-- the classic port, ORIGIN in this folder). On an island or planets map, when a mineral is wanted (or the island
-- expansion is due) and its target lies on land the town's citizens cannot walk to, the idle citizens there are
-- ferried over by a transport and set to gather it. The crossing is lib.navy's landing (board, sail, unload).
-- require("classic_lua.ferry").
--
-- Memory: memory.ferry = {next_island = ms, trip = {L = landing, far = id, kind = r, busy = {[id]=true}} or nil}.
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local N = require("lib.navy")
local C = T.C

local M = {}
local D = require("classic_lua.dispatch")

local function state(memory)
    local f = memory.ferry
    if f == nil then
        -- SetNextIslandExpansionTime at the start (EEComputerPlayer::Update's first tick)
        f = {next_island = T.island_expansion_timer(memory) * 60000}
        memory.ferry = f
    end
    return f
end

-- the map kinds the classic ferries on (IsIslandExpansionDue: island or planets maps)
function M.water_map(memory)
    return memory.t.island or memory.t.planets
end

-- IsIslandExpansionDue
function M.due(view, memory)
    return M.water_map(memory) and view.time >= state(memory).next_island
end

-- Wait for the paid upgrade, then request the hull the dock can build.
function M.transport_class(view)
    if #ai.units{type = C.dock} == 0 then return end
    return view.transport_class or T.sea_transport_class(view.era)
end

-- A land formation can contain helicopters. They follow the ships
-- under their own power. A plane from an airfield has domain "air"
-- and remains the responsibility of the air group.
function M.passengers(ids)
    local foot, flying, me = {}, {}, ai.me()
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        -- The group roster can be one step behind a death or capture.
        if u and u.player == me and not u.inside then
            local c = ai.class(u.type)
            if c and c.category == "air" and c.domain == "land" and not c.is_transport then
                flying[#flying+1] = id
            else
                foot[#foot+1] = id
            end
        end
    end
    return foot, flying
end

-- Keep gunships by a loaded hull. A shore target can be well
-- beyond the convoy and the air cover sent to its beach.
function M.escort(L, now)
    if not L.screen or #L.screen == 0 or now < (L.review or 0) then return end
    L.review = now + 3000
    local ship
    for _, id in ipairs(L.ships) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and (u.cargo or 0) > 0 then ship = u break end
    end
    local x, y = L.board_wx, L.board_wy
    if ship then x, y = ship.x, ship.y end
    if not x then return end
    local nearby = ai.seen{enemy=true, near={x,y,13}, armed=true}
    local update = {}
    for _, id in ipairs(L.screen) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and not u.inside then
            local aim
            for _, enemy in ipairs(nearby) do
                local v = ai.unit(enemy)
                if v and ai.can_hurt(u.type, v.type) and (ai.can_hurt(v.type, u.type)
                        or ship and ai.can_hurt(v.type, ship.type)) then
                    aim = v
                    break
                end
            end
            if aim then
                if u.action ~= "attack" or u.target ~= aim.id then ai.attack({id}, aim.id) end
            elseif R.d2(x, y, u.x, u.y) > 25 then
                update[#update+1] = id
            end
        end
    end
    if #update > 0 then ai.move(update, x, y, {forced=true}) end
end

-- A load order also retasks the ship. Issuing it along with a
-- move leaves the ship at its old beach, sometimes an island away.
-- Move the two groups to the same shore before giving it passengers.
function M.muster(L, now)
    if L.mustered or L.state ~= "board" then return false end
    local moving, me = {}, ai.me()
    for _, id in ipairs(L.ships) do
        local u = ai.unit(id)
        if u and u.player == me and (u.cargo or 0) == 0 and R.d2(u.x, u.y, L.board_wx, L.board_wy) > 25 then
            moving[#moving+1] = id
        end
    end
    if #moving == 0 or now - L.state_t >= 60000 then
        L.mustered = true
        return false
    end
    if now >= (L.muster_t or 0) then
        L.muster_t = now + 15000
        ai.move(moving, L.board_wx, L.board_wy, {forced=true})
        local far = {}
        for _, id in ipairs(L.soldiers) do
            local u = ai.unit(id)
            if u and u.player == me and not u.inside and R.d2(u.x, u.y, L.board_x, L.board_y) > 36 then
                far[#far+1] = id
            end
        end
        if #far > 0 then ai.move(far, L.board_x, L.board_y, {forced=true}) end
    end
    return true
end

-- the citizens on a ferry trip (the gatherer assignment leaves them alone)
function M.busy(memory, id)
    local f = memory.ferry
    return f ~= nil and f.trip ~= nil and f.trip.busy[id] == true
end

-- Use the same job limit as the overland resource finder. Other
-- workers may get there while the ship is crossing.
local function vacancies(memory, site)
    if not site or not memory.t or not memory.t.island or memory.t.deathmatch or memory.t.planets
            or not (site.kind == "iron" or site.kind == "gold" or site.kind == "stone") then return end
    return math.max(0, T.b(memory, "mining_limit") - R.gatherers(site.id))
end

-- RequestFerry(stranded, far): a free transport takes the workers needed at the far
-- resource (FerryGatherers; the island expansion timer starts again); none free: one more transport ordered when
-- fewer than 4 exist and none is requested or being made
function M.request(view, memory, stranded, far)
    local f = state(memory)
    if f.trip ~= nil or #stranded == 0 then
        return false
    end
    local class = M.transport_class(view)
    if class == nil then
        return false
    end
    local jobs = vacancies(memory, far)
    if jobs == 0 then return false end
    local workers = {}
    for _, u in ipairs(stranded) do
        if D.can_join(u.id, "ferry") then workers[#workers+1] = u.id end
    end
    if #workers == 0 then return false end
    local free = D.free_transports(memory)
    if #free > 0 then
        local t = free[1]
        local lift = N.manifest(workers, {t}, "sea", math.min(jobs or t.cap, t.cap))
        local ids = lift.units
        if #ids == 0 then return false end
        local L, why = N.plan({x = far.x, y = far.y, player = 0}, ids, lift.ships)
        if L ~= nil then
            local busy = {}
            for _, id in ipairs(ids) do
                busy[id] = true
            end
            f.trip = {L = L, far = far.id, kind = far.kind, busy = busy}
            M.busy_now = busy
            D.claim_crew(ids, "ferry", far.id)
            f.next_island = view.time + T.island_expansion_timer(memory) * 60000
            print(string.format("classic_lua ferry.start n=%d to=%d,%d ship=%d kind=%s patch=%d jobs=%d idle=%d",
                #ids, far.x, far.y, t.id, far.kind or "-", far.id or -1, jobs or -1, #stranded))
            return true
        end
        print(string.format("classic_lua ferry.noplan why=%s", tostring(why)))
        return false
    end
    D.needs(view).stranded = math.min(jobs or #workers, #workers)
    return false
end

-- the citizens on a trip this step, for the builders' list (build.lua available_citizens)
M.busy_now = {}

-- every step: the trip's landing; ashore, the citizens gather the far resource
function M.step(view, memory)
    local f = memory.ferry
    M.busy_now = f ~= nil and f.trip ~= nil and f.trip.busy or {}
    if f == nil or f.trip == nil then
        return
    end
    local trip = f.trip
    -- Builders and promotions can also recruit idle citizens. Keep
    -- passengers through the decision that unloads or releases them.
    D.claim_crew(trip.L.soldiers, "ferry", trip.far)
    local res, out = N.landing_step(trip.L)
    if res == "landed" then
        local far = R.unit(trip.far)
        local rm = R.state(memory)
        local working = 0
        for _, id in ipairs(out) do
            -- The route may have come under fire while the ship was at sea.
            if far and (far.amount or 0) > 0 and vacancies(memory, far) ~= 0
                    and not R.tower_risk(memory, R.unit(id), far) and R.send_to_gather(memory, id, far) then
                working = working + 1
            else
                R.add_idle(rm, id)
            end
        end
        print(string.format("classic_lua ferry.landed n=%d patch=%d working=%d ids=%s",
            #out, trip.far or -1, working, table.concat(out, ",")))
        f.trip = nil
    elseif res == "aborted" then
        print(string.format("classic_lua ferry.aborted why=%s", tostring(out)))
        f.trip = nil
    end
end

return M
