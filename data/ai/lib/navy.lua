-- The navy on the per-unit interface (docs/Ai/AI_LUA_UNITS.md §8 L6): transports and landings, warships.
-- require("lib.navy"). Plain Lua over the primitives; the state is the caller's memory table.
--
-- A landing (N.landing_step) is a state machine in mem.landing:
--   plan   -> a site: the shore of the target's land mass (ai.shore from the target building) on a sea the own
--             dock touches; the transports needed for the soldiers given
--   board  -> the transports sail to the water in front of the boarding shore (the shore nearest the soldiers on
--             the own land), the soldiers walk there, each transport loads its share (ai.load). Wait for all
--             passengers, or 90% after a minute for up to three ships. After three minutes sail with at least half.
--   sail   -> the transports move together to the water in front of the site (a sea route round the danger)
--   unload -> each transport unloads at its own shore tile (ai.unload), ordered again every 2 s while anyone is
--             still aboard (the engine's unload gives up when the spot is taken)
--   ashore -> the soldiers are handed back to the caller as a list (lib.groups makes a group of them); the empty
--             transports return to the boarding shore
-- N.fleet_step: the warships guard the water by the dock, attack enemy ships and boats they see within reach, and
-- fall back to the dock when the seen enemy ships outweigh them by 1.5.
local M = {}

local function d2(x1, y1, x2, y2)
    local dx, dy = x1 - x2, y1 - y2
    return dx * dx + dy * dy
end

-- A captured unit can still be visible. Never steer a captured
-- ship, count its cargo, or try to board a former member.
local function owned(ids, me)
    local out = {}
    for _, id in ipairs(ids or {}) do
        local u = ai.unit(id)
        if u ~= nil and u.player == me then
            out[#out + 1] = id
        end
    end
    return out
end

-- On a shore a path sector can inherit both land and water ids.
-- Read only explored terrain. The continent manager's geography
-- survives a change to a path sector under a building or a ship.
local function water(t)
    return t and (t.terrain == 1 or t.terrain == 10)
end

local function ground(t)
    return t and t.terrain and not water(t) and t.terrain ~= 9 and t.terrain ~= 12
end

local function island(x, y)
    if not ground(ai.tile(x, y)) then return end
    local a = ai.area(x, y)
    if a and a.category == 1 then return a.id end
end

function M.same_island(x, y, tx, ty)
    local a, b = island(x, y), island(tx, ty)
    if a and b then return a == b end
    return ai.reach(x, y, tx, ty)
end

local function water_by(x, y, sea)
    for _, d in ipairs({{1, 0}, {-1, 0}, {0, 1}, {0, -1}, {2, 0}, {-2, 0}, {0, 2}, {0, -2}}) do
        local t = ai.tile(x + d[1], y + d[2])
        if water(t) and t.sea and t.sea ~= 0 and (sea == nil or t.sea == sea) then
            return x + d[1], y + d[2]
        end
    end
    return nil
end

-- Shore queries return land. Send a ship to the adjacent water.
M.water_by = water_by

-- Restrict a voyage to carriers that can follow its route. The
-- transport category also includes helicopters and spacecraft.
function M.transports(domain)
    local ids = ai.units{category = "transport"}
    local out = {}
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        if u ~= nil and u.inside == nil then
            local c = ai.class(u.type)
            if c ~= nil and (not domain or (c.transport_domain or c.domain) == domain) and (c.transport or 0) > 0 then
                out[#out + 1] = {id = id, cap = c.transport, cargo = u.cargo or 0, x = u.x, y = u.y}
            end
        end
    end
    return out
end

-- Divide a force among empty transports. Use actual places per
-- passenger, then keep these assignments through boarding retries.
-- A ship with room for fourteen soldiers takes only seven tanks.
function M.manifest(ids, vessels, domain, limit, required)
    local lift = {ships={}, units={}, missing=0, excluded=0}
    local classes, people, available = {}, {}, {}
    local flag = "can_board_" .. domain
    for i, id in ipairs(ids) do
        if limit and #people >= limit then break end
        local u = ai.unit(id)
        local c
        if u and not u.inside then
            c = classes[u.type] or ai.class(u.type)
            classes[u.type] = c
        end
        if c and c[flag] ~= false then
            -- Older hosts did not expose boarding flags or sizes.
            people[#people+1] = {id=id, size=c.transport_size or 1, order=i}
        else
            lift.excluded = lift.excluded + 1
        end
    end
    for i, t in ipairs(vessels) do
        if (t.cargo or 0) == 0 then
            available[#available+1] = {id=t.id, cap=t.cap, free=t.cap, seats={}, order=i}
        end
    end
    -- Take the larger ships first. Load bulky units before infantry so
    -- an odd number of seats does not split a two-place passenger.
    table.sort(available, function(a, b)
        return a.cap > b.cap or a.cap == b.cap and a.order < b.order
    end)
    table.sort(people, function(a, b)
        -- On a mixed crossing, seat passengers with no alternative first.
        if required and required[a.id] ~= required[b.id] then return required[a.id] == true end
        return a.size > b.size or a.size == b.size and a.order < b.order
    end)
    local placed = {}
    for _, person in ipairs(people) do
        for _, ship in ipairs(available) do
            if ship.free >= person.size then
                if #ship.seats == 0 then lift.ships[#lift.ships+1] = ship end
                ship.seats[#ship.seats+1] = person.id
                ship.free = ship.free - person.size
                placed[person.order] = true
                break
            end
        end
        if not placed[person.order] then lift.missing = lift.missing + person.size end
    end
    for i, id in ipairs(ids) do
        if placed[i] then lift.units[#lift.units+1] = id end
    end
    return lift
end

-- the sea an own dock stands on (nil: none)
function M.dock_sea()
    local docks = ai.units{type = "b_dock", built = true}
    for _, id in ipairs(docks) do
        local u = ai.unit(id)
        if u ~= nil then
            for r = 0, 2 do
                local sx, sy, sea = ai.shore(u.x, u.y, {max = 3 + r})
                if sea ~= nil then
                    return sea, u
                end
            end
        end
    end
    return nil
end

-- the enemy strength (hit points x attack of the memory's armed units) within r of a tile
local function enemy_at(x, y, r, attacks)
    local str = 0
    for _, m in ipairs(ai.memory{near = {x, y, r}}) do
        local attack = attacks[m.type]
        if attack == nil then
            local c = ai.class(m.type)
            attack = c and c.attack or 0
            attacks[m.type] = attack
        end
        if attack > 0 then
            str = str + m.hp * attack
        end
    end
    return str
end

-- Choose a shore on the target's land mass with the least known enemy
-- strength within 12 tiles, then the nearest. An optional predicate
-- can veto a site. Return x, y, strength or nil.
function M.beach(target, sea, accept, fallback)
    local tt = ai.tile(target.x, target.y)
    local land = tt and tt.continent or 0
    local goal = target.island or island(target.x, target.y)
    local function usable(x, y)
        return (not goal or island(x, y) == goal) and (not accept or accept(x, y)) and water_by(x, y, sea)
    end
    -- Several origins can return the very same shore. The target
    -- and the observed forces stay fixed during this search.
    local seen, attacks = {}, {}
    local best, bs, bd = nil, nil, nil
    local function search(dx, dy, distance)
        local sx, sy = ai.shore(target.x + dx, target.y + dy, {sea=sea, land=land ~= 0 and land or nil, max=distance})
        if sx ~= nil and not (seen[sx] and seen[sx][sy]) then
            seen[sx] = seen[sx] or {}
            seen[sx][sy] = true
            if usable(sx, sy) then
                local str = enemy_at(sx, sy, 12, attacks)
                local dist = d2(sx, sy, target.x, target.y)
                if bs == nil or str < bs or (str == bs and dist < bd) then
                    best, bs, bd = {x = sx, y = sy}, str, dist
                end
            end
        end
    end
    for _, off in ipairs({{0, 0}, {8, 0}, {-8, 0}, {0, 8}, {0, -8}, {8, 8}, {-8, -8}, {8, -8}, {-8, 8}, {16, 0}, {-16, 0}, {0, 16}, {0, -16}}) do
        search(off[1], off[2], 20)
    end
    -- A tower at the objective can cover every local choice. Only
    -- look farther afield for a known island and a failed crossing.
    -- Probe short distances on each wider ring. Stop at the first
    -- usable ring, leaving room for the rest of this turn.
    if not best and fallback and goal then
        for _, radius in ipairs({16, 24, 32}) do
            if ai.used then
                local used, budget = ai.used()
                if budget and budget > 0 and used * 4 >= budget * 3 then break end
            end
            for offset = -radius, radius - 1, 8 do
                if offset ~= 0 or radius > 16 then
                    search(offset, radius, 8)
                    search(radius, -offset, 8)
                    search(-offset, -radius, 8)
                    search(-radius, offset, 8)
                end
            end
            if best then break end
        end
    end
    if best == nil then
        return nil
    end
    return best.x, best.y, bs
end

-- Keep the existing passenger list, boarding point and sailing
-- deadline if new sightings rule out a landing site.
function M.divert(L, accept)
    -- A plan without a confirmed destination can only try the
    -- local beaches. Do not send it around an unverified island.
    local x, y = M.beach({x=L.tx,y=L.ty,island=L.destination}, L.sea, accept, L.destination ~= nil)
    if not x then return false end
    local wx, wy = water_by(x, y, L.sea)
    if not wx then return false end
    L.site_x, L.site_y, L.water_x, L.water_y = x, y, wx, wy
    if L.state == "sail" then L.order_t = nil end
    return true
end

-- a landing plan: target {x, y, player} (a known enemy building), the soldiers (ids) to carry, the transports;
-- opts.site_x/y the beach when the caller chose one. Set
-- opts.crossing for an army that needs a different island. A
-- coastal raid can still sail around an obstacle on its own island.
function M.plan(target, soldiers, transports, opts)
    opts = opts or {}
    if #soldiers == 0 or #transports == 0 then
        return nil, "nothing"
    end
    local sea, dock = M.dock_sea()
    if sea == nil then
        return nil, "no_dock"
    end
    -- the site: the weakest beach of the target's land mass on this sea (M.beach), or the caller's
    local best = nil
    if opts.site_x ~= nil then
        best = {x = opts.site_x, y = opts.site_y}
    else
        local bx, by = M.beach(target, sea, nil, opts.crossing)
        if bx ~= nil then
            best = {x = bx, y = by}
        end
    end
    if best == nil then
        return nil, "no_shore"
    end
    local wx, wy = water_by(best.x, best.y, sea)
    if wx == nil then
        return nil, "no_water"
    end
    -- the boarding shore: the own land's shore on this sea nearest the soldiers' centre
    local sx, sy, n = 0, 0, 0
    local origin, first
    for _, id in ipairs(soldiers) do
        local u = ai.unit(id)
        if u ~= nil then
            sx, sy, n = sx + u.x, sy + u.y, n + 1
            if opts.crossing and not origin then
                origin = island(u.x, u.y)
                if origin then first = u end
            end
        end
    end
    if n == 0 then
        return nil, "nothing"
    end
    local cx, cy = sx // n, sy // n
    local ct = ai.tile(cx, cy)
    local bx, by = ai.shore(cx, cy, {sea = sea, land = ct and ct.continent or nil, max = 40})
    if bx == nil then
        bx, by = ai.shore(dock.x, dock.y, {sea = sea, max = 6})
    end
    if bx == nil then
        return nil, "no_board"
    end
    local destination = island(best.x, best.y)
    if opts.crossing and origin then
        if origin == destination then return nil, "same_island" end
        if origin ~= island(bx, by) then
            -- A dispersed army's centre can be over water or on
            -- another island. Try the soldier who gave us the origin.
            -- The transports can collect others along the way.
            local tile = ai.tile(first.x, first.y)
            local x, y = ai.shore(first.x, first.y, {
                sea = sea, land = tile and tile.continent, max = 40,
            })
            if not x or island(x, y) ~= origin then return nil, "wrong_shore" end
            print(string.format("classic_lua island.assemble old=%d,%d new=%d,%d from=%d,%d n=%d",
                bx, by, x, y, first.x, first.y, n))
            bx, by = x, y
        end
    end
    local bwx, bwy = water_by(bx, by, sea)
    if bwx == nil then
        return nil, "no_board_water"
    end
    local cap = 0
    local ships = {}
    local seats
    for _, t in ipairs(transports) do
        if t.seats or cap < #soldiers then
            ships[#ships + 1] = t.id
            cap = cap + t.cap
            if t.seats then
                seats = seats or {}
                seats[t.id] = t.seats
            end
        end
    end
    return {
        state = "board", target = target.player, tx = target.x, ty = target.y, sea = sea,
        origin = origin, destination = destination,
        site_x = best.x, site_y = best.y, water_x = wx, water_y = wy,
        board_x = bx, board_y = by, board_wx = bwx, board_wy = bwy,
        ships = ships, seats = seats, soldiers = soldiers, started = ai.time(), state_t = ai.time(), aboard = 0,
    }
end

local function board(L, me)
    if L.seats then
        for _, ship in ipairs(L.ships) do
            local batch = {}
            for _, id in ipairs(L.seats[ship] or {}) do
                local u = ai.unit(id)
                if u and u.player == me and not u.inside then batch[#batch+1] = id end
            end
            if #batch > 0 then ai.load(batch, ship) end
        end
        return
    end
    -- Plans from earlier saves and scripts without reserved places.
    local walkers = {}
    for _, id in ipairs(L.soldiers) do
        local u = ai.unit(id)
        if u and not u.inside then walkers[#walkers+1] = id end
    end
    local per = math.max(1, (#walkers + #L.ships - 1) // #L.ships)
    for i = 1, #walkers, per do
        local batch = {}
        for j = i, math.min(i + per - 1, #walkers) do
            batch[#batch+1] = walkers[j]
        end
        ai.load(batch, L.ships[1 + (i - 1) // per])
    end
end

-- The ship stops on water. Aim up to two tiles inland so
-- passengers step onto the same land as the objective. At a narrow
-- beach even the adjoining shallows can be a separate land mass.
local function unload_point(x, y, sea, land)
    for _, dir in ipairs({{1,0},{-1,0},{0,1},{0,-1}}) do
        local dx, dy = dir[1], dir[2]
        local near = ai.tile(x + dx, y + dy)
        if water(near) and near.sea == sea then
            local first = ai.tile(x - dx, y - dy)
            if ground(first) and first.continent == land then
                local next_tile = ai.tile(x - 2 * dx, y - 2 * dy)
                if ground(next_tile) and next_tile.continent == land then
                    return x - 2 * dx, y - 2 * dy
                end
                return x - dx, y - dy
            end
        end
    end
    return x, y
end

-- Cancel outstanding board orders. A passenger reaching a ship
-- after it has dropped off the others would be left behind.
function M.return_home(L)
    if L.state == "board" then
        local walkers = {}
        local me = ai.me()
        for _, id in ipairs(L.soldiers or {}) do
            local u = ai.unit(id)
            if u and u.player == me and not u.inside then walkers[#walkers+1] = id end
        end
        if #walkers > 0 then ai.stop(walkers) end
    end
    L.site_x, L.site_y, L.water_x, L.water_y = L.board_x, L.board_y, L.board_wx, L.board_wy
    L.state, L.state_t, L.order_t = "sail", ai.time(), 0
    L.unloading, L.hold = nil, nil
end

-- one step of a landing; returns "landed" with the soldiers ashore, "aborted" with a reason, or nil while it goes on
function M.landing_step(L, opts)
    opts = opts or {}
    local now = ai.time()
    local me = ai.me()
    L.ships = owned(L.ships, me)
    L.soldiers = owned(L.soldiers, me)
    if #L.ships == 0 then
        return "aborted", "no_ships"
    end
    local cols = ai.get(L.ships, {"x", "y", "cargo"})
    local aboard = 0
    for k = 1, #L.ships do
        aboard = aboard + (cols.cargo[k] or 0)
    end
    L.aboard = aboard
    if L.state == "board" then
        -- Each full ship can block the last few walkers from reaching
        -- the rest. Give a large convoy more tries to fill every ship.
        local convoy = #L.ships > 3 or L.mixed
        if now - L.state_t == 0 or now - (L.order_t or 0) >= (convoy and 12000 or 30000) then
            L.order_t = now
            ai.move(L.ships, L.board_wx, L.board_wy, {forced = true})
            board(L, me)
        end
        local waited = now - L.state_t
        local all = aboard >= #L.soldiers
        local most = not convoy and waited >= 60000 and aboard * 10 >= #L.soldiers * 9
        if all or most or waited >= 180000 then
            if (L.mixed or aboard * 2 < #L.soldiers) and not all then
                return "aborted", "too_few_aboard"
            end
            -- the caller's last word before the commit (L.hold: the beach too strong for what is aboard, the sea on
            -- the way held): the escorts get 3 minutes, then it is called off (landing.c ld_phase_board)
            if L.hold ~= nil then
                L.hold_t = L.hold_t or now
                if now - L.hold_t >= 180000 then
                    return "aborted", L.hold
                end
                return nil
            end
            L.hold_t = nil
            L.state = "sail"
            L.state_t = now
            L.order_t = 0
        end
        return nil
    end
    if L.state == "sail" then
        if (now - (L.order_t or 0)) >= 15000 then
            L.order_t = now
            local sx, sy = cols.x[1], cols.y[1]
            local path = ai.route(sx, sy, L.water_x, L.water_y, {avoid = 6, sea = true})
            if path ~= nil then
                for k, w in ipairs(path) do
                    ai.move(L.ships, w[1], w[2], {queue = k > 1, forced = true, formation = true})
                end
            else
                ai.move(L.ships, L.water_x, L.water_y, {forced = true, formation = true})
            end
        end
        -- A large formation cannot always fit all its ships into
        -- the same six tiles of shallow water. Keep the detour until
        -- the whole convoy is close and half can start unloading.
        local near, together = 0, true
        for k = 1, #L.ships do
            local d = cols.x[k] and d2(cols.x[k], cols.y[k], L.water_x, L.water_y)
            if d and d <= 36 then
                near = near + 1
            elseif not d or d > 225 then
                together = false
            end
        end
        local ready = #L.ships > 3 and together and near * 2 >= #L.ships
        if ready or near == #L.ships or (near > 0 and now - L.state_t >= 180000) then
            L.state = "unload"
            L.state_t = now
            L.order_t = 0
        elseif now - L.state_t >= 360000 then
            return "aborted", "sail_timeout"
        end
        return nil
    end
    if L.state == "unload" then
        -- Start at the selected beach. Spread along it when a ship
        -- runs out of room or cannot reach the first spot.
        L.unloading = L.unloading or {}
        -- A second shore on the same sea can belong to another
        -- island. Keep every retry on the selected beach's land.
        local site = ai.tile(L.site_x, L.site_y)
        local land = site and site.continent or 0
        local acts = ai.get(L.ships, {"action"})
        local offsets = {0, 4, -4, 8, -8, 12, -12, 3, -3, 6, -6, 10, -10}
        for k, ship in ipairs(L.ships) do
            local count = cols.cargo[k] or 0
            if count > 0 then
                -- One ship can be blocked while another is making
                -- progress. The engine still calls both "unload".
                local u = L.unloading[ship] or {tries=0}
                L.unloading[ship] = u
                if u.left and count < u.left then u.last = now end
                u.left = count
                -- Sailing to an unloading point appears as "move".
                -- Replacing that leg every second can keep the ship
                -- oscillating along a full coast with everyone inside.
                local action = acts.action[k]
                if action == "move" and u.x and cols.x[k] then
                    local range = d2(cols.x[k],cols.y[k],u.x,u.y)
                    if range < u.best then u.best, u.last = range, now end
                end
                if not u.last or (action ~= "unload" and action ~= "move") or now - u.last >= 6000 then
                    u.tries, u.last = u.tries + 1, now
                    local ux, uy = L.site_x, L.site_y
                    if u.tries > 2 then
                        local off = offsets[(u.tries + k - 1) % #offsets + 1]
                        local x, y = ai.shore(ux + off, uy + (u.tries % 3 - 1) * 3,
                            {sea = L.sea, land = land ~= 0 and land or nil, max = 8})
                        if x and M.same_island(x, y, ux, uy) then ux, uy = x, y end
                    end
                    u.x, u.y = unload_point(ux, uy, L.sea, land)
                    u.best = cols.x[k] and d2(cols.x[k],cols.y[k],u.x,u.y) or 0
                    ai.unload(ship, u.x, u.y)
                    if u.tries > 1 then L.retries = (L.retries or 0) + 1 end
                end
            elseif aboard > 0 and L.unloading[ship] then
                -- Clear the approach for the next transport as soon
                -- as this one has put its last passenger ashore.
                ai.move({ship}, L.board_wx, L.board_wy, {forced = true})
                L.unloading[ship] = nil
            end
        end
        if aboard == 0 then
            local ashore = {}
            for _, id in ipairs(L.soldiers) do
                local u = ai.unit(id)
                -- A boarding timeout can leave some soldiers at home.
                if u and u.player == me and not u.inside and M.same_island(u.x, u.y, L.site_x, L.site_y) then
                    ashore[#ashore + 1] = id
                end
            end
            L.state = "ashore"
            L.state_t = now
            ai.move(L.ships, L.board_wx, L.board_wy, {forced = true})
            if #ashore == 0 then return "aborted", "no_landing" end
            return "landed", ashore
        elseif now - L.state_t >= 240000 then
            return "aborted", "unload_timeout"
        end
        return nil
    end
    return "aborted", "bad_state"
end

-- the warships' step: hold the water by the dock (or `at`), attack the enemy ships and boats seen within `reach`,
-- fall back when the seen enemy warships are 1.5 x their strength. mem.fleet holds the state
function M.fleet_step(mem, opts)
    opts = opts or {}
    local ships = {}
    for _, id in ipairs(ai.units{category = "ship", armed = true}) do
        if id ~= opts.skip then
            ships[#ships + 1] = id
        end
    end
    if #ships == 0 then
        return 0
    end
    local sea, dock = M.dock_sea()
    local hx, hy = opts.x, opts.y
    if hx == nil and dock ~= nil then
        hx, hy = water_by(dock.x, dock.y, sea)
    end
    if hx == nil then
        local u = ai.unit(ships[1])
        hx, hy = u.x, u.y
    end
    ai.take(ships)
    local cx, cy, n = 0, 0, 0
    for _, id in ipairs(ships) do
        local u = ai.unit(id)
        if u ~= nil then
            cx, cy, n = cx + u.x, cy + u.y, n + 1
        end
    end
    cx, cy = cx // n, cy // n
    local own = ai.strength(ships)
    local reach = opts.reach or 20
    local foes = ai.seen{enemy = true, near = {cx, cy, reach}}
    local war, targets = {}, {}
    for _, id in ipairs(foes) do
        local u = ai.unit(id)
        if u ~= nil and (u.category == "ship" or u.category == "boat" or u.category == "transport") then
            targets[#targets + 1] = u
            if u.category == "ship" and u.armed then
                war[#war + 1] = id
            end
        end
    end
    local foe = ai.strength(war)
    local now = ai.time()
    if foe * 2 > own * 3 then
        if (now - (mem.fleet_flee_t or 0)) >= 10000 then
            mem.fleet_flee_t = now
            ai.move(ships, hx, hy, {forced = true})
        end
        return #ships
    end
    if #targets > 0 then
        table.sort(targets, function(a, b)
            local pa = a.category == "ship" and 0 or a.category == "transport" and 1 or 2
            local pb = b.category == "ship" and 0 or b.category == "transport" and 1 or 2
            if pa ~= pb then
                return pa < pb
            end
            return a.id < b.id
        end)
        if (mem.fleet_aim or 0) ~= targets[1].id or (now - (mem.fleet_t or 0)) >= 10000 then
            mem.fleet_aim = targets[1].id
            mem.fleet_t = now
            ai.attack(ships, targets[1].id)
        end
        return #ships
    end
    mem.fleet_aim = 0
    if d2(cx, cy, hx, hy) > 64 and (now - (mem.fleet_t or 0)) >= 15000 then
        mem.fleet_t = now
        ai.move(ships, hx, hy, {forced = false})
    end
    return #ships
end

return M
