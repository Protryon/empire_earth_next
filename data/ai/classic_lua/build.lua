-- Construction site and builder queries.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local Dispatch = require("classic_lua.dispatch")
local C = T.C

local M = {}

local d2 = R.d2

-- Direct Town Centers use the patch placement rules. In the spear
-- opening, ordinary settlements use the same sites and retry rules.
function M.patch_drop(memory, class)
    return class == C.town_center or (class == C.settlement and memory.spears ~= nil)
end

-- The building command checks the anchor. The workers need every
-- tile under the foundation to be clear, including the two corners
-- against the woodline. Keep exclusions local to this site search.
function M.drop_footprint_fits(class, x, y)
    local size = math.max(1, R.class_of(class).size or 1)
    for dx = 0, size - 1 do
        for dy = 0, size - 1 do
            if dx + dy > 0 and not ai.can_place(class, x + dx, y + dy) then
                return false, x + dx, y + dy
            end
        end
    end
    return true
end

-- A settlement or factory can seal lumberjacks between the trees
-- and a shoreline. Check the land region on each side without the
-- proposed footprint. A one-tile shift can still trap seven tiles.
-- Bound the search so a site check never walks the whole continent.
local MAX_POCKET_TILES = 12

function M.blocks_cutters(view, memory, class, x, y, occupied, exits)
    local origin = ai.tile(x, y)
    local land = origin and origin.continent
    if not land or land == 0 then return false end
    local size = math.max(1, R.class_of(class).size or 1)
    local seen, outside, pocket = {}, false
    local function visit(a, b, area)
        if a >= x and a < x + size and b >= y and b < y + size then return end
        local key = a * 65536 + b
        if occupied and occupied[key] then return end
        if seen[key] ~= nil then
            -- An earlier closed area was searched completely. Reaching
            -- another search from an unvisited tile means it was open.
            if seen[key] and seen[key] ~= area then area.open = true end
            return
        end
        local tile = ai.tile(a, b)
        if tile and not tile.continent then
            area.open = true  -- no evidence of a dead end in unexplored terrain
            return
        end
        if not tile or tile.continent ~= land then
            seen[key] = false
            return
        end
        seen[key] = area
        area.n = area.n + 1
        if area.n > MAX_POCKET_TILES then area.open = true end
        if not area.open then visit(a - 1, b, area) end
        if not area.open then visit(a + 1, b, area) end
        if not area.open then visit(a, b - 1, area) end
        if not area.open then visit(a, b + 1, area) end
    end
    local function edge(a, b)
        if seen[a * 65536 + b] ~= nil then return end
        local area = {n=0, x=a, y=b}
        visit(a, b, area)
        if area.n == 0 then return end
        if area.open then
            outside = true
        elseif not exits then
            pocket = area
        else
            for _, key in ipairs(exits) do
                if seen[key] == area then pocket = area break end
            end
        end
    end
    for i = 0, size - 1 do
        edge(x - 1, y + i)
        edge(x + size, y + i)
        edge(x + i, y - 1)
        edge(x + i, y + size)
    end
    -- A small island by itself does not prove the site cuts a route.
    if not outside or not pocket then return false end
    local rm = R.state(memory)
    if view.time >= (rm.next_exit_log or 0) then
        print(string.format("classic_lua build.exit cls=%s tile=%d,%d cut=%d,%d n=%d",
            class, x, y, pocket.x, pocket.y, pocket.n))
        rm.next_exit_log = view.time + 60000
    end
    return true
end

function M.state(memory)
    local bm = memory.bm
    if bm == nil then
        bm = {q = {}, next_update = 0, next_builder_check = 0, sites = {}}
        for e = 1, memory.t.epoch_count do
            bm.q[e] = {}
        end
        memory.bm = bm
    end
    return bm
end

local function U()
    return require("classic_lua.units")
end

-- IsQueued: a class in any epoch's queue
function M.is_queued(memory, class)
    local bm = M.state(memory)
    for e = 1, #bm.q do
        for _, q in ipairs(bm.q[e]) do
            if q.class == class then
                return true
            end
        end
    end
    return false
end

function M.has_later_requests(view, memory)
    local bm = M.state(memory)
    for e = view.epoch + 2, #bm.q do
        if #bm.q[e] > 0 then
            return true
        end
    end
    return false
end

-- ---------------------------------------------------------------------------------------------------------------
-- the builders (IsCitizenAvailable, FindBuilder)

-- the citizens free for a job: idle or gathering, on the map
function M.available_citizens()
    return R.memo("available_citizens", M.available_citizens_now)
end

-- (the builder ordered leaves the step's list)
local function used(id)
    local list = M.available_citizens()
    for k = #list, 1, -1 do
        if list[k].id == id then
            table.remove(list, k)
        end
    end
    R.touch(id)
end
M.used = used

function M.available_citizens_now()
    local out = {}
    for _, id in ipairs(ai.units{category = "citizen"}) do
        local u = R.unit(id)
        if u ~= nil and u.inside == nil and (u.action == "idle" or u.action == "gather")
                and not require("classic_lua.ferry").busy_now[id] then
            out[#out + 1] = u
        end
    end
    return out
end

-- FindBuilder's shore rule: for the site classes (EECPIsSiteClass: the dock, the navy yard, the space classes) and
-- the tower class a citizen of another path area qualifies when its continent's shore takes in a tile of the
-- footprint (a dock's water site lies on no land of the town: the shallows are a land mass of their own). The port:
-- the land masses by the footprint (its tiles and the ring round it: ai.shore with max 0, a land tile by water), one
-- tile of each; a citizen qualifies when it reaches one of them (cached for the step per citizen and land mass).
-- DEVIATION: the ring round the footprint stands in for the continent's shore tiles
local SITE_CLASSES = {[C.dock] = true, [C.navy_yard] = true, [C.space_dock] = true, b_space_turret = true,
                      w_orbital_space_station = true}

local function shore_class(class)
    if SITE_CLASSES[class] then
        return true
    end
    for era = ERA.prehistoric, ERA.space do
        if T.tower_class(era) == class then
            return true
        end
    end
    return false
end

local function footprint_lands(x, y, class)
    return R.memo("footprint_" .. class .. "_" .. x .. "_" .. y, function()
        local size = R.class_of(class).size or 1
        if size < 1 then
            size = 1
        end
        local out, seen = {}, {}
        for ty = y - 1, y + size do
            for tx = x - 1, x + size do
                local lx, ly, _, mass = ai.shore(tx, ty, {max = 0})
                if lx ~= nil and not seen[mass] then
                    seen[mass] = true
                    out[#out + 1] = {lx, ly, mass}
                end
            end
        end
        return out
    end)
end

local function reaches(u, x, y, lands)
    if ai.reach(u.x, u.y, x, y) then
        return true
    end
    local cache = R.memo("shore_reach", function() return {} end)
    for _, l in ipairs(lands) do
        local key = u.id .. ":" .. l[3]
        local r = cache[key]
        if r == nil then
            r = ai.reach(u.x, u.y, l[1], l[2])
            cache[key] = r
        end
        if r then
            return true
        end
    end
    return false
end

-- Two interrupted approaches are evidence about the ground. A change
-- of building plan alone cannot make a new crossing safe. Permit a new
-- long walk once a tower or a pair of soldiers holds the destination.
local function remote_blocked(memory, x, y)
    local sites = memory.bm and memory.bm.withdrawn
    if not sites or Dispatch.in_core(memory, x, y) then return false end
    for _, site in ipairs(sites) do
        if d2(x, y, site.x, site.y) <= 6^2 then
            return not Dispatch.guarded(memory, {x=x, y=y})
        end
    end
    return false
end

function M.withdraw(memory, b)
    local bm = M.state(memory)
    bm.withdrawn = bm.withdrawn or {}
    for _, site in ipairs(bm.withdrawn) do
        if site.x == b.x and site.y == b.y then return end
    end
    bm.withdrawn[#bm.withdrawn+1] = {x=b.x, y=b.y}
end

-- Decide once per site, before scanning a town's full workforce.
-- Ordinary buildings keep their original selection rules. A recent
-- ambush on the way to a distant job still permits short local trips.
local function builder_range2(memory, b, active)
    local kind = R.builder_kind(memory, b.type, b)
    if kind ~= "wall" and not b.id and remote_blocked(memory, b.x, b.y) then return 8 ^ 2 end
    if not kind then return end
    if kind == "wall" then
        if not require("classic_lua.walls").safe_site(memory, b.x, b.y) then return -1 end
    elseif R.danger_at(memory, b.x, b.y) or R.enemy_near(b.x, b.y) then
        return 8 ^ 2
    end
    return R.builder_wait(memory, b, kind, active) and 8 ^ 2 or math.huge
end

local function approach_clear(memory, w, b, active)
    return (active or not R.builder_busy(memory, w))
        and R.field_trip_clear(memory, w, b) and not R.tower_risk(memory, w, b, true)
end

function M.builder_clear(memory, w, b, active)
    if not b then return false end
    local limit = builder_range2(memory, b, active)
    return not limit or w and d2(w.x, w.y, b.x, b.y) <= limit and approach_clear(memory, w, b, active)
end

-- ai.wall returns the size of the crew, with no individual piece ID.
-- The next builder check picks up the actual piece if one is visible.
function M.remember_wall(memory, ids, run)
    local site = {type="wall", x=run.ax, y=run.ay}
    for _, id in ipairs(ids) do R.remember_builder(memory, id, site) end
end

-- Leave jobs unrelated to the current trip alone. Send a recalled crew
-- home if it can walk there safely, otherwise release it in place.
local function check_builder(memory, w, b)
    if M.builder_clear(memory, w, b, true)
            and require("classic_lua.dispatch").worker_ready(memory, w, b, "build") then return end
    local x, y = memory.town_x, memory.town_y
    local code
    if x and x >= 0 and ai.reach(w.x, w.y, x, y)
            and not R.tower_risk(memory, w, {x=x, y=y}, true) then
        code = R.return_crew(memory, {w.id}, x, y)
    end
    if code ~= "ok" then code = R.return_crew(memory, {w.id}) end
    if code == "ok" then
        R.add_idle(R.state(memory), w.id)
        R.touch(w.id)
        print(string.format("classic_lua builder.recall worker=%d kind=%s at=%d,%d", w.id, b.type, b.x, b.y))
        return true
    end
end

local function trainer(class)
    return class == C.barracks or class == C.archery_range or class == C.stable or class == C.siege_factory
end

-- FindBuilder: nearest available citizen on the site's land. The
-- civilization manager supplies its own idle list and dock exception.
function M.find_builder(memory, x, y, class, b, idle)
    local best, bd, index
    b = b or {x=x, y=y, type=class, planned_trainer=trainer(class)}
    local limit = builder_range2(memory, b)
    if limit == -1 then return end
    local farm = memory.civ ~= nil and memory.civ.farm_type or C.farm
    local lands = not idle and shore_class(class) and footprint_lands(x, y, class) or nil
    for k, u in ipairs(idle or M.available_citizens()) do
        local dd = d2(u.x, u.y, x, y)
        if (not limit or dd <= limit) and (not bd or dd < bd or (not idle and dd == bd and u.id < best.id))
                and (idle and class == C.dock or lands and reaches(u, x, y, lands)
                    or not lands and ai.reach(u.x, u.y, x, y)) then
            local skip = false
            if class == farm and u.action == "gather" and u.target ~= nil then
                local t = R.unit(u.target)
                skip = t ~= nil and t.type == farm
            end
            if not skip and Dispatch.can_join(u.id, "repair", b.id)
                    and (not limit or approach_clear(memory, u, b))
                    and (not memory.dispatch or R.travel_clear(memory, u, b, "build", true)) then
                best, bd, index = u, dd, k
            end
        end
    end
    return best, index
end

-- ---------------------------------------------------------------------------------------------------------------
-- the site finders (FindSite and its finders). DEVIATION: the port places through ai.find_site (EECanPlaceOnTile,
-- with the classic's one-tile margin where CanBuildAt has it); the classic's CanBuildAt also keeps off choke points,
-- hills, runway ends, gates and town centres within 3 tiles and asks for walkable ground round the site

local function radius(memory)
    return T.b(memory, "drop_off_distance")
end

-- a centre's drop site (mUnit): an own town centre, capitol or settlement within the drop-off distance of one of its
-- units (AdoptDropSite)
function M.centre_drop(memory, c)
    local r = radius(memory)
    if c.town then
        -- the town centre's own centre (Regroup's): its drop site is the town centre (or what stands there now)
        for _, d in ipairs(R.drops(false)) do
            if d2(d.x, d.y, c.x, c.y) <= r * r then
                return d
            end
        end
        return nil
    end
    for _, d in ipairs(R.drops(false)) do
        for _, id in ipairs(c.u) do
            local u = R.unit(id)
            if u ~= nil and d2(u.x, u.y, d.x, d.y) <= r * r then
                return d
            end
        end
    end
    return nil
end

-- the centres nearest the town centre first (EECPBMNearestHomeFirst)
local function nearest_home_first(view, list)
    local tx, ty = R.town(view)
    if tx == nil then
        return list
    end
    table.sort(list, function(a, b)
        local da, db = d2(a.x, a.y, tx, ty), d2(b.x, b.y, tx, ty)
        if da ~= db then
            return da < db
        end
        return (a.u[1] or 0) < (b.u[1] or 0)
    end)
    return list
end

-- FindBuildSite(settlement): rings 2 .. the drop-off distance round the centre's middle, with a margin
local function centre_settlement_site(memory, c)
    local x, y = R.find_site(C.settlement, c.x, c.y, {min = 2, max = math.min(30, radius(memory) - 1), margin = true})
    return x, y
end

-- FindBuildSite(production): from the drop-off distance + 5 inward to 2 round the centre's middle (the town centre
-- when it has no units), with a margin
local function centre_production_site(view, memory, c, class)
    local cx, cy = c.x, c.y
    if #c.u == 0 then
        cx, cy = R.town(view)
    end
    if cx == nil then
        return nil
    end
    return R.find_site(class, cx, cy, {
        min = 2, max = math.min(30, radius(memory) + 5), far = true, margin = true, safe = view.era >= ERA.copper,
    })
end

-- the own towers of the epoch's class within a squared distance of a tile (HasTowerNear)
function M.tower_near(view, x, y, r2)
    -- A shore search checks many tiles against the same towers.
    -- Refresh the list on the next step, after build orders apply.
    for _, id in ipairs(R.of_type(T.guard(view))) do
        local u = R.unit(id)
        if u ~= nil and d2(u.x, u.y, x, y) <= r2 then
            return true
        end
    end
    return false
end

-- Give the upgrade to the existing defensive line. Spacing the next
-- tower farther away also leaves more of the approach to a mine exposed.
local function tower_layout_range(cls)
    return cls and (cls.base_range or cls.range or 0) // 100 or 0
end

-- FindBuildSite(tower): by a worked centre's gold and iron (and its food while active: the port's rule of the C++
-- classic), ring by ring from 2 to below the tower's range, a site not within the tower spacing of another tower and
-- with no enemy near (CanBuildAt's HasEnemyNear: ai.enemy_near). DEVIATION: the first placeable tile of each ring
-- (the classic tries every tile of the ring, nearest the drop site first, skipping the nearest three)
local function centre_tower_site(view, memory, c, class, search)
    local range = math.max(3, tower_layout_range(ai.class(class)))
    local spacing = T.b(memory, "tower_spacing_k") * range // 1000
    for _, id in ipairs(c.u) do
        local u = R.unit(id)
        if u ~= nil and (u.kind == "gold" or u.kind == "iron" or (u.kind == "food" and c.active)) then
            for ring = 2, range - 1 do
                local x, y = search(class, u.x, u.y, {min = ring, max = ring, margin = true})
                if x ~= nil and not M.tower_near(view, x, y, spacing * spacing) and not R.enemy_near(x, y) then
                    return x, y
                end
            end
        end
    end
    return nil
end

-- FindTowerSite's other sites. The tower's reach: 1.5 x its range. DEVIATIONS: a town is a drop site (town centre,
-- capitol, settlement); a coast is the largest water's shore by it (ai.water_sites; the classic walks the town's
-- continent's shore tiles); the gate's and choke point's site is the first placeable tile (ai.find_site), not a
-- random one
local function tower_reach2(class)
    local range = math.max(3, tower_layout_range(ai.class(class)))
    return (range * 3 // 2) * (range * 3 // 2), range
end

local function towns_nearest_first(view)
    local tx, ty = R.town(view)
    local list = {}
    for _, d in ipairs(R.drops(false)) do
        if d.built then
            list[#list + 1] = d
        end
    end
    table.sort(list, function(a, b)
        local da, db = d2(a.x, a.y, tx, ty), d2(b.x, b.y, tx, ty)
        if da ~= db then
            return da < db
        end
        return a.id < b.id
    end)
    return list
end

-- the island map's coasts: the shore by each town, nearest the town first, a site in the rings 1-2 round a shore tile
-- with no tower within reach
local function coast_tower_site(view, memory, class)
    if not memory.t.island then
        return nil
    end
    local reach2 = tower_reach2(class)
    local asked = 0
    for _, d in ipairs(towns_nearest_first(view)) do
        for _, st in ipairs(ai.water_sites(d.x, d.y, {max = 24})) do
            if not M.tower_near(view, st[1], st[2], reach2) then
                local x, y = R.find_site(class, st[1], st[2], {min = 1, max = 2})
                if x ~= nil then
                    return x, y
                end
                asked = asked + 1
                if asked >= 12 then
                    return nil
                end
            end
        end
    end
    return nil
end

-- Use the direction of the built wall, including diagonal stretches.
-- A gate can occupy several tiles. Require supporting pieces on the line.
local function wall_normal(g, tx, ty)
    local counts = {0, 0, 0, 0}
    local normals = {{0, 1}, {1, 0}, {1, -1}, {1, 1}}
    for _, id in ipairs(ai.units{category = "building", near = {g.x, g.y, 6}, built = true}) do
        local u = R.unit(id)
        if u and (u.type:find("^b_wall_") or u.type:find("^b_gate_")) then
            local dx, dy = u.x-g.x, u.y-g.y
            if dx ~= 0 or dy ~= 0 then
                local i = dy == 0 and 1 or dx == 0 and 2 or dx == dy and 3 or dx == -dy and 4
                if i then counts[i] = counts[i] + 1 end
            end
        end
    end
    local best, have = nil, 1
    for i, n in ipairs(counts) do
        if n > have then best, have = i, n
        elseif n == have then best = nil end
    end
    if not best then return end
    local dx, dy = normals[best][1], normals[best][2]
    local side = (tx-g.x)*dx + (ty-g.y)*dy
    if side == 0 then return end
    if side > 0 then return -dx, -dy end
    return dx, dy
end

local function forward_tower(view, memory, class, g, tx, ty, old_x, old_y)
    if view.era < ERA.copper or memory.t.deathmatch or memory.t.island or memory.t.planets
        or class ~= T.guard(view) or d2(g.x, g.y, tx, ty) > 30*30 then return end
    local dx, dy = wall_normal(g, tx, ty)
    if not dx then return end
    local side = (old_x-g.x)*dx + (old_y-g.y)*dy
    if old_x >= 0 and side > 0 then return end
    local enemy = false
    for _, e in ipairs(view.enemies or {}) do
        if (e.town_x or -1) >= 0 and (e.town_y or -1) >= 0 and (e.town_x-g.x)*dx + (e.town_y-g.y)*dy > 0 then enemy = true end
    end
    if not enemy then return end
    -- Leave the road through the gate open and cover the entrance.
    local diag = dx ~= 0 and dy ~= 0
    local range = tower_layout_range(R.class_of(class))
    for _, f in ipairs(diag and {2, 3} or {3, 4}) do
        for _, offset in ipairs(diag and {1, -1, 2, -2} or {2, -2, 3, -3}) do
            local x, y = g.x + f*dx - offset*dy, g.y + f*dy + offset*dx
            if x >= 0 and y >= 0 and d2(x, y, g.x, g.y) <= range * range
                and not M.tower_near(view, x, y, 9)
                and not M.stalled_site(view, memory, class, x, y)
                and #ai.seen{enemy = true, armed = true, near = {x, y, 7}, limit = 1} == 0
                and #ai.memory{buildings = true, armed = true, near = {x, y, 10}, limit = 1} == 0
                and ai.reach(tx, ty, x, y) and ai.find_site(class, x, y, {max = 0, margin = true}) then
                print(string.format("classic_lua fort.face gate=%d,%d home=%d,%d normal=%d,%d old=%d,%d site=%d,%d",
                    g.x, g.y, tx, ty, dx, dy, old_x, old_y, x, y))
                return x, y
            end
        end
    end
end

local function ordered_gates(tx, ty, near)
    local gates = {}
    for _, id in ipairs(ai.units{category = "building", built = true, near = near}) do
        local u = R.unit(id)
        if u and u.type:find(near and "^b_gate_" or "gate") then gates[#gates + 1] = u end
    end
    table.sort(gates, function(a, b)
        local da, db = d2(a.x, a.y, tx, ty), d2(b.x, b.y, tx, ty)
        if da ~= db then return da < db end
        return a.id < b.id
    end)
    return gates
end

-- A general tower request can serve a gate before filling in
-- another resource site. Never take a particular crew's request.
local function exposed_gate(view, memory, class)
    if not memory.walls or memory.walls.gate_x == 0 or view.era < ERA.copper
        or memory.t.deathmatch or memory.t.island or memory.t.planets then return end
    local tx, ty = R.town(view)
    if not tx then return end
    local range = tower_layout_range(R.class_of(class))
    local gates = ordered_gates(tx, ty, {tx, ty, 30})
    for _, g in ipairs(gates) do
        if not M.tower_near(view, g.x, g.y, range * range) then
            local x, y = forward_tower(view, memory, class, g, tx, ty, -1, -1)
            if x then return x, y end
        end
    end
end

-- the gates nearest the town first: a site within 5 tiles of a gate with no tower within reach, off the gate (2) and
-- the wall (4)
local function gate_tower_site(view, memory, class, search)
    local reach2 = tower_reach2(class)
    local tx, ty = R.town(view)
    local gates = ordered_gates(tx, ty)
    for _, g in ipairs(gates) do
        if not M.tower_near(view, g.x, g.y, reach2) then
            local x, y = search(class, g.x, g.y, {min = 3, max = 5})
            if x ~= nil then
                local fx, fy = forward_tower(view, memory, class, g, tx, ty, x, y)
                if fx then x, y = fx, fy end
                return x, y
            end
        end
    end
    return nil
end

-- the choke points of the town's land within 7 tiles of a town, none of the class within twice its range: the
-- choke point's tiles nearest the town first
local function choke_tower_site(view, memory, class, search)
    if ai.choke_point == nil then
        return nil
    end
    local _, range = tower_reach2(class)
    for _, d in ipairs(towns_nearest_first(view)) do
        local cx, cy = ai.choke_point(d.x, d.y, 1, 0, 1)
        if cx ~= nil and d2(cx, cy, d.x, d.y) < 50 and not M.tower_near(view, cx, cy, 4 * range * range) then
            local x, y = search(class, cx, cy, {min = 0, max = 3})
            -- Losing a foundation opens its tile again. A visible
            -- attacker can leave sight before the replacement crew
            -- arrives. Check the actual site, including recent hits.
            if x ~= nil then
                if R.danger_at(memory, x, y)
                        or #ai.memory{enemy=true, armed=true, near={x, y, 10}, limit=1} > 0 then
                    print(string.format("classic_lua choke.blocked site=%d,%d town=%d,%d", x, y, d.x, d.y))
                else
                    return x, y
                end
            end
        end
    end
    return nil
end

local guard_sites = {{3, 0}, {-3, 0}, {0, 3}, {0, -3}, {2, 2}, {-2, 2}, {2, -2}, {-2, -2}}
local outer_sites = {
    {4, 0}, {-4, 0}, {0, 4}, {0, -4}, {3, 2}, {3, -2}, {-3, 2}, {-3, -2},
    {2, 3}, {2, -3}, {-2, 3}, {-2, -3},
}

-- Continent membership can still include the floor of a settlement.
-- Check the nearby footprints when reserving a tower for the mine.
local function mine_buildings(x, y)
    local occupied = {}
    for _, id in ipairs(ai.units{category="building", near={x,y,10}}) do
        local b = R.unit(id)
        if b then
            local n = R.class_of(b.type).size or 1
            for i = b.x,b.x+n-1 do
                for j = b.y,b.y+n-1 do occupied[i*65536+j] = true end
            end
        end
    end
    return occupied
end

local function guard_ring(view, memory, class, u, tx, ty, front, outer)
    local info = R.class_of(class)
    local range = tower_layout_range(info)
    if range < 3 or (outer and (info.range or info.base_range or 0) < 400) then return end
    local offset = (info.size or 0) // 2
    local spacing = T.b(memory, "tower_spacing_k") * range // 1000
    -- Leave room for the miners. A tower facing the approach may
    -- overlap an older tower that does not reach the mine itself.
    if front then spacing = math.min(spacing, front.covered == 1 and 3 or range) end
    local sites = {}
    for i, delta in ipairs(outer and outer_sites or guard_sites) do
        local x, y = u.x + delta[1], u.y + delta[2]
        if x >= offset and y >= offset then
            local distance = front and d2(front.x, front.y, x, y) or d2(tx, ty, x, y)
            sites[#sites + 1] = {x = x - offset, y = y - offset, distance = distance, order = i}
        end
    end
    table.sort(sites, function(a, b)
        if a.distance ~= b.distance then return a.distance < b.distance end
        return a.order < b.order
    end)
    local fallback, occupied
    for _, site in ipairs(sites) do
        local x, y = site.x, site.y
        -- At the outer sites the tower is already clear of the mine.
        -- The footprint must fit, but it may border trees or cliffs.
        if not M.tower_near(view, x, y, spacing * spacing) and not R.enemy_near(x, y)
            and not R.danger_at(memory, x, y) and ai.reach(tx, ty, x, y)
            and ai.find_site(class, x, y, {max = 0, margin = not outer}) then
            -- The builder can finish the tower from the short side
            -- of a narrow shore and end up trapped. Prefer a site in
            -- the same ring that leaves a route back to the mine.
            if not front then return x, y end
            occupied = occupied or mine_buildings(u.x, u.y)
            if not M.blocks_cutters(view, memory, class, x, y, occupied) then return x, y end
            fallback = fallback or site
        end
    end
    if fallback then return fallback.x, fallback.y end
end

-- A tower requested by the economy has a particular crew to protect.
-- A different drop site can become the builder's first choice while the
-- order waits, and the original crew may have moved on.
local function crew_tower_site(view, memory, class, request)
    if not request or view.era < ERA.copper or memory.t.deathmatch then return end
    local tx, ty = R.town(view)
    local u = R.unit(request)
    if not tx or not u or R.gatherers(request) == 0 or not R.in_claim(view, memory, u.x, u.y)
        or R.danger_at(memory, u.x, u.y) or not ai.reach(tx, ty, u.x, u.y) then
        return
    end
    local x, y = guard_ring(view, memory, class, u, tx, ty)
    if x then
        print(string.format("classic_lua tower.guard target=%d site=%d,%d workers=%d", request, x, y,
            R.gatherers(request)))
        return x, y
    end
end

-- Face out from town and leave room at the mine for a settlement.
function M.claim_site(view, memory, tower, ore)
    local tx, ty = R.town(view)
    if not tx or R.gatherers(ore.id) > 0 or M.tower_near(view, ore.x, ore.y, 8^2)
            or not Dispatch.objective_ready(memory, ore.x, ore.y) then return end
    return guard_ring(view, memory, tower, ore, tx, ty, {x=2*ore.x-tx,y=2*ore.y-ty})
end

-- Use a spare Stone tower to claim a route while it is still clear.
-- Keep the first tower for home.
function M.forward_post(view, memory, tower)
    if view.era ~= ERA.stone or #R.of_type(tower) == 0 then return end
    local tx, ty = R.town(view)
    local ore = R.forward_gold(view, memory, function(u)
        return not R.enemy_near(u.x, u.y) and not R.danger_at(memory, u.x, u.y)
            and not M.tower_near(view, u.x, u.y, 8^2)
            and Dispatch.objective_ready(memory, u.x, u.y)
            and not R.tower_risk(memory, {x=tx, y=ty}, u, true) and ai.reach(tx, ty, u.x, u.y)
    end)
    if ore then
        local x, y = guard_ring(view, memory, tower, ore, tx, ty, {x=2*ore.x-tx,y=2*ore.y-ty})
        if x then return x, y, ore end
    end
end

local function covers_mine(towers, ore, offset)
    local count = 0
    for _, id in ipairs(towers) do
        local tower = R.unit(id)
        if tower and d2(ore.x, ore.y, tower.x + offset, tower.y + offset) * 10000 <= (tower.range or 0)^2 then
            count = count + 1
            if count == 2 then break end
        end
    end
    return count
end

-- Protect a real investment even if the settlement was built beyond
-- the initial claim. Prefer a mine close to a known enemy town. Before
-- contact, put the tower on the side away from our own town.
function M.outpost_site(view, memory, class, reinforce, minimum)
    local tx, ty = R.town(view)
    if not tx then return end
    local towers = R.of_type(class)
    if #towers == 0 then return end
    local offset = (R.class_of(class).size or 0) // 2
    local sites = {}
    for _, center in ipairs(R.state(memory).centres) do
        if center.active then
            for _, id in ipairs(center.u) do
                local ore = R.unit(id)
                if ore and (ore.kind == "gold" or ore.kind == "iron") and (ore.amount or 0) > 0
                        and R.gatherers(id) >= (minimum or 1) and d2(tx, ty, ore.x, ore.y) >= 10^2
                        and (not minimum or Dispatch.objective_ready(memory, ore.x, ore.y))
                        and R.drop_near(ore.x, ore.y, 3)
                        and not R.danger_at(memory, ore.x, ore.y) and not R.enemy_near(ore.x, ore.y)
                        and ai.reach(tx, ty, ore.x, ore.y) then
                    local front = {id=id, ore=ore, x=2*ore.x-tx, y=2*ore.y-ty, home=d2(tx, ty, ore.x, ore.y)}
                    front.covered = covers_mine(towers, ore, offset)
                    for _, enemy in ipairs(view.enemies or {}) do
                        if enemy.town_x and enemy.town_x >= 0 then
                            local d = d2(enemy.town_x, enemy.town_y, ore.x, ore.y)
                            if not front.distance or d < front.distance then
                                front.x, front.y, front.distance = enemy.town_x, enemy.town_y, d
                            end
                        end
                    end
                    -- A forward patch shortens the opponent's approach.
                    -- A rear patch can still become a frequent raid target.
                    local deaths = memory.army and memory.army.deaths
                    local lost = deaths and deaths[(ore.x // 9)*1000 + ore.y // 9] or 0
                    local close = front.distance and front.home >= 16^2
                        and front.distance * 4 <= d2(tx, ty, front.x, front.y) * 3
                    if front.covered == 0 or (reinforce and front.covered == 1 and (lost >= 2 or close)) then
                        sites[#sites + 1] = front
                    end
                end
            end
        end
    end
    table.sort(sites, function(a,b)
        if a.covered ~= b.covered then return a.covered < b.covered end
        if a.distance ~= b.distance then return a.distance < b.distance end
        if a.home ~= b.home then return a.home > b.home end
        return a.id < b.id
    end)
    for i = 1, math.min(3, #sites) do
        local site = sites[i]
        local x, y = guard_ring(view, memory, class, site.ore, tx, ty, site)
        -- Storage, trees or terrain can block every close site. Give
        -- the first unprotected mine one more ring inside firing range.
        if not x and i == 1 and site.covered == 0 then
            x, y = guard_ring(view, memory, class, site.ore, tx, ty, site, true)
        end
        if x then return x, y, site.id, site.covered end
    end
end

-- Use an already requested tower for the largest unprotected farm
-- crew. A named mine guard or a planned gate still has first choice.
local function field_tower_site(view, memory, class)
    local alarm = memory.army and memory.army.field_alarm
    if not alarm or class ~= T.guard(view) or view.era < ERA.copper
        or memory.t.deathmatch or memory.t.island or memory.t.planets then return end
    local tx, ty = R.town(view)
    if not tx then return end
    local info = ai.class(class)
    local range = tower_layout_range(info)
    if range < 4 then return end
    local spacing = T.b(memory, "tower_spacing_k") * range // 1000
    local offset = (info.size or 0) // 2
    local half = (R.class_of(C.granary).size or 0) // 2
    local reach = math.max(range, (info.range or 0) // 100)
    local farm = memory.civ and memory.civ.farm_type or C.farm
    local best, fields
    for _, id in ipairs(R.of_type(C.granary)) do
        local g = R.unit(id)
        if alarm[id] and view.time < alarm[id] and g and g.built and R.in_claim(view, memory, g.x, g.y)
                and not M.tower_near(view, g.x + half - offset, g.y + half - offset, reach * reach)
                and not R.danger_at(memory, g.x, g.y) and not R.enemy_near(g.x, g.y) then
            local crew = {}
            for _, fid in ipairs(ai.units{type = farm, built = true, near = {g.x, g.y, 3}}) do
                local f = R.unit(fid)
                if f and f.built and math.abs(f.x-g.x) <= 2 and math.abs(f.y-g.y) <= 2
                    and R.gatherers(fid) > 0 then
                    crew[#crew+1] = f
                end
            end
            if #crew >= 4 and (not fields or #crew > #fields) then
                best, fields = g, crew
            end
        end
    end
    if not best then return end
    -- Use current range for coverage and base range for spacing.
    -- Prefer a short walk from town when two sites cover the same crew.
    local sx, sy, covered, distance = nil, nil, 3
    for _, d in ipairs({{3,0}, {-3,0}, {0,3}, {0,-3}, {3,2}, {-3,2}, {3,-2}, {-3,-2},
                        {2,3}, {-2,3}, {2,-3}, {-2,-3}, {4,0}, {-4,0}, {0,4}, {0,-4}}) do
        local x, y = best.x + half + d[1] - offset, best.y + half + d[2] - offset
        if x >= 0 and y >= 0 then
            local n, dd = 0, d2(x, y, tx, ty)
            for _, f in ipairs(fields) do
                if d2(x + offset, y + offset, f.x + half, f.y + half) <= reach * reach then n = n + 1 end
            end
            if (n > covered or n == covered and distance and dd < distance)
                    and not M.tower_near(view, x, y, spacing * spacing) and not R.enemy_near(x, y)
                    and not R.danger_at(memory, x, y) and not M.stalled_site(view, memory, class, x, y)
                    and ai.reach(tx, ty, x, y) and ai.find_site(class, x, y, {max=0, margin=false}) then
                sx, sy, covered, distance = x, y, n, dd
            end
        end
    end
    if sx then
        print(string.format("classic_lua tower.fields granary=%d at=%d,%d workers=%d covered=%d site=%d,%d until=%d",
            best.id, best.x, best.y, #fields, covered, sx, sy, alarm[best.id]))
        return sx, sy, math.min(2, #fields-4)
    end
end

-- FindTowerSite: an island map's coasts first; then the centres with a drop site, the active ones nearest the town
-- first; then the gates; then the choke points by the towns
local function find_tower_site(view, memory, class)
    local rm = R.state(memory)
    local tx, ty = R.town(view)
    if tx == nil then
        return nil
    end
    local cx, cy = coast_tower_site(view, memory, class)
    if cx ~= nil then
        return cx, cy
    end
    -- A single centre can consume the whole turn's search budget.
    -- Resume at a ring, including gate and choke point probes after
    -- the resource patches. Rebuild the order from the current map.
    -- A changed list can skip a new site for at most this search.
    local search = R.find_site
    local skip, probes = 0, 0
    if memory.spears and view.era >= ERA.copper and class == T.guard(view)
            and not memory.t.island and not memory.t.deathmatch and not memory.t.planets then
        if R.site_budget_spent() then return end
        local last = rm.tower_search
        if last and last.class == class and last.x == tx and last.y == ty then skip = last.done end
        rm.tower_search = nil
        search = function(kind, x, y, options)
            probes = probes + 1
            if probes <= skip or rm.tower_search then return end
            local sx, sy = R.find_site(kind, x, y, options)
            if R.site_budget_spent() then
                rm.tower_search = {class=class, x=tx, y=ty, done=probes-1}
            end
            return sx, sy
        end
    end
    local function finish(why, x, y)
        if skip > 0 and x then
            print(string.format("classic_lua tower.resume skip=%d probe=%d why=%s site=%d,%d", skip, probes, why, x, y))
        end
        return x, y
    end
    local order = {}
    for _, c in ipairs(rm.centres) do
        local d = M.centre_drop(memory, c)
        if d ~= nil then
            order[#order + 1] = {c = c, key = (c.active and 0 or (1 << 40)) + d2(d.x, d.y, tx, ty)}
        end
    end
    table.sort(order, function(a, b)
        if a.key ~= b.key then
            return a.key < b.key
        end
        return (a.c.u[1] or 0) < (b.c.u[1] or 0)
    end)
    for _, o in ipairs(order) do
        local x, y = centre_tower_site(view, memory, o.c, class, search)
        if x ~= nil then
            return finish("centre", x, y)
        end
    end
    local gx, gy = gate_tower_site(view, memory, class, search)
    if gx ~= nil then
        return finish("gate", gx, gy)
    end
    return finish("choke", choke_tower_site(view, memory, class, search))
end

-- A site can fit eight fields that the workers will all avoid.
-- Check the same influence cells as the workers. At the edge of
-- a cell, some of the planting positions can still be usable.
local function fields_blocked(x, y)
    -- A raid can move on before the fields open. Check for a known
    -- armed building in the influence cells around the proposed site.
    local held = false
    for _, m in ipairs(ai.memory{enemy = true, armed = true, buildings = true}) do
        if math.abs(m.x // 9 - x // 9) <= 1 and math.abs(m.y // 9 - y // 9) <= 1 then
            held = true
            break
        end
    end
    if not held then return false end
    for dy = -2, 2, 2 do
        for dx = -2, 2, 2 do
            if (dx ~= 0 or dy ~= 0) and not R.enemy_near(x + dx, y + dy) then
                return false
            end
        end
    end
    return true
end

-- Prefer a full ring near town. Search farther only when the inner ring
-- cannot fit seven fields. The engine checks the actual planting sites.
local function find_granary_site(view, memory, backup)
    local retry = memory.bm and memory.bm.granary_retry
    if retry then
        if view.time < retry and view.field_wait then
            return nil
        end
        memory.bm.granary_retry = nil
    end
    local tx, ty = R.town(view)
    if not tx then
        local centre = R.state(memory).centres[1]
        if not centre then return nil end
        tx, ty = centre.x, centre.y
    end
    -- Even the corners of the square search must fit inside the claim.
    local claim = memory.t.personality.claim_range and R.claim_range(memory) or R.CLAIM_MAX
    local limit = math.min(30, claim * 7 // 10)
    local x, y, plots
    local blocked = false
    local function search(lo, hi, margin)
        local sx, sy, n = R.find_site(C.granary, tx, ty, {
            min = lo, max = hi, margin = margin, safe = true, farms = true,
        })
        -- An older executable can accept the options and return only x,y.
        -- Keep its first valid site without reporting a made-up plot count.
        if sx and (not x or (n or 0) > (plots or 0)) and not R.danger_at(memory, sx, sy)
                and not M.stalled_site(view, memory, C.granary, sx, sy) and not remote_blocked(memory,sx,sy) then
            if R.enemy_near(sx, sy) and (backup or fields_blocked(sx, sy)) then
                blocked = true
                return
            end
            x, y, plots = sx, sy, n
        end
    end
    local near = math.min(13, limit)
    if backup then
        -- Try the inner ring before looking farther out. Three plots
        -- near home can produce food while the larger site is cut off.
        local inner = math.min(8, near)
        search(4, inner, false)
        if (plots or 0) < 3 and inner < near then search(inner + 1, near, false) end
        if not plots or plots < 3 then return nil end
        print(string.format("classic_lua granary.site x=%d y=%d plots=%d relief=1", x, y, plots))
        return x, y
    end
    search(4, near, true)
    if (plots or 0) < 7 and near < limit then search(near + 1, limit, true) end
    -- A partial comparison can make a cramped plot look like the best
    -- one in town. Retry before committing the builder or expanding.
    if R.site_budget_spent() then return nil end
    local detail = ""
    if (plots or 0) < 4 then
        -- On a cramped coast try the exact footprints without an extra
        -- border. A miss lets start_building expand a small claim.
        search(4, limit, false)
        if blocked and not x then
            -- A large site under attack can hide a smaller safe one.
            for lo = 4, limit, 5 do
                search(lo, math.min(lo + 4, limit), false)
                if (plots or 0) >= 7 or R.site_budget_spent() then break end
            end
        end
        if R.site_budget_spent() then return nil end
        if plots and plots < 4 then
            if claim < R.CLAIM_MAX then return nil end
            local wait
            wait, detail = view.field_wait, view.field_reason or ''
            if wait then
                M.state(memory).granary_retry = view.time + 60000
                print(string.format("classic_lua granary.defer plots=%d%s", plots, detail))
                return nil
            end
        end
    end
    if plots then
        print(string.format("classic_lua granary.site x=%d y=%d plots=%d%s", x, y, plots, detail))
    end
    return x, y   -- the third return slot is reserved for an existing foundation id
end

-- A tight hospital site can seal the strip where a factory places
-- new guns. Its other side can stay open, leaving some recruits
-- stranded even when other guns from the same factory can leave.
local function seals_factory(view, memory, class, x, y)
    if class ~= C.hospital then return false end
    local exits = {}
    for _, id in ipairs(ai.units{type=C.siege_factory, near={x,y,6}}) do
        local u = R.unit(id)
        if u then
            local n = R.class_of(u.type).size or 1
            for i = 0, n-1 do
                exits[#exits+1] = (u.x-1)*65536 + u.y+i
                exits[#exits+1] = (u.x+n)*65536 + u.y+i
                exits[#exits+1] = (u.x+i)*65536 + u.y-1
                exits[#exits+1] = (u.x+i)*65536 + u.y+n
            end
        end
    end
    return #exits > 0 and M.blocks_cutters(view, memory, class, x, y, mine_buildings(x, y), exits)
end

-- Leave room around the building if possible. In a crowded town
-- check the entire footprint before accepting a tighter site.
local function close_to_town(view, memory, class, tx, ty, near, last)
    local x, y = R.find_site(class, tx, ty, {min = near, max = 12, margin = true, safe = true})
    if x and d2(x, y, tx, ty) <= 144 then return x, y end
    for ring = near + 2, last do
        x, y = R.find_site(class, tx, ty, {min = ring, max = ring, safe = true})
        if x and d2(x, y, tx, ty) <= 144 and M.drop_footprint_fits(class, x, y)
                and not M.blocks_cutters(view, memory, class, x, y)
                and not seals_factory(view, memory, class, x, y) then
            return x, y
        end
        if R.site_budget_spent() then return nil end
    end
end

-- FindCenterSite: a settlement at a centre without a drop site; a temple, university or hospital at one with a drop
-- site (those within 20 tiles of the town first). DEVIATION: the area effects' order is not ported
local function find_center_site(view, memory, class)
    local rm = R.state(memory)
    if class == C.settlement then
        for _, c in ipairs(rm.centres) do
            if M.centre_drop(memory, c) == nil and #c.u > 0 then
                local x, y = centre_settlement_site(memory, c)
                if x ~= nil then
                    return x, y
                end
            end
        end
        return nil
    end
    local list = {}
    for _, c in ipairs(rm.centres) do
        if M.centre_drop(memory, c) ~= nil then
            list[#list + 1] = c
        end
    end
    -- Idle guards look for a hospital within twelve tiles of town.
    if class == C.hospital and #list > 0 and view.era >= ERA.copper and not memory.t.deathmatch then
        local tx, ty = R.town(view)
        if tx and #ai.units{type = class, near = {tx, ty, 12}, limit = 1} == 0 then
            local x, y = close_to_town(view, memory, class, tx, ty, 3, 11)
            if x or R.site_budget_spent() then return x, y end
        end
    end
    nearest_home_first(view, list)
    return R.scan_sites(memory, "centre_" .. class, list, function(c)
        return R.find_site(class, c.x, c.y, {
            min = 2, max = math.min(30, radius(memory) + 5), margin = true, safe = view.era >= ERA.copper,
        })
    end)
end

-- Each ring returns the first legal anchor. Its footprint can fail the
-- tighter checks forever. Try one other part of town per completed
-- search. A 5 by 5 grid of overlapping patches covers the inner town.
local function factory_corner(view, memory, class, tx, ty)
    local bm = M.state(memory)
    local i = bm.factory_probe or 0
    local dx, dy = i % 5 - 2, i // 5 - 2
    local x, y = R.find_site(class, tx + dx * 4, ty + dy * 4, {max=2, safe=true})
    if R.site_budget_spent() then return end
    bm.factory_probe = (i + 1) % 25
    if not x then return end
    local d = d2(tx, ty, x, y)
    if d >= 16 and d <= 144 and ai.reach(tx, ty, x, y)
            and M.drop_footprint_fits(class, x, y) and not M.blocks_cutters(view, memory, class, x, y)
            and not R.enemy_near(x, y) and not R.danger_at(memory, x, y) then
        if view.time >= (bm.next_factory_log or 0) then
            bm.next_factory_log = view.time + 60000
            print(string.format("classic_lua factory.corner at=%d,%d probe=%d", x, y, i))
        end
        return x, y
    end
end

local function first_factory(view, memory, class)
    return class == C.siege_factory and view.era >= ERA.bronze and U().hire_for_jobs(memory)
        and #ai.units{type = class, limit = 1} == 0
end

-- If a distant trainer needs a builder already on site, try to keep
-- the order in town. Examine twelve anchors per attempt. Stepping
-- by 101 visits all 625 positions before repeating, even if the same
-- unsafe tile wins the normal search on every attempt.
local function spare_trainer(view, memory, class, tx, ty)
    local bm = M.state(memory)
    for _ = 1, 12 do
        local i = bm.trainer_probe or 0
        bm.trainer_probe = (i + 101) % 625
        local dx, dy = i % 25 - 12, i // 25 - 12
        local r = dx * dx + dy * dy
        local x, y = tx + dx, ty + dy
        if r >= 4^2 and r <= 12^2 and ai.can_place(class, x, y) and ai.danger(x, y) == 0
                and ai.reach(tx, ty, x, y) and M.drop_footprint_fits(class, x, y)
                and not R.danger_at(memory, x, y) and not R.enemy_near(x, y)
                and not M.blocks_cutters(view, memory, class, x, y) then
            return x, y
        end
    end
end

function M.trainer_fallback(view, memory, class, x, y)
    if not trainer(class) then return end
    local limit = builder_range2(memory, {type=class, x=x, y=y, planned_trainer=true})
    if not limit or limit > 8^2 or require("lib.groups").over_share(780) then return end
    local tx, ty = R.town(view)
    if tx then return spare_trainer(view, memory, class, tx, ty) end
end

-- FindProductionSite: the active centres nearest the town centre first
local function find_production_site(view, memory, class)
    -- All trainer sites use R.find_site. Once it has declined a
    -- probe, scanning every centre again cannot turn up another
    -- candidate on this step. Other site types have their own rules.
    if R.site_budget_spent() then return nil end
    -- A distant site can leave the first battery behind at departure.
    if first_factory(view, memory, class) then
        local tx, ty = R.town(view)
        if tx then
            local x, y = close_to_town(view, memory, class, tx, ty, 4, 12)
            if x or R.site_budget_spent() then return x, y end
            x, y = factory_corner(view, memory, class, tx, ty)
            if x or R.site_budget_spent() then return x, y end
        end
    end
    local rm = R.state(memory)
    local list = {}
    for _, c in ipairs(rm.centres) do
        if c.active and M.centre_drop(memory, c) ~= nil then
            list[#list + 1] = c
        end
    end
    nearest_home_first(view, list)
    for _, c in ipairs(list) do
        local x, y = centre_production_site(view, memory, c, class)
        if x ~= nil or R.site_budget_spent() then return x, y end
    end
    -- (the town centre's own centre when no centre has a drop site yet)
    local tx, ty = R.town(view)
    if tx ~= nil then
        return R.find_site(class, tx, ty, {
            min = 2, max = math.min(30, radius(memory) + 5), far = true, margin = true, safe = view.era >= ERA.copper,
        })
    end
    return nil
end

-- FindShoreSite: the first water site tile (CollectSiteTiles(2): the largest water body's tiles by the shore of the
-- town's land, nearest the town first; ai.water_sites) more than sqrt(75) tiles from every dock and navy yard, where
-- the dock can stand with no enemy near and a builder can reach it. DEVIATIONS (fog): the explored site tiles,
-- the 128 nearest, collected again every 60 s (the classic collects the whole map's once); CanBuildAt's strict rules are
-- ai.can_place's
local WATER_SITES_MS = 60000

local function water_sites(view, memory)
    local bm = M.state(memory)
    local tx, ty = R.town(view)
    if tx == nil then
        return {}
    end
    if bm.water_sites == nil or view.time - bm.water_sites_at >= WATER_SITES_MS then
        bm.water_sites = ai.water_sites(tx, ty, {max = 128})
        bm.water_sites_at = view.time
    end
    return bm.water_sites
end
M.water_sites = water_sites

local STALL_MEMORY_MS = 600000

-- Share the two-failure limit with builders who explicitly report
-- a blocked site. Keep the original window while retries continue.
function M.record_stall(view, bm, class, x, y)
    bm.stalls = bm.stalls or {}
    local key = string.format("%s@%d,%d", class, x, y)
    local st = bm.stalls[key]
    if st and st.forever then return end
    if not st or view.time - st.t > STALL_MEMORY_MS then
        st = {n=0, t=view.time, class=class, x=x, y=y}
        bm.stalls[key] = st
    end
    st.n = st.n + 1
end

-- A dock can disappear before the builder gets a chance to report
-- a blocked site. Inspect each receipt once, before cancelling any
-- orders. A surviving foundation needs no special handling.
function M.verify_dock(view, bm)
    local order = bm.last_dock
    if not order then return end
    bm.last_dock = nil
    if ai.unit(order.id) then return end
    M.record_stall(view, bm, C.dock, order.x, order.y)
    print(string.format("classic_lua dock.missing id=%d at=%d,%d", order.id, order.x, order.y))
end

-- New (AI_RESEARCH 8.97): a site never used again for the class, within 4 tiles (econ.lua: a dock whose ships could
-- not get out)
function M.forbid_site(memory, class, x, y)
    local bm = M.state(memory)
    bm.stalls = bm.stalls or {}
    bm.stalls[string.format("%s@%d,%d", class, x, y)] = {n = 2, t = 0, class = class, x = x, y = y, forever = true}
end

-- a site within 2 tiles of one that stalled twice for the class in the last ten minutes (cancel_stalled; the
-- foundation's place and the site's tile may differ by its footprint)
local function stalled_site(view, memory, class, x, y)
    local stalls = M.state(memory).stalls or {}
    for _, key in ipairs(ai.keys(stalls)) do
        local st = stalls[key]
        local r = st.forever and 4 or 2
        if st.class == class and st.n >= 2 and (st.forever or view.time - st.t <= STALL_MEMORY_MS)
                and math.abs(st.x - x) <= r and math.abs(st.y - y) <= r then
            return true
        end
    end
    return false
end
M.stalled_site = stalled_site

-- While miners unload, the closest tile can be occupied. Avoid that
-- exact tile on the first retry. Nearby tiles stay available unless
-- the site stalled twice. lib.place.spot accepts the same tile keys.
function M.blocked_tiles(view, memory, class)
    local blocked
    for _, st in pairs(M.state(memory).stalls or {}) do
        if st.class == class and (st.forever or view.time - st.t <= STALL_MEMORY_MS) then
            blocked = blocked or {}
            blocked[st.x .. "," .. st.y] = true
        end
    end
    return blocked
end

-- A dock against the edge of the diamond can seal its own launch
-- pocket. Prefer sites with room for the dock, exit and first turn.
-- Probe the map boundary only, without reading unexplored terrain.
local function launch_room(x, y)
    return ai.tile(x - 3, y - 3) ~= nil and ai.tile(x + 3, y + 3) ~= nil
       and ai.tile(x - 3, y + 3) ~= nil and ai.tile(x + 3, y - 3) ~= nil
end

-- Only check whether a worker could get to the proposed port. The
-- final assignment still uses the nearest free citizen. Workers on
-- the same tile have the same approach, even under a home alarm.
local function shore_crew()
    local workers, seen = {}, {}
    for _, u in ipairs(M.available_citizens()) do
        local col = seen[u.x]
        if not col then
            col = {}
            seen[u.x] = col
        end
        if not col[u.y] and Dispatch.can_join(u.id, "repair", nil) then
            col[u.y] = true
            workers[#workers+1] = u
        end
    end
    -- ai.reach compares nonzero land mass IDs. A single worker on
    -- another island should add one shore check per site, not one
    -- for every worker in town. Bound the grouping work as well.
    local leads, origin = {}, {}
    for i, u in ipairs(workers) do
        for j = 1, math.min(8, #leads) do
            local a = leads[j]
            if ai.reach(a.x, a.y, u.x, u.y) then
                origin[i] = j
                break
            end
        end
        if not origin[i] then
            leads[#leads+1] = u
            origin[i] = #leads
        end
    end
    return workers, leads, origin
end

local function can_reach_port(memory, class, x, y, crew, leads, origin)
    local lands = footprint_lands(x, y, class)
    local connected, any = {}, false
    for j, u in ipairs(leads) do
        connected[j] = reaches(u, x, y, lands)
        any = any or connected[j]
    end
    if not any then return false end
    -- Workers on the same land mass can face different threats.
    -- Keep the original order of route and reservation checks.
    local site = {type=class, x=x, y=y}
    for i, u in ipairs(crew) do
        if connected[origin[i]]
                and (not memory.dispatch or R.travel_clear(memory, u, site, "build", true)) then
            return true
        end
    end
    return false
end

-- A legal site can still leave a completed ship stuck in the yard.
-- Prefer open water across the two-tile footprint and its first
-- ring. A deep tile counts twice as much as a shallow tile. Keep
-- the nearest equally open site and stop after 12 deep tiles'
-- worth of room. The building and builder checks still apply.
function M.water_room(x, y)
    local total = 0
    for dy = -1, 2 do
        for dx = -1, 2 do
            local t = ai.tile(x+dx, y+dy)
            if t and t.sea and t.sea > 0 and (t.terrain == 1 or t.terrain == 10) then
                total = total + (t.terrain == 1 and 2 or 1)
            end
        end
    end
    return total
end

local function find_shore_site(view, memory, class)
    local sites = water_sites(view, memory)
    if #sites == 0 then
        return nil
    end
    local docks = {}
    for _, t in ipairs({C.dock, C.navy_yard}) do
        for _, id in ipairs(ai.units{type = t}) do
            local u = R.unit(id)
            if u ~= nil then
                docks[#docks + 1] = u
            end
        end
    end
    -- For the first navy yard, keep a second choice seven tiles from
    -- existing docks if the wider spacing leaves only edge sites.
    local first_yard = class == C.navy_yard and #ai.units{type = C.navy_yard} == 0
    local asked, fallback, compact = 0, nil, nil
    local yard = class == C.navy_yard and memory.t.island and memory.t.deathmatch
        and view.era >= ERA.atomic_modern
    local best
    local crew, leads, origin
    for i, s in ipairs(sites) do
        -- Even rejected sites compare against every existing port.
        -- Cap that scan too, including coasts with no placeable tile.
        if i % 8 == 1 and require("lib.groups").over_share(820) then break end
        local x, y = s[1], s[2]
        local clearance = 76
        for _, u in ipairs(docks) do
            clearance = math.min(clearance, d2(u.x, u.y, x, y))
        end
        local near = clearance <= 75 and (not first_yard or compact ~= nil or clearance <= 49)
        -- New (AI_RESEARCH 8.89): not a site that stalled twice (stalled_site). start_building tested only the site
        -- found, and this search returned the same nearest site every time: a dock between two of the player's own
        -- towers stalled, was barred ten minutes, then was chosen again, while no other site was looked at
        if not near and ai.can_place(class, x, y) and not R.enemy_near(x, y) and not stalled_site(view, memory, class, x, y) then
            -- (the classic asks FindBuilderForTile at every site; the port at the first 48 placeable sites, for the
            -- step's budget)
            if not crew then crew, leads, origin = shore_crew() end
            if #crew == 0 then break end
            if can_reach_port(memory, class, x, y, crew, leads, origin) then
                if launch_room(x, y) then
                    if yard then
                        local score = M.water_room(x, y)
                        if not best or score > best then best, compact = score, s end
                        if best >= 24 then break end
                    elseif clearance > 75 then
                        return x, y
                    else
                        compact = s
                    end
                elseif #docks == 0 then
                    fallback = fallback or s
                end
            end
            asked = asked + 1
            -- A single coast can require a route check for every
            -- available builder at each site. Leave room for the
            -- rest of the turn and keep any usable fallback below.
            if asked >= 48 or require("lib.groups").over_share(780) then
                break
            end
        end
    end
    -- Keep a first port possible even on a narrow coast.
    fallback = compact or fallback
    if fallback ~= nil then
        return fallback[1], fallback[2]
    end
    return nil
end

-- the house site (EECPResourceCenter::FindBuildSite(house) through QueueMoraleBuilding): next to the centre's drop
-- site within its morale radius. DEVIATION: the morale effect's area is approximated by 8 tiles round the drop site
function M.house_site(memory, d)
    return R.find_site(C.house, d.x, d.y, {min = d.size // 2 + 2, max = 8, margin = true})
end

-- Look for a replacement on safe ground before sending more workers
-- across a lost approach. Keep the original request if town is full.
local function civic_site(view, memory, class, search)
    local x, y = search(view, memory, class)
    if x and remote_blocked(memory, x, y) then
        local tx, ty = R.town(view)
        if tx then
            local ax, ay = R.find_site(class, tx, ty, {min=2, max=11, safe=true, margin=true})
            if ax then return ax, ay end
        end
    end
    return x, y
end

-- FindSite
function M.find_site(view, memory, class)
    if class == C.granary then
        return find_granary_site(view, memory)
    elseif class == C.dock or class == C.navy_yard then
        return find_shore_site(view, memory, class)
    elseif class == C.settlement then
        return find_center_site(view, memory, class)
    elseif class == C.temple or class == C.university or class == C.hospital then
        return civic_site(view, memory, class, find_center_site)
    elseif class == T.guard(view) or class == C.priest_tower then
        return find_tower_site(view, memory, class)
    elseif class == C.barracks or class == C.archery_range or class == C.siege_factory or class == C.stable
        or class == C.tank_factory or class == C.cyber_factory or class == C.cyber_lab then
        return civic_site(view, memory, class, find_production_site)
    elseif class == C.farm or class == C.robotic_farm then
        -- an unbuilt farm foundation of the granary
        for _, id in ipairs(ai.units{type = class}) do
            local u = R.unit(id)
            if u ~= nil and not u.built and u.hp == 1 and (class ~= view.field_class
                or not R.danger_at(memory, u.x, u.y) and not R.enemy_near(u.x, u.y)) then
                return u.x, u.y, id
            end
        end
        return nil
    end
    -- Other sites use the town centre rings.
    local tx, ty = R.town(view)
    if tx == nil then
        return nil
    end
    if class == C.space_dock then
        -- Space docks straddle the coast. The engine checks their border
        -- and launch side, so a full extra ring of land is unnecessary.
        return R.find_site(class, tx, ty, {max = 30})
    end
    return R.find_site(class, tx, ty, {min = 3, max = 20, margin = true})
end

-- ---------------------------------------------------------------------------------------------------------------
-- One farmer may take several minutes to finish a tower. Help only
-- with spare local citizens. Keep the miners and woodcutters at work.
local function help_tower(view, memory, x, y, builder, count)
    local farm = memory.civ and memory.civ.farm_type or C.farm
    local nearby = {}
    for _, u in ipairs(M.available_citizens()) do
        local dd = d2(x, y, u.x, u.y)
        if u.id ~= builder and dd <= 36 and ai.reach(u.x, u.y, x, y) then
            local target = u.action == "gather" and u.target and R.unit(u.target)
            if u.action == "idle" or target and target.type == farm then
                nearby[#nearby+1] = {id=u.id, score=dd + (u.action == "idle" and 0 or 50)}
            end
        end
    end
    table.sort(nearby, function(a,b)
        if a.score ~= b.score then return a.score < b.score end
        return a.id < b.id
    end)
    local ids = {builder}
    for i = 1, math.min(#nearby, count) do ids[i+1] = nearby[i].id end
    return ids
end

M.STALL_MEMORY_MS = STALL_MEMORY_MS

M.find_granary_site = find_granary_site
M.crew_tower_site = crew_tower_site
M.exposed_gate = exposed_gate
M.field_tower_site = field_tower_site
M.first_factory = first_factory
M.help_tower = help_tower
M.check_builder = check_builder

return M
