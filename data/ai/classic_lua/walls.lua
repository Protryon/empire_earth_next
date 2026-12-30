-- EECPWallManager in Lua (the classic port; ORIGIN in this folder): from the Copper Age, a wall across the way from
-- each enemy's centre to each own town centre or capitol, nearest enemy first, one every 30 s once the last one's
-- gate stands. The way is cut at a fraction of its length (the size table: 0.45-0.55, 0.3-0.4 or 0.15-0.25 of the
-- way, a wall of 20, 30 or 40 tiles; the fractions in thousandths), each step looked at across (ai.wall_stretches: the open stretches between
-- forests, cliffs and water, a land building near blocks it), the shortest open level stretch kept; none: the next
-- size, the 9th size the stretch nearest a gate. A finished wall gets its gate in the middle (ai.gate).
-- require("classic_lua.walls").
--
-- DEVIATIONS: ai.route (8-tile cells) supplies the waypoints if the wall route is unavailable. The enemy's
-- centre is the town the view knows (its capitol in the original); a wall piece lost is not queued again
-- (UnitLost's QueueBuildingAt); a stretch with units on it is not left out (EEGetUnitsOn).
-- Before starting or extending a line, check military support along its entire length. A minute
-- without cover retires the plan and cancels its unstarted foundations.
local ERA = require("lib.era")
local T = require("classic_lua.tune")
local R = require("classic_lua.resource")
local C = T.C

local M = {}

local function B()
    return require("classic_lua.build")
end

local d2 = R.d2

local WALLS = {
    [ERA.copper] = "b_wall_copper",
    [ERA.bronze] = "b_wall_bronze",
    [ERA.dark] = "b_wall_bronze",
    [ERA.middle] = "b_wall_middle",
    [ERA.renaissance] = "b_wall_middle",
    [ERA.imperial] = "b_wall_imperial",
    [ERA.industrial] = "b_wall_imperial",
    [ERA.atomic_ww1] = "b_wall_ww1",
    [ERA.atomic_ww2] = "b_wall_ww1",
    [ERA.atomic_modern] = "b_wall_ww1",
    [ERA.digital] = "b_wall_digital",
    [ERA.nano] = "b_wall_digital",
}

-- the size table (EECPWallManager::Update's first call): two players or fewer on a map with water, the middle of
-- the way first; else the end nearest the enemy first
local function sizes(memory)
    local s = {}
    local fr = {{450, 550}, {300, 400}, {150, 250}}
    local computers = 0
    for _, p in ipairs(ai.players()) do
        if not p.human and p.id > 0 then
            computers = computers + 1
        end
    end
    if memory.t.waterless or computers > 2 then
        fr = {{150, 250}, {300, 400}, {450, 550}}
    end
    for _, f in ipairs(fr) do
        for _, len in ipairs({20, 30, 40}) do
            s[#s + 1] = {a = f[1], b = f[2], len = len}
        end
    end
    return s
end

local function state(memory)
    local w = memory.walls
    if w == nil then
        w = {queue = {}, next_time = 0, plan = nil, gate_x = 0, gate_y = 0, seen = {}}
        memory.walls = w
    end
    return w
end

-- the enemy's centre (GetCenter: its capitol, else its first unit): the town the view knows, else the building of the
-- player the seat remembers (ai.memory). DEVIATION (fog): the classic reads every unit of the player
local function enemy_centre(view, player)
    for _, e in ipairs(view.enemies or {}) do
        if e.player == player and e.town_x ~= nil and e.town_x >= 0 then
            return e.town_x, e.town_y
        end
    end
    -- (its capitol first, then a town centre, then any of its buildings the seat remembers; a unit seen on the way
    -- is no centre)
    local best, rank
    for _, m in ipairs(ai.memory{player = player}) do
        local r = m.type == C.capitol and 0 or m.type == C.town_center and 1 or (R.class_of(m.type).building and 2 or nil)
        if r ~= nil and (best == nil or r < rank or (r == rank and m.id < best.id)) then
            best, rank = m, r
        end
    end
    if best ~= nil then
        return best.x, best.y
    end
    return nil
end

-- AddWalls: the unit's plans again, one an enemy with a known centre, the farthest first (taken from the back)
local function add_walls(view, memory, uid)
    local w = state(memory)
    local u = R.unit(uid)
    if u == nil then
        return
    end
    local keep = {}
    for _, q in ipairs(w.queue) do
        if q.unit ~= uid then
            keep[#keep + 1] = q
        end
    end
    local enemies = {}
    for _, e in ipairs(view.enemies or {}) do
        local ex, ey = enemy_centre(view, e.player)
        if ex ~= nil then
            enemies[#enemies + 1] = {player = e.player, d = d2(ex, ey, u.x, u.y)}
        end
    end
    table.sort(enemies, function(a, b)
        if a.d ~= b.d then
            return a.d > b.d
        end
        return a.player < b.player
    end)
    for _, e in ipairs(enemies) do
        keep[#keep + 1] = {unit = uid, enemy = e.player}
    end
    w.queue = keep
    w.next_time = view.time + 30000
end

-- Search each segment from the later waypoint back towards the
-- town. FindPath returns the reached tile first. A partial result
-- can begin many tiles short of the preceding segment. Keep its
-- usable steps and draw only the missing part of the survey line.
-- This line estimates the approach. Builders still need clearance.
local function refine_way(uid, pts)
    local way = {}
    for k = 2, #pts do
        local a, b = pts[k - 1], pts[k]
        local seg = ai.wall_path ~= nil and ai.wall_path(uid, b[1], b[2], a[1], a[2]) or {}
        if #seg < 2 then
            seg = ai.wall_line(a[1], a[2], b[1], b[2])
        else
            local prev, first = way[#way] or a, seg[1]
            if d2(prev[1], prev[2], first[1], first[2]) > 2 then
                local line = ai.wall_line(a[1], a[2], first[1], first[2])
                for j = 1, #line - 1 do way[#way + 1] = line[j] end
            end
        end
        for j = 1, #seg - 1 do
            way[#way + 1] = seg[j]
        end
    end
    way[#way + 1] = pts[#pts]
    return way
end

local function the_way(uid, fx, fy, tx, ty)
    local pts = ai.route(fx, fy, tx, ty, {}) or {}
    table.insert(pts, 1, {fx, fy})
    pts[#pts + 1] = {tx, ty}
    return refine_way(uid, pts)
end

-- the way from the wall planner's own path (ai.wall_route: the path manager's coarse request with the planner's
-- influence costs, from the enemy's centre to the town): reversed, its ends the unit and the centre, each step refined
-- with ai.wall_path from the later tile back to the earlier one (EECPWallManager::PlanWall)
local function route_way(uid, path, fx, fy, tx, ty)
    local pts = {}
    for k = #path, 1, -1 do
        pts[#pts + 1] = {path[k][1], path[k][2]}
    end
    if #pts < 2 then
        return nil
    end
    pts[1] = {fx, fy}
    pts[#pts] = {tx, ty}
    return refine_way(uid, pts)
end

-- HasEnemyNear can miss an idle guard tower. Check its last known
-- position even before it fires on the first wall crew.
local function guard_towers()
    local towers = {}
    for _, m in ipairs(ai.memory{enemy=true, armed=true, buildings=true}) do
        if m.type:find("^b_guard_tower_") then
            local radius = R.tower_radius(R.unit(m.id) or R.class_of(m.type))
            towers[#towers + 1] = {x=m.x, y=m.y, r2=radius * radius}
        end
    end
    return towers
end

local function check_tile(memory, x, y)
    if not require("classic_lua.dispatch").wall_ready(memory, x, y) then return false end
    if R.enemy_near(x, y) or R.danger_at(memory, x, y) then return false end
    if memory.worker_towers then
        local site = {x=x, y=y}
        if R.tower_risk(memory, site, site, true) then return false end
    end
    for _, t in ipairs(R.memo("wall_towers", guard_towers)) do
        if d2(x, y, t.x, t.y) <= t.r2 then return false end
    end
    return true
end

local function tile_clear(memory, x, y)
    local sites = R.memo("wall_sites", function() return {} end)
    local key = x * 65536 + y
    local w = memory.walls
    if w and w.pause and w.pause.tiles[key] then return false end
    if sites[key] == nil then sites[key] = check_tile(memory, x, y) end
    return sites[key]
end

local function line_clear(memory, line)
    for _, t in ipairs(line) do
        if not tile_clear(memory, t[1], t[2]) then return false end
    end
    return true
end

-- A crew assigned the far end can walk through the near end. Pause
-- all the pieces of this line together, even before the gate check.
local function active_line(memory, plan)
    return R.memo("wall_plan", function()
        local line = ai.wall_line(plan.ax, plan.ay, plan.bx, plan.by)
        local blocked
        if not line_clear(memory, line) then
            blocked = {}
            for _, t in ipairs(line) do blocked[t[1] * 65536 + t[2]] = true end
        end
        return {tiles=line, blocked=blocked}
    end)
end

function M.safe_site(memory, x, y)
    local plan = memory.walls and memory.walls.plan
    if plan then
        local blocked = active_line(memory, plan).blocked
        if blocked and blocked[x * 65536 + y] then return false end
    end
    return tile_clear(memory, x, y)
end

local function gate_near(x, y, r2)
    for _, id in ipairs(ai.units{category = "building"}) do
        local u = R.unit(id)
        if u ~= nil and u.type:find("gate") ~= nil and d2(u.x, u.y, x, y) <= r2 then
            return true
        end
    end
    return false
end

local function wall_near(x, y, r2)
    for _, id in ipairs(ai.units{category = "building"}) do
        local u = R.unit(id)
        if u ~= nil and u.type:find("wall") ~= nil and d2(u.x, u.y, x, y) <= r2 then
            return true
        end
    end
    return false
end

-- IsRunClear: the line 0.75 drop-off distances from every resource centre (unless ignored), and across the way
local function run_clear(memory, ax, ay, bx, by, way_set, ignore_centres)
    local line = ai.wall_line(ax, ay, bx, by)
    if not ignore_centres then
        local r = T.b(memory, "drop_off_distance") * 3 // 4
        for _, c in ipairs(R.state(memory).centres) do
            for _, t in ipairs(line) do
                if d2(c.x, c.y, t[1], t[2]) <= r * r then
                    return false
                end
            end
        end
    end
    for _, t in ipairs(line) do
        if way_set[t[1] * 65536 + t[2]] then
            return true
        end
    end
    return false
end

local function run_key(st)
    return st.ax .. "," .. st.ay .. "," .. st.bx .. "," .. st.by
end

local function earlier(a, b)
    if a.ax ~= b.ax then return a.ax < b.ax end
    if a.ay ~= b.ay then return a.ay < b.ay end
    if a.bx ~= b.bx then return a.bx < b.bx end
    return a.by < b.by
end

-- The previous pairwise distance tolerance could rank A before B,
-- B before C and C before A. Group by distance from a common minimum
-- so the shorter crossing wins within each band for every sort order.
local function rank_runs(runs, ux, uy, width)
    local nearest = math.huge
    for _, r in ipairs(runs) do
        r.distance = d2((r.ax + r.bx) // 2, (r.ay + r.by) // 2, ux, uy)
        nearest = math.min(nearest, r.distance)
    end
    local band = width * width + 1
    table.sort(runs, function(a, b)
        local da, db = (a.distance - nearest) // band, (b.distance - nearest) // band
        if da ~= db then return da < db end
        if a.len ~= b.len then return a.len < b.len end
        return earlier(a, b)
    end)
end

-- PlanWall: the way's stretch of this size looked at across, step by step
local function plan_wall(view, memory, q, way, ux, uy, line_ready)
    local sz = sizes(memory)[q.size]
    local half = sz.len // 2
    local way_set = {}
    for _, t in ipairs(way) do
        way_set[t[1] * 65536 + t[2]] = true
    end
    local first = #way * sz.a // 1000
    local last = #way * sz.b // 1000
    local runs = {}
    for i = math.max(1, first), last - 1 do
        local f, t = way[i], way[i + 1]
        if f == nil or t == nil then
            break
        end
        local sx, sy, ex, ey
        if f[1] == t[1] then
            sx, ex, sy, ey = f[1] - half, f[1] + half, f[2], f[2]
        elseif f[2] == t[2] then
            sx, ex, sy, ey = f[1], f[1], f[2] - half, f[2] + half
        else
            local endx, off
            if (f[1] < t[1] and f[2] < t[2]) or (t[1] < f[1] and t[2] < f[2]) then
                endx, off = half, -half
            else
                endx, off = -half, half
            end
            sx, sy = f[1] + off, f[2] + half
            ex, ey = f[1] + endx, f[2] - half
        end
        local blocked, stretches = ai.wall_stretches(sx, sy, ex, ey)
        if not blocked then
            local best, limit = nil, 99999
            for _, st in ipairs(stretches) do
                if st.len > 4 and st.len < limit and st.level and run_clear(memory, st.ax, st.ay, st.bx, st.by, way_set, false)
                        and not gate_near(st.ax, st.ay, 10) and not gate_near(st.bx, st.by, 10) then
                    best, limit = st, st.len
                end
            end
            if best ~= nil then
                runs[#runs + 1] = best
            else
                for _, st in ipairs(stretches) do
                    local key = run_key(st)
                    if not q.seen[key] and st.level and st.len >= 5
                            and run_clear(memory, st.ax, st.ay, st.bx, st.by, way_set, true)
                            and not wall_near(st.ax, st.ay, 100) and not gate_near(st.ax, st.ay, 10) then
                        q.seen[key] = true
                        st.survey = {sx, sy, ex, ey}
                        q.runs[#q.runs + 1] = st
                    end
                end
            end
        end
    end
    if #runs == 0 then
        return nil
    end
    rank_runs(runs, ux, uy, sz.len)
    for _, r in ipairs(runs) do
        if line_ready(view, memory, r) then
            return r
        end
    end
    return nil
end

-- Choose the affordable alternative nearest a gate, else nearest the town.
local function run_near_gates(view, memory, q, line_ready)
    local runs = q.runs
    local tx, ty = R.town(view)
    local px, py = tx, ty
    for _, id in ipairs(ai.units{category = "building", built = true}) do
        local u = R.unit(id)
        if u ~= nil and u.type:find("gate") ~= nil then
            px, py = u.x, u.y
            break
        end
    end
    if px == nil then
        return nil
    end
    table.sort(runs, function(a, b)
        local da, db = d2(a.ax, a.ay, px, py), d2(b.ax, b.ay, px, py)
        if da ~= db then
            return da < db
        end
        return earlier(a, b)
    end)
    for _, r in ipairs(runs) do
        if line_ready(view, memory, r) then
            -- A new building can block an alternative while the other
            -- widths are being tried. Require the same open crossing.
            local s = r.survey
            local blocked, stretches = ai.wall_stretches(s[1], s[2], s[3], s[4])
            if not blocked then
                for _, st in ipairs(stretches) do
                    if st.level and run_key(st) == run_key(r) then return st end
                end
            end
        end
    end
    return nil
end

-- the planned wall's pieces: built, still foundations
local function plan_pieces(line)
    local built, open, unstarted, work = 0, 0, {}, 0
    for _, t in ipairs(line.tiles) do
        for _, id in ipairs(ai.units{category = "building", near = {t[1], t[2], 0}}) do
            local u = R.unit(id)
            if u ~= nil and u.type:find("^b_wall_") then
                if u.built then
                    built = built + 1
                else
                    open = open + 1
                    work = work + (u.hp or 0)
                    if not u.pending and u.hp == 1 then unstarted[#unstarted + 1] = id end
                end
            end
        end
    end
    return built, open, unstarted, work
end

-- StartNextWall + the finished request: the last plan's way, its wall, else the next size. The way is the wall
-- planner's path request (ai.wall_route, answered over the next ticks: the plan waits for it, up to a minute), else
-- ai.route's (the old way, also after a loaded game)
local ROUTE_WAIT_MS = 60000

function M.survey(view, memory, w, line_ready)
    local q = table.remove(w.queue)
    if q == nil then
        return
    end
    local u = R.unit(q.unit)
    local ex, ey = enemy_centre(view, q.enemy)
    if u == nil or ex == nil then
        return
    end
    local way = q.way   -- (the next size tries the same way, as the C++'s PlanWall the same request path)
    q.way = nil
    if way == nil and ai.wall_route ~= nil then
        if q.route == nil then
            q.route = ai.wall_route(q.enemy, ex, ey, u.x, u.y)
            q.route_t = view.time
            if q.route ~= nil then
                w.queue[#w.queue + 1] = q
                w.next_time = view.time + 1000
                return
            end
        else
            local path = ai.wall_route_result(q.route)
            if path == nil and view.time - (q.route_t or 0) < ROUTE_WAIT_MS then
                w.queue[#w.queue + 1] = q
                w.next_time = view.time + 1000
                return
            end
            q.route = nil
            if type(path) == "table" then
                way = route_way(q.unit, path, u.x, u.y, ex, ey)
            end
        end
    end
    local src = "route"
    if way == nil then
        way = the_way(q.unit, u.x, u.y, ex, ey)
        src = "cells"
    end
    -- Another town can add a request while this one is in progress.
    -- Keep the next width and the unused stretches with their route.
    if not q.size then
        q.size, q.runs, q.seen = 1, {}, {}
    end
    if q.size == 1 then
        print(string.format("classic_lua wall.way %s tiles=%d", src, #way))
    end
    if #way < 10 then
        return
    end
    if B().find_builder(memory, u.x, u.y, C.house) == nil then
        w.queue[#w.queue + 1] = q
        w.next_time = view.time + 5000
        return
    end
    local r = plan_wall(view, memory, q, way, u.x, u.y, line_ready)
    if r ~= nil then
        return r, q.unit
    end
    q.size = q.size + 1
    if q.size > 9 then
        return run_near_gates(view, memory, q, line_ready), q.unit
    end
    q.way = way
    w.queue[#w.queue + 1] = q
end

M.classes = WALLS

M.state = state
M.active_line = active_line
M.line_clear = line_clear
M.plan_pieces = plan_pieces
M.add_walls = add_walls

return M
