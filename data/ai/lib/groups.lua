-- Army groups over the per-unit interface (docs/Ai/AI_LUA_UNITS.md §8 L5: EECPNextArmy's groups as Lua data).
-- require("lib.groups"). A group is a table in the script's memory: its task, its soldiers' ids (held through
-- ai.take), its place and its state. G.step(view, mem) runs every group once a step: it drops the dead, gives each
-- unit its target (ai.attack) or the group its leg (ai.move), and keeps the state machine of EECPNextArmy.cpp:
--
--   attack   fight its way to a place (an enemy's town): soldiers within 12 tiles, then citizens within 20, towers,
--            buildings; at its place the target's nearest unit within 30 tiles, else its town; nothing: arrived
--   raid     the enemy's gatherers and fishing boats; soldiers only within 6 tiles; nothing within 9 tiles of a known
--            tower; flees home when the seen soldiers and towers within 10 tiles are 1.5 times its strength
--   push     take a town: soldiers within 12 tiles first, then towers, citizens within 20, the town centre, the
--            other buildings; its places the target's known towers and town centre (the memory), then its nearest
--            known building; nothing known: as attack. g.cover_max: nothing that more known defences cover, its places
--            too (nothing left: arrived). The script judges it and calls it home (classic_lua's push)
--   defend   hold a place: the enemies within its radius of the place (or 6 tiles of the group); strays come back
--   retreat  a forced move home (no fighting), then it defends there
--   scout    forced moves to the unexplored grid point on its land nearest it and furthest from the town
--            (ai.unexplored); a place not reached in 45 s is skipped; done when nothing is left
--
-- States: forming (its soldiers gather, 20 s at most), moving, fighting, arrived, done. Melee units never take a
-- ship or boat as a target, and a group with only ships to fight keeps out of their reach (AI_RESEARCH §8.35).
-- Everything stored is an integer, a string or a boolean. Iteration goes through ai.keys (lockstep).
local U = require("lib.units")
local ERA = require("lib.era")
local M = {}

M.ENGAGE = 12          -- attack, raid: the seen enemies this near the group's centre
M.RAID_SOLDIER = 6     -- a raid fights soldiers only this near
M.CITIZEN_RANGE = 20   -- an attack goes for the citizens it sees this near (before buildings)
M.BOAT_RANGE = 7       -- ranged units shoot at boats and ships this near the centre
M.TOWER_AVOID = 9      -- a raid avoids gather spots this near a known tower
M.SHIP_AVOID = 10      -- units that cannot shoot keep this far from a warship
M.ARRIVE = 6           -- a group this near its place has arrived
M.LEG = 14             -- a land move goes this far ahead of the group's centre
M.FORM_MS = 20000      -- the longest a group forms
M.MOVE_MS = 10000      -- a move is given again after this long
M.SCOUT_STUCK_MS = 45000
M.SCOUT_GRID = 8
M.MAX_COUNT = 100
M.LEASH_MARGIN = 6     -- [attack.c] the leash: a known defence's range + this (avoid_towers_margin) ...
M.LEASH_SCAN = 45      -- ... among the defences known this near the group's centre
M.FOCUS_HITS = 3       -- g.focus (lib.tactics FOCUS): a target's fire is short while it is under its hp / this ...
M.FOCUS_PULL = 4       -- ... and such a target is preferred by this many tiles
M.committed = {}       -- unit ids the script has committed elsewhere this step: the groups give them no order

local function d2(x1, y1, x2, y2)
    local dx, dy = x1 - x2, y1 - y2
    return dx * dx + dy * dy
end

local function near(x1, y1, x2, y2, r)
    return d2(x1, y1, x2, y2) <= r * r
end

local function isqrt(v)
    if v <= 0 then
        return 0
    end
    local r = math.floor(math.sqrt(v))
    while r * r > v do
        r = r - 1
    end
    while (r + 1) * (r + 1) <= v do
        r = r + 1
    end
    return r
end

-- ---------------------------------------------------------------------------------------------------------------
-- The groups in the memory

function M.init(mem)
    mem.groups = mem.groups or {}
    mem.group_next = mem.group_next or 1
end

-- every group, in id order
function M.all(mem)
    M.init(mem)
    local out = {}
    for _, k in ipairs(ai.keys(mem.groups)) do
        out[#out + 1] = mem.groups[k]
    end
    return out
end

function M.get(mem, id)
    M.init(mem)
    return id ~= nil and mem.groups[id] or nil
end

-- the group with a role (nil: none)
function M.role(mem, role)
    for _, g in ipairs(M.all(mem)) do
        if g.role == role then
            return g
        end
    end
    return nil
end

-- the group's living, on-map soldiers (records), their centre and strength this step
local function members(g)
    local recs, sx, sy, n, str = {}, 0, 0, 0, 0
    local keep = {}
    local me = ai.me()
    for _, id in ipairs(g.units) do
        local u = ai.unit(id)
        -- A conversion forwards the old ID just like an upgrade. The
        -- former member can still be in sight after it changes sides.
        if u ~= nil and u.player == me then
            keep[#keep + 1] = id
            if u.inside == nil then
                recs[#recs + 1] = u
                sx, sy, n = sx + u.x, sy + u.y, n + 1
                str = str + u.hp * (u.attack or 0)
            end
        else
            g.lost = (g.lost or 0) + 1
            g.aims[id] = nil
        end
    end
    g.units = keep
    if n == 0 then
        return recs, nil, nil, 0
    end
    return recs, sx // n, sy // n, str, sx, sy
end

-- the land soldiers the engine holds (in no group, not held by the script), nearest a tile first
function M.free_soldiers(x, y, limit)
    local f = {category = "soldier", held = "engine"}
    if x ~= nil then
        f.near = {x, y, 1000}
    end
    if limit ~= nil then
        f.limit = limit
    end
    local ids = ai.units(f)
    local out = {}
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        if u ~= nil and (u.speed or 0) > 0 and u.inside == nil then
            out[#out + 1] = id
        end
    end
    return out
end

-- a new group: opts {task=, role=, x=, y=, radius=, target=(player), units={ids}, forced=}
function M.create(mem, opts)
    M.init(mem)
    local id = mem.group_next
    mem.group_next = id + 1
    local g = {
        id = id, task = opts.task, role = opts.role, units = {}, aims = {}, skips = {},
        x = opts.x or -1, y = opts.y or -1, radius = opts.radius or 0, target = opts.target or 0,
        state = "forming", state_t = ai.time(), way_x = -1, way_y = -1, way_t = 0, created = ai.time(),
        lost = 0, started = 0, home_x = opts.home_x or -1, home_y = opts.home_y or -1,
        -- [armies.c det, skirmish.c] a manual group: the module orders its members itself; the lib only keeps the
        -- list (drops the dead, the centre and the strength)
        manual = opts.manual == true,
    }
    mem.groups[id] = g
    if opts.units ~= nil and #opts.units > 0 then
        M.add(mem, g, opts.units)
    end
    return g
end

-- adds soldiers to a group (taken from the engine or from another group)
function M.add(mem, g, ids)
    if #ids == 0 then
        return 0
    end
    ai.take(ids)
    for _, other in ipairs(M.all(mem)) do
        if other.id ~= g.id then
            local keep = {}
            for _, id in ipairs(other.units) do
                local gone = false
                for _, n in ipairs(ids) do
                    if n == id then
                        gone = true
                    end
                end
                if not gone then
                    keep[#keep + 1] = id
                else
                    other.aims[id] = nil
                end
            end
            other.units = keep
        end
    end
    for _, id in ipairs(ids) do
        local have = false
        for _, u in ipairs(g.units) do
            if u == id then
                have = true
            end
        end
        if not have then
            g.units[#g.units + 1] = id
        end
    end
    if #g.units > (g.started or 0) then
        g.started = #g.units
    end
    -- a group forms at the soldier nearest its centre
    if g.state == "forming" then
        local _, cx, cy = members(g)
        if cx ~= nil then
            local best, bd = nil, nil
            for _, id in ipairs(g.units) do
                local u = ai.unit(id)
                if u ~= nil and u.inside == nil then
                    local d = d2(u.x, u.y, cx, cy)
                    if bd == nil or d < bd then
                        best, bd = u, d
                    end
                end
            end
            if best ~= nil then
                -- Assemble a fleet at the ship nearest its centre. The
                -- default town rally can be inland, outside ship movement.
                if g.sea and g.phase == "wait" then g.x, g.y = best.x, best.y end
                g.way_x, g.way_y = best.x, best.y
                ai.move(g.units, best.x, best.y, {forced = true})
            end
        end
    end
    return #ids
end

-- After a partial crossing, only order the members who reached
-- the far shore. Those still at home are free for other duties.
function M.landed(g, arrivals)
    local present, keep, left = {}, {}, {}
    -- An upgrade can replace a passenger while aboard. Its group
    -- may already know the new ID while the manifest has the old one.
    for _, id in ipairs(arrivals) do
        local u = ai.unit(id)
        if u and u.player == ai.me() then present[u.id or id] = true end
    end
    for _, id in ipairs(g.units) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and present[u.id or id] then
            keep[#keep+1] = id
        else
            g.aims[id] = nil
            if u and u.player == ai.me() then left[#left+1] = id end
        end
    end
    g.units = keep
    if #left > 0 then
        ai.stop(left)
        ai.release(left)
    end
end

-- the soldiers go back to the engine (the classic commander)
function M.disband(mem, g, keep_orders)
    M.init(mem)
    if #g.units > 0 then
        if not keep_orders then ai.stop(g.units) end
        ai.release(g.units)
    end
    mem.groups[g.id] = nil
end

-- takes up to n free soldiers (the nearest to (x, y)), only of the classes named when any, or `from` another group
function M.recruit(mem, g, n, opts)
    opts = opts or {}
    n = math.min(n or 0, M.MAX_COUNT)
    if n <= 0 then
        return 0
    end
    local pool
    if opts.from ~= nil then
        pool = {}
        for _, id in ipairs(opts.from.units) do
            pool[#pool + 1] = id
        end
    else
        pool = M.free_soldiers(opts.x or g.x, opts.y or g.y)
    end
    local picked = {}
    local want = opts.classes
    for _, id in ipairs(pool) do
        if #picked >= n then
            break
        end
        local ok = true
        if want ~= nil and #want > 0 then
            ok = false
            local u = ai.unit(id)
            for _, c in ipairs(want) do
                if u ~= nil and u.type == c then
                    ok = true
                end
            end
        end
        if ok then
            picked[#picked + 1] = id
        end
    end
    return M.add(mem, g, picked)
end

-- ---------------------------------------------------------------------------------------------------------------
-- Targets

-- [attack.c] a wall piece or a gate: its own kind (an attack's last target; the breach segment is the group's focus)
local function is_wall(t)
    local p = string.sub(t or "", 1, 7)
    return p == "b_wall_" or p == "b_gate_"
end

-- the kinds of a seen enemy record
local function kind_of(u)
    if u.category == "building" then
        if is_wall(u.type) then
            return "wall"
        end
        return (u.armed and "tower" or "building")
    elseif u.category == "citizen" then
        return "citizen"
    elseif u.category == "boat" then
        return "boat"
    elseif u.category == "ship" then
        return "ship"
    elseif u.category == "transport" then
        return "ship"
    elseif u.category == "resource" or u.category == "animal" or u.category == "ambient" then
        return nil
    end
    return "soldier"
end

-- a town centre or capitol (a push's main building)
local function is_centre(t)
    return t == "b_town_center" or t == "b_capitol"
end
M.is_centre = is_centre

-- the priority of a kind for a task (lower first; nil: no target)
local function priority(task, kind, dist, t)
    if task == "push" then
        if kind == "soldier" then return 0 end
        if kind == "tower" then return 1 end
        if kind == "citizen" and dist <= M.CITIZEN_RANGE then return 2 end
        if kind == "building" then return is_centre(t) and 3 or 4 end
        if kind == "ship" then return 5 end
        if kind == "boat" then return 6 end
        if kind == "wall" then return 7 end
        return nil
    end
    if task == "raid" then
        if kind == "citizen" then return 1 end
        if kind == "boat" then return 2 end
        if kind == "soldier" and dist <= M.RAID_SOLDIER then return 0 end
        return nil
    end
    if task == "defend" or task == "retreat" then
        if kind == "soldier" then return 0 end
        if kind == "ship" then return 1 end
        if kind == "citizen" then return 2 end
        if kind == "tower" then return 3 end
        if kind == "boat" then return 4 end
        if kind == "building" then return 5 end
        return nil
    end
    -- attack
    if kind == "soldier" then return 0 end
    if kind == "ship" then return 1 end
    if kind == "citizen" and dist <= M.CITIZEN_RANGE then return 2 end
    if kind == "tower" then return 3 end
    if kind == "building" then return 4 end
    if kind == "boat" then return 5 end
    if kind == "wall" then return 6 end   -- [attack.c] walls score below everything else (the scorer's below zero)
    return nil
end

-- Building memory refreshes once a second. A tower can already see
-- the approaching group before its first entry reaches that list.
local function defences_near(x, y, r, margin)
    margin = margin or M.LEASH_MARGIN
    local out, visible = {}, {}
    local area = {x, y, r}
    local function add(u, stats)
        if not is_wall(u.type) and string.sub(u.type, 1, 2) ~= "aa"
                and stats and (stats.attack or 0) > 0 and (stats.range or 0) > 100 then
            out[#out + 1] = {x = u.x, y = u.y, r = stats.range // 100 + margin}
        end
    end
    for _, id in ipairs(ai.seen{enemy=true, category="building", armed=true, near=area}) do
        local u = ai.unit(id)
        if u then
            visible[id] = true
            add(u, u)
        end
    end
    for _, m in ipairs(ai.memory{buildings=true, near=area}) do
        if not visible[m.id] then add(m, ai.class(m.type)) end
    end
    return out
end

local function defended(defs, x, y)
    for _, d in ipairs(defs) do
        if d2(x, y, d.x, d.y) <= d.r * d.r then
            return true
        end
    end
    return false
end

-- [push] how many of the defences reach a tile, the one standing on it left out (a tower is not its own cover)
local function cover(defs, x, y)
    local n = 0
    for _, d in ipairs(defs) do
        if (d.x ~= x or d.y ~= y) and d2(x, y, d.x, d.y) <= d.r * d.r then
            n = n + 1
        end
    end
    return n
end

-- A raid avoids armed buildings near its destination.
-- Reuse a single sight check across all the spots for this decision.
local function tower_near(x, y, r, visible)
    for _, u in ipairs(visible) do
        if near(u.x, u.y, x, y, r) then return true end
    end
    local t = ai.memory{buildings = true, near = {x, y, r}}
    for _, m in ipairs(t) do
        local c = ai.class(m.type)
        if c ~= nil and (c.attack or 0) > 0 then
            return true
        end
    end
    return false
end

-- the candidates a group would fight now: records with kind and priority, nearest first
local function candidates(g, cx, cy, radius)
    local r = radius
    local f = {enemy = true, near = {cx, cy, r}}
    if g.task == "attack" or g.task == "raid" or g.task == "push" then
        if g.target ~= 0 then
            f.player = g.target
        end
    end
    local ids = ai.seen(f)
    local out = {}
    -- [attack.c] the leash (g.leash): an enemy inside known defences is no target unless the group's own place lies
    -- inside them too (defenders waiting by their towers drew the whole army in); the focus (g.focus_x/y, the breach
    -- segment): that wall piece first, its neighbours next
    local leash = nil
    if g.leash and g.task == "attack" and g.x >= 0 then
        leash = defences_near(cx, cy, M.LEASH_SCAN)
        if defended(leash, g.x, g.y) then
            leash = nil
        end
    end
    -- [push] g.cover_max: no target that more than that many known defences cover (their range + PUSH_COVER): the
    -- push takes a defended town from its edges (a tower that one other covers at most, the buildings and citizens
    -- outside the towers' cover) instead of chasing its soldiers into the towers
    local pdefs = nil
    if g.task == "push" and g.cover_max ~= nil then
        pdefs = defences_near(cx, cy, M.LEASH_SCAN, M.PUSH_COVER)
    end
    local raid_defs
    local fx, fy = g.focus_x or -1, g.focus_y or -1
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        if u ~= nil then
            local kind = kind_of(u)
            if kind ~= nil then
                local dist = isqrt(d2(u.x, u.y, cx, cy))
                local p = priority(g.task, kind, dist, u.type)
                if p ~= nil and g.task == "raid" and kind ~= "soldier" then
                    -- Use actual weapon reach plus a tile for a moving target.
                    -- The wider avoidance radius is for planning destinations.
                    -- Record cover even if a boat just left targeting range.
                    raid_defs = raid_defs or defences_near(cx, cy, M.LEASH_SCAN, 1)
                    if defended(raid_defs, u.x, u.y) then
                        out.protected = out.protected or {}
                        out.protected[u.id] = true
                        p = nil
                    end
                end
                if (kind == "ship" or kind == "boat") and dist > M.BOAT_RANGE then
                    p = nil
                end
                if p ~= nil and kind == "wall" and fx >= 0 and math.abs(u.x - fx) <= 1 and math.abs(u.y - fy) <= 1 then
                    p = (u.x == fx and u.y == fy) and -2 or -1
                elseif p ~= nil and leash ~= nil and kind ~= "wall" and defended(leash, u.x, u.y) then
                    p = nil
                    g.leashed = (g.leashed or 0) + 1
                elseif p ~= nil and pdefs ~= nil and #pdefs > g.cover_max and cover(pdefs, u.x, u.y) > g.cover_max then
                    p = nil
                    g.leashed = (g.leashed or 0) + 1
                end
                if p ~= nil then
                    out[#out + 1] = {u = u, kind = kind, dist = dist, p = p}
                end
            end
        end
    end
    -- defend: the enemies within the radius of the place count too
    if g.task == "defend" and g.x >= 0 and (g.x ~= cx or g.y ~= cy) then
        local more = ai.seen{enemy = true, near = {g.x, g.y, g.radius}}
        for _, id in ipairs(more) do
            local have = false
            for _, c in ipairs(out) do
                if c.u.id == id then
                    have = true
                end
            end
            if not have then
                local u = ai.unit(id)
                local kind = u ~= nil and kind_of(u) or nil
                if kind ~= nil then
                    local dist = isqrt(d2(u.x, u.y, cx, cy))
                    local p = priority(g.task, kind, dist, u.type)
                    if p ~= nil and ((kind ~= "ship" and kind ~= "boat") or dist <= M.BOAT_RANGE) then
                        out[#out + 1] = {u = u, kind = kind, dist = dist, p = p}
                    end
                end
            end
        end
    end
    table.sort(out, function(a, b)
        if a.p ~= b.p then
            return a.p < b.p
        end
        if a.dist ~= b.dist then
            return a.dist < b.dist
        end
        return a.u.id < b.u.id
    end)
    return out
end

-- Limit new pursuits by a land attack with ranged siege. The guns
-- can trail the center of a wide group. Use the live battery's
-- position and leave an explicit formation order in charge.
local function chase_limit(g, recs, siege)
    if g.tether or not siege or g.task ~= "attack" or g.mission ~= 2 or g.sea or g.air then
        return g.tether, g.tether_x, g.tether_y
    end
    local guns, x, y = 0, 0, 0
    local weapon = require("lib.tactics").SIEGE
    for _, u in ipairs(recs) do
        if weapon[u.type] then
            guns, x, y = guns + 1, x + u.x, y + u.y
        end
    end
    if guns > 0 then return 6, x // guns, y // guns, weapon end
end

-- The home post can see a whole firing line across the town claim.
-- Don't use that long search as an order to send each new recruit
-- across open ground. Count a single concentration of visible shooters
-- and include soldiers already fighting there, even from other groups.
local function gun_line(g, recs, cands, view)
    if #cands < 6 or g.task ~= "defend" or (g.role ~= "pool" and g.role ~= "army")
            or g.sea or g.air or g.tether or g.can_hurt or view.town_x < 0
            or not near(g.x, g.y, view.town_x, view.town_y, M.ENGAGE) then return end
    local fire = require("lib.fire_support")
    local line = fire.line(cands, 6)
    if not line then return end
    -- A reserve can acquire soldiers far from town. Count members
    -- inside the rally area, including its three-tile assembly margin.
    local counted, support = {}, 0
    for _, u in ipairs(recs) do
        if not M.committed[u.id] and (u.attack or 0) > 0
                and near(u.x, u.y, view.town_x, view.town_y, M.ENGAGE + 3) then
            counted[u.id], support = true, support + 1
        end
    end
    if 2 * support >= line.guns then return end
    local front = line.front
    for _, id in ipairs(ai.units{category="soldier", armed=true, near={front.x, front.y, fire.RADIUS}}) do
        if not counted[id] then
            support = support + 1
            if 2 * support >= line.guns then return end
        end
    end
    line.support = support
    for _, c in ipairs(cands) do
        local t = c.u
        if t.category == "soldier" and (t.attack or 0) > 0
                and near(t.x, t.y, view.town_x, view.town_y, M.ENGAGE) then
            line.urgent = true
            break
        end
    end
    return line
end

-- Keep a live shot, else take the nearest soldier in reach. A guard
-- already under fire closes the remaining gap instead of turning away.
local function return_fire(u, cands, line)
    local best, dist
    local contact = line.urgent or (u.range or 0) > line.reach
    local fire = require("lib.fire_support")
    for _, c in ipairs(cands) do
        local t = c.u
        if t.category == "soldier" and (t.attack or 0) > 0 then
            local d = fire.distance2(u, t)
            if d <= ((t.range or 0) + 100)^2 then contact = true end
            if (u.range or 0) >= 150 and d <= u.range^2 then
                if u.action == "attack" and u.target == t.id then return c end
                if (not dist or d < dist) and ai.can_hurt(u.type, t.type) then best, dist = c, d end
            end
        end
    end
    return best, not best and not contact
end

-- Leave room for the guards to assemble on either side of the tower.
local function safe_post(b, cands)
    for _, c in ipairs(cands) do
        local t = c.u
        if (t.attack or 0) > 0 and d2(b.x, b.y, t.x, t.y)*10000 <= ((t.range or 0)+300)^2 then
            return false
        end
    end
    return true
end

-- Assemble by a reachable armed building on the home side of the
-- engagement, outside the enemy's reach. The town is the fallback.
local function rally_guards(g, guards, line, view, cands)
    local x, y, front = view.town_x, view.town_y, line.front
    local best = d2(x, y, front.x, front.y)
    for _, id in ipairs(ai.units{category="building", armed=true, built=true, near={x, y, M.ENGAGE}}) do
        local b = ai.unit(id)
        if b and (b.range or 0) >= 150 then
            local d = d2(b.x, b.y, front.x, front.y)
            if d < best and ai.can_hurt(b.type, front.type) and ai.reach(view.town_x, view.town_y, b.x, b.y)
                    and safe_post(b, cands) then
                x, y, best = b.x, b.y, d
            end
        end
    end
    local walk = {}
    for _, u in ipairs(guards) do
        local going = u.action == "move" and u.tx and near(u.tx, u.ty, x, y, 3)
        if not going and (u.action ~= "idle" or not near(u.x, u.y, x, y, 3)) then
            walk[#walk + 1] = u.id
        end
    end
    if #walk > 0 then
        ai.move(walk, x, y, {forced=true})
        print(string.format("classic_lua guard.rally id=%d n=%d support=%d guns=%d at=%d,%d front=%d,%d",
            g.id, #walk, line.support, line.guns, x, y, front.x, front.y))
    end
end

-- A defense order can see enemies both near the formation and near
-- its post. Neither circle is permission to chase into tower fire.
-- Keep shots already in range. Defend an overrun post or the home
-- center even when it is covered by a hostile fort.
local function guard_targets(g, recs, cands, view)
    if g.task ~= "defend" or (g.role ~= "army" and g.role ~= "pool")
            or g.air or g.sea or g.crossing or g.x < 0 or view.town_x < 0 then return end
    local towers
    for i = #cands, 1, -1 do
        local c = cands[i]
        local t = c.u
        if not near(t.x, t.y, view.town_x, view.town_y, 16) then
            if not towers then
                towers = defences_near(g.cx, g.cy, M.LEASH_SCAN, 2)
                if #towers == 0 or defended(towers, g.x, g.y) then return end
            end
            if defended(towers, t.x, t.y) then
                cands.protected = cands.protected or {}
                cands.protected[t.id] = true
                table.remove(cands, i)
                for _, u in ipairs(recs) do
                    local shot = cands.shots and cands.shots[u.id]
                    if not M.committed[u.id] and (u.attack or 0) > 0
                            and (not shot or u.target ~= shot.u.id)
                            and ((u.range or 0) >= 150 or (c.kind ~= "ship" and c.kind ~= "boat"))
                            and d2(u.x, u.y, t.x, t.y) * 10000 <= (u.range or 0)^2
                            and ai.can_hurt(u.type, t.type) then
                        cands.shots = cands.shots or {}
                        cands.shots[u.id] = c
                    end
                end
            end
        end
    end
    if cands.protected and ai.time() >= (g.guard_log or 0) then
        print(string.format("classic_lua group.guard id=%d n=%d at=%d,%d post=%d,%d targets=%d",
            g.id, #recs, g.cx, g.cy, g.x, g.y, #cands))
        g.guard_log = ai.time() + 10000
    end
    return cands.protected ~= nil
end

-- Consider the weapon's target family only when several soldier
-- types are visible. Leave batteries and their escorts together.
-- Cache each type pair for this fight.
local function matchups(g, recs, cands, view)
    if not ai.damage or not view.era or view.era < ERA.copper or view.era > ERA.industrial
            or g.sea or g.air or g.crossing or g.wait_gun
            or (g.task ~= "attack" and g.task ~= "raid") then return end
    local first
    for _, c in ipairs(cands) do
        if c.kind == "soldier" then
            if first and first ~= c.u.type then
                local siege = require("lib.tactics").SIEGE
                for _, u in ipairs(recs) do
                    if siege[u.type] then return end
                end
                return {}
            end
            first = c.u.type
        end
    end
end

-- Keep current targets when possible. Return the number fighting
-- and the first land target that the rest of the group can approach.
local function fight(g, recs, cands, siege, home)
    if home and #cands > 0 then guard_targets(g, recs, cands, home) end
    -- A target running into cover can still have a live attack order.
    -- Only cancel the group's own pursuit, using the soldier's current id.
    local protected = cands.protected
    if protected then
        local stop = {}
        for _, u in ipairs(recs) do
            local aim = g.aims[u.id]
            local shot = cands.shots and cands.shots[u.id]
            if protected[aim] and not M.committed[u.id] and (not shot or shot.u.id ~= aim) then
                if u.action == "attack" and u.target == aim then stop[#stop + 1] = u.id end
                g.aims[u.id] = nil
            end
        end
        if #stop > 0 then ai.stop(stop) end
    end
    if #cands == 0 and not cands.shots then
        return 0, nil
    end
    local by_target = {}
    local fighting = 0
    local land = nil
    for _, c in ipairs(cands) do
        if land == nil and c.kind ~= "ship" and c.kind ~= "boat" then
            land = c
        end
    end
    local taken = {}
    local fire = {}   -- [lib.tactics FOCUS] the attack the group's members aim at each target this step
    local hurts = {}
    local tether, tx, ty, weapon = chase_limit(g, recs, siege)
    local line = home and gun_line(g, recs, cands, home)
    local factors = siege and home and not tether and matchups(g, recs, cands, home)
    local waiting, guards
    for _, u in ipairs(recs) do
      local shot, hold = cands.shots and cands.shots[u.id]
      if line and not shot and not M.committed[u.id] and (u.attack or 0) > 0 then
          shot, hold = return_fire(u, cands, line)
      end
      if hold then
        guards = guards or {}
        guards[#guards+1] = u
        g.aims[u.id] = nil
        fighting = fighting + 1
      elseif M.committed[u.id] then
        fighting = fighting + 1
      else
        local ranged = (u.range or 0) >= 150
        local limited = false
        local aim = g.aims[u.id]
        local keep = shot
        if shot then aim = u.target end
        if not keep and aim ~= nil then
            for _, c in ipairs(cands) do
                if c.u.id == aim and (ranged or (c.kind ~= "ship" and c.kind ~= "boat")) then
                    keep = c
                end
            end
        end
        if keep == nil then
            -- the best candidate by priority, then by distance to this unit (one already taken counts further)
            local best, bs = nil, nil
            -- [attack.c] aircraft beyond the unit's range + 3 are no target (the march waited for planes it chased);
            -- a ram takes no building while an enemy soldier guards it within 5 tiles (helpless against soldiers)
            local ram = string.find(u.type or "", "ram", 1, true) ~= nil and u.category == "soldier"
            local reach = (u.range or 0) // 100 + 3
            -- [mass.c] TETHER (g.tether, the pack at g.tether_x/y; army_mass 16): no target more than tether tiles
            -- from the pack unless within the unit's own range + 2; 128: buildings only
            local treach = (u.range or 0) // 100 + 2
            local targets, close
            if factors then
                close = math.max(treach - 2, 3)
                targets = factors[u.type] or {}
                factors[u.type] = targets
            end
            for _, c in ipairs(cands) do
                local skip = c.u.category == "air" and d2(u.x, u.y, c.u.x, c.u.y) > reach * reach
                if not skip and tether ~= nil and (g.tether or not weapon[u.type])
                        and (not g.tether_buildings or c.kind == "building" or c.kind == "tower" or c.kind == "wall")
                        and d2(c.u.x, c.u.y, tx, ty) > tether * tether
                        and d2(c.u.x, c.u.y, u.x, u.y) > treach * treach then
                    skip = true
                    g.tethered = (g.tethered or 0) + 1
                    limited = not g.tether
                    if limited and g.tethered == 1 then
                        print(string.format("classic_lua fort.cover id=%d gun_at=%d,%d member=%d target=%d at=%d,%d",
                            g.id, tx, ty, u.id, c.u.id, c.u.x, c.u.y))
                    end
                end
                if not skip and ram and (c.kind == "building" or c.kind == "tower" or c.kind == "wall") then
                    for _, s in ipairs(cands) do
                        if s.kind == "soldier" and d2(s.u.x, s.u.y, c.u.x, c.u.y) <= 25 then
                            skip = true
                            break
                        end
                    end
                end
                -- g.can_hurt (opt-in): only a target the unit's weapon hurts (ai.can_hurt; the classic's submarines)
                if not skip and g.can_hurt and ai.can_hurt ~= nil then
                    local key = u.type .. ">" .. c.u.type
                    local h = hurts[key]
                    if h == nil then
                        h = ai.can_hurt(u.type, c.u.type)
                        hurts[key] = h
                    end
                    skip = not h
                end
                if not skip and (ranged or (c.kind ~= "ship" and c.kind ~= "boat")) then
                    local dist = d2(u.x, u.y, c.u.x, c.u.y)
                    local s = c.p * 10000 + isqrt(dist) * 10
                    -- Ten points per tile. Preserve priority and current
                    -- attacks. Only new choices at close range use the table.
                    if targets and c.kind == "soldier" and dist <= close * close then
                        local bonus = targets[c.u.type]
                        if bonus == nil then
                            bonus = math.max(-20, math.min(20, (ai.damage(u.type, c.u.type) - 100) // 3))
                            targets[c.u.type] = bonus
                        end
                        s = s - bonus
                    end
                    if g.focus or (weapon and ranged and c.kind == "soldier") then
                        -- [lib.tactics FOCUS] a target the group already fires at, while that fire is short of
                        -- FOCUS_HITS x its hit points, first (FOCUS_PULL tiles' worth); then the most hurt
                        local f = fire[c.u.id] or 0
                        if f > 0 and f * M.FOCUS_HITS < (c.u.hp or 0) then
                            s = s - M.FOCUS_PULL * 10
                        elseif f > 0 then
                            s = s + (taken[c.u.id] or 0)
                        end
                        s = s + (c.u.hp or 0) * 20 // math.max(c.u.hp_max or 1, 1)
                    else
                        s = s + (taken[c.u.id] or 0)
                    end
                    if bs == nil or s < bs then
                        best, bs = c, s
                    end
                end
            end
            keep = best
        end
        if keep ~= nil then
            taken[keep.u.id] = (taken[keep.u.id] or 0) + 15
            fire[keep.u.id] = (fire[keep.u.id] or 0) + (u.attack or 0)
            if aim ~= keep.u.id or u.action ~= "attack" then
                by_target[keep.u.id] = by_target[keep.u.id] or {}
                local list = by_target[keep.u.id]
                list[#list + 1] = u.id
            end
            g.aims[u.id] = keep.u.id
            fighting = fighting + 1
        else
            g.aims[u.id] = nil
            if limited then
                waiting = waiting or {}
                if d2(u.x, u.y, tx, ty) > 4 then
                    waiting[#waiting + 1] = u.id
                end
            end
        end
      end
    end
    for _, tid in ipairs(ai.keys(by_target)) do
        ai.attack(by_target[tid], tid)
    end
    if fighting > 0 and waiting and #waiting > 0 and ai.time() >= (g.cover_t or 0) then
        ai.move(waiting, tx, ty, {forced=true})
        g.cover_t = ai.time() + 4000
    end
    if guards then rally_guards(g, guards, line, home, cands) end
    return fighting, land, waiting or line
end

-- the units not fighting that stand within SHIP_AVOID of a seen warship walk out of its reach
local function avoid_ships(g, recs, cands)
    local ships = {}
    for _, c in ipairs(cands) do
        if c.kind == "ship" then
            ships[#ships + 1] = c.u
        end
    end
    if #ships == 0 then
        return
    end
    local moves = {}
    for _, u in ipairs(recs) do
        -- A tower can leave sight while its victim is pulling back.
        -- Do not replace a move to cover with the ship avoidance point.
        local h = g.shelter
        if g.aims[u.id] == nil and not (h and h.waiting[u.id] and M.committed[u.id]) then
            local best, bd = nil, nil
            for _, sh in ipairs(ships) do
                local d = d2(u.x, u.y, sh.x, sh.y)
                if bd == nil or d < bd then
                    best, bd = sh, d
                end
            end
            if best ~= nil and bd <= M.SHIP_AVOID * M.SHIP_AVOID then
                local tx, ty = g.x, g.y
                if tx < 0 or d2(tx, ty, best.x, best.y) <= M.SHIP_AVOID * M.SHIP_AVOID then
                    local dx, dy = u.x - best.x, u.y - best.y
                    local d = isqrt(bd)
                    if d < 1 then
                        d, dx = 1, 1
                    end
                    tx = best.x + dx * (M.SHIP_AVOID + 2) // d
                    ty = best.y + dy * (M.SHIP_AVOID + 2) // d
                end
                if tx >= 0 and ty >= 0 then
                    local key = tx * 10000 + ty
                    moves[key] = moves[key] or {}
                    local l = moves[key]
                    l[#l + 1] = u.id
                end
            end
        end
    end
    for _, key in ipairs(ai.keys(moves)) do
        ai.move(moves[key], key // 10000, key % 10000, {forced = true})
    end
end

-- ---------------------------------------------------------------------------------------------------------------
-- Movement

local function set_state(g, state)
    if g.state ~= state then
        g.state = state
        g.state_t = ai.time()
    end
end

-- [research §4.4, AI_RESEARCH §8.41] g.route (opt-in): the legs follow ai.route's waypoints round the danger map's
-- threat (known towers and soldiers), weighted g.route_avoid (default 8); the route is asked again for a new place or
-- after 30 s. -> the next waypoint at least 5 tiles from the centre, or the place itself
local function routed(g, cx, cy, x, y)
    local now = ai.time()
    if g.path == nil or g.path_tx ~= x or g.path_ty ~= y or now - (g.path_t or 0) >= 30000 then
        local path = ai.route(cx, cy, x, y, {avoid = g.route_avoid or 8, sea = g.sub or nil})
        if g.sub and not g.path and path and #path > 0 then
            print(string.format("classic_lua sea.route id=%d via=%d,%d at=%d,%d to=%d,%d waypoints=%d",
                g.id, path[1][1], path[1][2], cx, cy, x, y, #path))
        end
        g.path, g.path_tx, g.path_ty, g.path_t, g.path_k = {}, x, y, now, 1
        if path ~= nil then
            for k, w in ipairs(path) do
                g.path[k] = {w[1], w[2]}
            end
        end
    end
    while g.path_k <= #g.path and near(cx, cy, g.path[g.path_k][1], g.path[g.path_k][2], 5) do
        g.path_k = g.path_k + 1
    end
    if g.path_k <= #g.path then
        return g.path[g.path_k][1], g.path[g.path_k][2]
    end
    return x, y
end

-- a leg of LEG tiles from the centre towards (x, y), given again when the leg moved 4 tiles or after MOVE_MS
local function move(g, cx, cy, x, y, forced, through)
    local now = ai.time()
    -- A stalled group can keep choosing reachable waypoints
    -- that leave it no closer to home. Give the engine the rally
    -- point once the caller's deadline has passed.
    local direct = g.task == "retreat" and g.direct_home_t and now >= g.direct_home_t
    if g.route and not direct and not through then
        x, y = routed(g, cx, cy, x, y)
    end
    local dist = isqrt(d2(cx, cy, x, y))
    local lx, ly = x, y
    -- The straight leg can fall on land between two water or space
    -- tiles. Give the engine the real destination so it can route around it.
    if not direct and not g.sea and dist > M.LEG then
        lx = cx + (x - cx) * M.LEG // dist
        ly = cy + (y - cy) * M.LEG // dist
    end
    if g.way_t ~= 0 and now - g.way_t < M.MOVE_MS and near(lx, ly, g.way_x, g.way_y, 4) then
        return
    end
    g.way_x, g.way_y, g.way_t = lx, ly, now
    local idle = {}
    for _, id in ipairs(g.units) do
        if not M.committed[id] then
            idle[#idle + 1] = id
        end
    end
    if #idle > 0 then
        ai.move(idle, lx, ly, {forced = forced and true or false})
        return idle
    end
end

local function scout_step(g, recs, cx, cy, view)
    if g.state == "done" then
        return
    end
    local now = ai.time()
    local need = g.x < 0
    if not need then
        local t = ai.tile(g.x, g.y)
        need = t == nil or t.explored or near(cx, cy, g.x, g.y, 3)
        if not need and now - g.state_t > M.SCOUT_STUCK_MS then
            if #g.skips < 64 then
                g.skips[#g.skips + 1] = {g.x, g.y}
            end
            need = true
        end
    end
    if not need then
        if g.way_t == 0 then   -- the first place the order named: on its way there
            g.way_t = now
            ai.move(g.units, g.x, g.y, {forced = true})
        end
        return
    end
    local lead = recs[1]
    local land = ai.tile(lead.x, lead.y).continent
    local tx, ty = view.town_x, view.town_y
    if tx < 0 then
        tx, ty = cx, cy
    end
    local nx, ny = ai.unexplored(cx, cy, {land = land, grid = M.SCOUT_GRID, away = {tx, ty}, skip = g.skips})
    if nx == nil then
        g.x, g.y = tx, ty
        ai.move(g.units, tx, ty, {forced = true})
        set_state(g, "done")
        return
    end
    g.x, g.y = nx, ny
    g.state_t = now
    g.state = "moving"
    ai.move(g.units, nx, ny, {forced = true})
end

-- the enemy's gather spot last seen with no known tower near, else its town (view.enemies). `from` {x, y}: only the
-- places a walk from there reaches (a raid landed on an island: g.same_land)
function M.raid_place(view, mem, player, not_x, not_y, from, eligible)
    local function ok(x, y)
        if eligible and not eligible(x, y) then return false end
        return from == nil or ai.reach(from[1], from[2], x, y)
    end
    local spots = (mem.gspots or {})[player]
    if spots ~= nil and next(spots) then
        local visible = {}
        for _, id in ipairs(ai.seen{enemy = true, category = "building", armed = true}) do
            local u = ai.unit(id)
            if u then visible[#visible + 1] = u end
        end
        local best = nil
        for _, k in ipairs(ai.keys(spots)) do
            local s = spots[k]
            if not (near(s.x, s.y, not_x, not_y, M.ARRIVE)) and not tower_near(s.x, s.y, M.TOWER_AVOID, visible)
                    and (best == nil or s.t > best.t) and ok(s.x, s.y) then
                best = s
            end
        end
        if best ~= nil then
            return best.x, best.y
        end
    end
    for _, e in ipairs(view.enemies or {}) do
        if e.player == player and (e.town_x or -1) >= 0 and not near(e.town_x, e.town_y, not_x, not_y, M.ARRIVE)
                and ok(e.town_x, e.town_y) then
            return e.town_x, e.town_y
        end
    end
    return nil
end

-- A formation around a bay or blocked ground can have its center
-- on a different land mass from every soldier. Retry from the
-- nearest actual member, keeping all the usual destination filters.
local function raid_from_member(view, mem, g, recs, cx, cy, ahead)
    local here, best
    for _, u in ipairs(recs) do
        local d = d2(u.x, u.y, cx, cy)
        if not best or d < best then here, best = u, d end
    end
    if best == 0 or ai.reach(cx, cy, here.x, here.y) then return end
    local x, y = M.raid_place(view, mem, g.target, g.x, g.y, {here.x, here.y}, ahead)
    if not x then return end
    for _, u in ipairs(recs) do
        if u ~= here and not ai.reach(u.x, u.y, x, y) then return end
    end
    print(string.format("classic_lua raid.origin id=%d n=%d center=%d,%d from=%d,%d to=%d,%d",
        g.id, #recs, cx, cy, here.x, here.y, x, y))
    return x, y, here
end

-- a push's next place: the target's known building (the memory) within PUSH_SCAN tiles nearest the group, a tower
-- or its town centre counting PUSH_PULL tiles nearer than the rest, walls left out, and with g.cover_max those more
-- known defences cover left out too; not the place just reached (nil: none known)
M.PUSH_SCAN = 60
M.PUSH_PULL = 15
M.PUSH_COVER = 2       -- a defence covers its range + this
M.PUSH_LOOK_MS = 10000
local function push_place(g, cx, cy, keep, eligible)
    if g.target == 0 then
        return nil
    end
    local defs = g.cover_max ~= nil and defences_near(cx, cy, M.PUSH_SCAN + 10, M.PUSH_COVER) or nil
    local best, bs = nil, nil
    for _, m in ipairs(ai.memory{player = g.target, buildings = true, near = {cx, cy, M.PUSH_SCAN}, limit = 64}) do
        if not is_wall(m.type) and (keep or not (g.x >= 0 and near(m.x, m.y, g.x, g.y, 1)))
                and (not eligible or eligible(m.x, m.y))
                and (defs == nil or cover(defs, m.x, m.y) <= g.cover_max) then
            local s = isqrt(d2(m.x, m.y, cx, cy))
            local c = ai.class(m.type)
            if is_centre(m.type) or (c ~= nil and (c.attack or 0) > 0) then
                s = s - M.PUSH_PULL
            end
            if bs == nil or s < bs or (s == bs and m.id < best.id) then
                best, bs = m, s
            end
        end
    end
    if best == nil then
        return nil
    end
    return best.x, best.y
end

-- the enemies' gather spots (citizens or boats seen; one spot per 8 tiles, 8 per player; forgotten when seen empty
-- for a minute). Cheap: one ai.seen over citizens and boats a step
function M.note_spots(mem)
    mem.gspots = mem.gspots or {}
    local now = ai.time()
    local ids = ai.seen{enemy = true, category = "citizen"}
    local boats = ai.seen{enemy = true, category = "boat"}
    for _, b in ipairs(boats) do
        ids[#ids + 1] = b
    end
    local cols = ai.get(ids, {"x", "y", "player"})
    for k = 1, #ids do
        local x, y, p = cols.x[k], cols.y[k], cols.player[k]
        if x ~= nil then
            mem.gspots[p] = mem.gspots[p] or {}
            local spots = mem.gspots[p]
            local found = nil
            for _, key in ipairs(ai.keys(spots)) do
                if near(spots[key].x, spots[key].y, x, y, 8) then
                    found = spots[key]
                end
            end
            if found ~= nil then
                found.t = now
            else
                local keys = ai.keys(spots)
                if #keys >= 8 then
                    -- the oldest goes
                    local old = nil
                    for _, key in ipairs(keys) do
                        if old == nil or spots[key].t < spots[old].t then
                            old = key
                        end
                    end
                    spots[old] = nil
                end
                spots[x * 10000 + y] = {x = x, y = y, t = now}
            end
        end
    end
    -- forget a spot seen empty for a minute (its tile is in sight and nobody was seen there)
    for _, p in ipairs(ai.keys(mem.gspots)) do
        local spots = mem.gspots[p]
        for _, key in ipairs(ai.keys(spots)) do
            local s = spots[key]
            if now - s.t > 60000 then
                local t = ai.tile(s.x, s.y)
                if t ~= nil and t.visible then
                    spots[key] = nil
                end
            end
        end
    end
end

-- Optional siege orders share the group's normal targeting and movement rules.
M.is_wall, M.defended, M.defences_near = is_wall, defended, defences_near

local function follow_order(g, order, x, y)
    if not order then return end
    if order == "advance" then
        set_state(g, "moving")
        move(g, g.cx, g.cy, x, y, true, true)
    else
        set_state(g, "fighting")
    end
    return true
end

-- Let a gun line draw the first volley before its faster riders
-- charge. This only affects the approach to a land engagement.
local firearms = {inf07_arquebus=true, inf08_musketeer=true, inf09_grenadier=true}
local cuirassier = {cav07_royal_cuirassier_sword=true, cav09_imperial_cuirassier_sword=true}

local function rear_guard(g, recs, cands, view)
    if (g.task ~= "attack" and g.task ~= "raid") or #cands == 0 or #recs < 11
            or g.air or g.sea or g.crossing or g.wait_gun or view.time < (g.charge_next or 0) then return end
    if g.charge_t and view.time - g.charge_t >= 30000 then g.charge_t = nil end
    local x, y, n, riders, reserved = 0, 0, 0, {}, 0
    local weapons = require("lib.tactics").SIEGE
    for _, u in ipairs(recs) do
        if weapons[u.type] then return end
        if not M.committed[u.id] then
            if firearms[u.type] then
                x, y, n = x+u.x, y+u.y, n+1
            elseif cuirassier[u.type] then
                riders[#riders+1] = u
            end
        elseif cuirassier[u.type] then
            reserved = reserved + 1
        end
    end
    if n < 8 then return end
    -- A separate order can leave too few riders to hold. Its missing
    -- aim alone should not pull the gun infantry out of their volley.
    if #riders < 3 then return nil, #riders + reserved >= 3 end
    x, y = (x+n//2)//n, (y+n//2)//n
    local seen, engage = false, g.charge_t and view.time - g.charge_t >= 8000
    for _, c in ipairs(cands) do
        local enemy = c.u
        if c.kind == "soldier" and (enemy.attack or 0) > 0 then
            seen = true
            if near(x, y, enemy.x, enemy.y, 6) then engage = true end
            if not engage then
                for _, u in ipairs(riders) do
                    if near(u.x, u.y, enemy.x, enemy.y, 2) then
                        engage = true
                        break
                    end
                end
            end
            if engage then break end
        end
    end
    if not seen then return end
    if engage then
        g.charge_next, g.charge_t = view.time + 30000, nil
        return
    end
    local walk = {}
    for _, u in ipairs(riders) do
        local closing = u.action == "move" and u.tx and u.ty and near(u.tx, u.ty, x, y, 1)
        if not closing and not near(x, y, u.x, u.y, 2) then walk[#walk+1] = u.id end
    end
    if #walk > 0 and ai.move(walk, x, y, {forced=true}) ~= "ok" then return end
    for _, u in ipairs(riders) do
        M.committed[u.id], g.aims[u.id] = true, nil
    end
    if not g.charge_t then
        print(string.format("classic_lua counter.screen group=%d guns=%d riders=%d walk=%d", g.id, n, #riders, #walk))
        g.charge_t = view.time
    end
    return true
end

-- Stone guards can pick up another target while pursuing the first
-- one. Break off under enemy towers if the guard is more than one
-- move from both home and its post. Answer threats at the post.
local function recall_guard(g, view, recs, cands, cx, cy)
    -- Keep ordinary target selection when holding the line. Checking
    -- for tower cover removes protected enemies from the candidate list.
    if g.task ~= "defend" or near(cx, cy, g.x, g.y, M.LEG)
            or near(cx, cy, view.town_x, view.town_y, M.LEG) then return false end
    if not guard_targets(g, recs, cands, view) then return false end
    for _, c in ipairs(cands) do
        if near(c.u.x, c.u.y, g.x, g.y, 6) then return false end
    end
    if g.state == "fighting" then g.way_t = 0 end
    g.aims = {}
    local ids = move(g, cx, cy, g.x, g.y, true)
    if ids then
        for i = 1, #ids, 24 do
            print(string.format("classic_lua guard.recall id=%d n=%d from=%d,%d post=%d,%d members=%s",
                g.id, #ids, cx, cy, g.x, g.y, table.concat(ids, ",", i, math.min(i+23, #ids))))
        end
    end
    set_state(g, "moving")
    return true
end

-- one group's step
local function group_step(g, view, mem, full_post, siege, eligible)
    if g.sea or g.air or g.crossing or g.mission == 3 then eligible = nil end
    local recs, cx, cy, str, sx, sy = members(g)
    if #g.units == 0 then
        print(string.format("group gone id=%d task=%s lost=%d", g.id, g.task, g.lost or 0))
        mem.groups[g.id] = nil
        return
    end
    if cx == nil then
        return   -- every unit is carried or garrisoned
    end
    g.cx, g.cy, g.strength = cx, cy, str
    if g.manual then
        return   -- [armies.c det, skirmish.c] its module orders it
    end
    if g.task == "scout" then
        scout_step(g, recs, cx, cy, view)
        return
    end
    local tx, ty = view.town_x, view.town_y
    local home_x, home_y = g.home_x, g.home_y
    if home_x < 0 then
        home_x, home_y = tx, ty
    end
    if g.task == "retreat" then
        -- A wide formation can spend minutes just outside the
        -- arrival circle because both mean coordinates round down.
        -- Scale the destination and radius by the same number of
        -- unembarked members as the coordinate sums.
        local radius = M.ARRIVE + 2
        local n = #recs
        if near(cx, cy, g.x, g.y, radius) or (g.direct_home_t and view.time >= g.direct_home_t
                and near(sx, sy, g.x * n, g.y * n, radius * n)) then
            g.task = "defend"
            g.radius = (tx >= 0 and g.x == tx and g.y == ty) and view.claim_range or 12
            g.way_t = 0
            set_state(g, "arrived")
            return
        end
        move(g, cx, cy, g.x, g.y, true)
        return
    end
    if siege and follow_order(g, siege.battery(g, recs, view)) then return end
    -- a raid that meets more than it can fight goes home
    if g.task == "raid" and home_x >= 0 then
        local foes = ai.seen{enemy = true, armed = true, near = {cx, cy, 10}}
        local enemy = 0
        for _, id in ipairs(foes) do
            local u = ai.unit(id)
            if u ~= nil and (u.category == "soldier" or u.category == "building") then
                enemy = enemy + u.hp * (u.attack or 0)
            end
        end
        if enemy * 2 > str * 3 then
            g.task = "retreat"
            g.x, g.y = home_x, home_y
            g.way_t = 0
            g.aims = {}
            set_state(g, "moving")
            print(string.format("group flee id=%d enemy=%d own=%d", g.id, enemy, str))
            move(g, cx, cy, g.x, g.y, true)
            return
        end
    end
    local radius = g.task == "defend" and 6 or M.ENGAGE
    -- At its exact post a guard uses one search for both circles.
    -- Include the whole assigned area even when it exceeds six tiles.
    if full_post and g.task == "defend" and (g.role == "army" or g.role == "pool") and not g.sea
        and cx == g.x and cy == g.y and g.radius > radius then
        radius = g.radius
    end
    local cands = candidates(g, cx, cy, radius)
    if siege and g.opening then
        for i = #cands, 1, -1 do
            local c = cands[i]
            if c.kind == "wall" and siege.passed(g, c.u, view.time) then table.remove(cands, i) end
        end
    end
    if siege and follow_order(g, siege.escort(g, recs, mem, cands, view)) then return end
    local screening, reserved_wing
    if siege and full_post then screening, reserved_wing = rear_guard(g, recs, cands, view) end
    if view.stone_guard and #cands > 0 and recall_guard(g, view, recs, cands, cx, cy) then return end
    local fighting, land, waiting = fight(g, recs, cands, siege, full_post and view)
    if fighting > 0 then
        set_state(g, "fighting")
        -- Other escorts can still advance to meet the sortie.
        -- Keep the battery's own attack when one soldier retreats.
        local h = siege and g.shelter
        local others = false
        for _, u in ipairs(recs) do
            if h and h.task == g.task and M.committed[u.id] and h.waiting[u.id] and g.aims[h.gun] then
                M.committed[h.gun] = true
            end
            if g.aims[u.id] == nil and not (reserved_wing and M.committed[u.id] and cuirassier[u.type]) then
                others = true
            end
        end
        -- The fallback walk includes shooters. Leave their attacks
        -- intact when a soldier has held back from a distant target.
        if others and not waiting and not screening then
            -- A fleet can fire at a shore target. Sending its members
            -- to the target's land tile cancels their attacks.
            if land == nil then
                avoid_ships(g, recs, cands)
            elseif not g.sea then
                move(g, cx, cy, land.u.x, land.u.y, false)
            end
        end
        return
    end
    g.aims = {}
    local ships = false
    for _, c in ipairs(cands) do
        if c.kind == "ship" then
            ships = true
        end
    end
    if ships then
        avoid_ships(g, recs, cands)
        return
    end
    if g.state == "fighting" then
        g.way_t = 0
    end
    if g.state == "forming" then
        local n, count = 0, 0
        for _, u in ipairs(recs) do
            count = count + 1
            if near(u.x, u.y, g.way_x, g.way_y, 6) then
                n = n + 1
            end
        end
        if ai.time() - g.state_t < M.FORM_MS and n * 5 < count * 4 then
            return
        end
        g.way_t = 0
        set_state(g, "moving")
    end
    if g.task == "defend" then
        if g.x < 0 then
            g.x, g.y = cx, cy
        end
        if near(cx, cy, g.x, g.y, M.ARRIVE) then
            set_state(g, "arrived")
            local strays = {}
            for _, u in ipairs(recs) do
                if not near(u.x, u.y, g.x, g.y, 10) and u.action == "idle" then
                    strays[#strays + 1] = u.id
                end
            end
            if #strays > 0 then
                ai.move(strays, g.x, g.y, {forced = false})
            end
            return
        end
        -- Losing contact ends the fight on land as well as at sea.
        -- Otherwise every step resets the waypoint and a stalled
        -- march still looks like a battle to the commander.
        if g.state == "arrived" or g.state == "fighting" then
            set_state(g, "moving")
        end
        move(g, cx, cy, g.x, g.y, false)
        return
    end
    -- [push] on its way, the place looked at again every PUSH_LOOK_MS (a place the towers now cover is given up)
    if g.task == "push" and g.cover_max ~= nil and g.x >= 0 and ai.time() - (g.place_t or 0) >= M.PUSH_LOOK_MS then
        g.place_t = ai.time()
        local nx, ny = push_place(g, cx, cy, true, eligible)
        if nx ~= nil and (nx ~= g.x or ny ~= g.y) then
            g.x, g.y = nx, ny
            g.way_t = 0
            print(string.format("group next id=%d task=%s to=%d,%d", g.id, g.task, nx, ny))
        end
    end
    -- attack and raid
    if g.x < 0 or near(cx, cy, g.x, g.y, M.ARRIVE) then
        local nx, ny = nil, nil
        if g.task == "raid" then
            -- Two destinations more than ARRIVE apart can both be
            -- inside the group's arrival circle. There was no target
            -- to fight here. Look beyond every site already reached.
            local function ahead(x, y)
                return not near(cx, cy, x, y, M.ARRIVE) and (not eligible or eligible(x, y))
            end
            nx, ny = M.raid_place(view, mem, g.target, g.x, g.y, g.same_land and {cx, cy} or nil, ahead)
            if not nx and g.same_land and g.role == "raid" then
                local origin
                nx, ny, origin = raid_from_member(view, mem, g, recs, cx, cy, ahead)
                -- Plan this first leg from the same reachable tile.
                -- Keep the actual center for combat and arrival checks.
                if origin then cx, cy = origin.x, origin.y end
            end
        end
        if g.task == "push" then
            nx, ny = push_place(g, cx, cy, false, eligible)
        end
        -- Ships and space fleets get their next patrol from the army.
        -- Do not turn a completed naval attack into a walk to the enemy town.
        if nx == nil and not g.sea and g.task ~= "raid" and not (g.task == "push" and g.cover_max ~= nil) then
            -- the target's nearest unit seen within 30 tiles, else its town as last seen
            local f = {enemy = true, near = {cx, cy, 30}}
            if g.target ~= 0 then
                f.player = g.target
            end
            local ids = ai.seen(f)
            for _, id in ipairs(ids) do
                local u = ai.unit(id)
                if u ~= nil and u.category ~= "boat" and u.category ~= "ship" and u.category ~= "resource"
                        and u.category ~= "animal" and u.category ~= "ambient"
                        and (not eligible or eligible(u.x, u.y))
                        and not (siege and g.opening and is_wall(u.type) and siege.passed(g, u, view.time)) then
                    nx, ny = u.x, u.y
                    break
                end
            end
            if nx == nil then
                for _, e in ipairs(view.enemies or {}) do
                    if e.player == g.target and e.town_x >= 0 and not near(e.town_x, e.town_y, g.x, g.y, M.ARRIVE)
                            and (not eligible or eligible(e.town_x, e.town_y)) then
                        nx, ny = e.town_x, e.town_y
                    end
                end
            end
        end
        if nx == nil then
            set_state(g, "arrived")
            return
        end
        g.x, g.y = nx, ny
        g.way_t = 0
        print(string.format("group next id=%d task=%s to=%d,%d", g.id, g.task, nx, ny))
    end
    set_state(g, "moving")
    move(g, cx, cy, g.x, g.y, false)
end

-- every group's step: call once a strategy step, after the economy's orders. Both bounds are opt-in (nil: every
-- group), and the groups left over step first at the next call:
-- - mem.step_max: at most that many groups a step (a deathmatch's dozens of groups, each with its ai.seen and ai.unit
--   reads, passed a script's instruction budget in one step);
-- - mem.step_used_k: no further group once the call has used that share (in thousandths) of its instruction budget
--   (ai.used; a large game's groups of 40-60 soldiers passed the budget with 8 groups a step). The first group of a
--   step always steps
local function over_share(k, setup)
    if k == nil or ai.used == nil then
        return false
    end
    local used, budget = ai.used()
    return budget ~= nil and budget > 0 and (used - (setup or 0)) * 1000 > budget * k
end
M.over_share = over_share

-- Exclude this call's one-off setup from the soft group cutoff. The Lua
-- host still charges every instruction against the hard limit.
-- full_post opts into the full defence radius when a group is on its post.
function M.step(view, mem, setup, full_post, siege, eligible)
    M.init(mem)
    M.note_spots(mem)
    local all = M.all(mem)
    local max = mem.step_max
    if (max == nil or #all <= max) and mem.step_used_k == nil then
        for _, g in ipairs(all) do
            group_step(g, view, mem, full_post, siege, eligible)
        end
    elseif #all > 0 then
        if max == nil or max > #all then
            max = #all
        end
        local first = (mem.step_next or 0) % #all
        local done = 0
        for k = 0, max - 1 do
            if k > 0 and over_share(mem.step_used_k, setup) then
                break
            end
            group_step(all[(first + k) % #all + 1], view, mem, full_post, siege, eligible)
            done = done + 1
        end
        mem.step_next = first + done
    end
    if view.time % 30000 < 1000 then
        for _, g in ipairs(M.all(mem)) do
            print(string.format("group id=%d task=%s state=%s units=%d str=%d x=%d y=%d tx=%d ty=%d lost=%d", g.id, g.task,
                g.state, #g.units, g.strength or 0, g.cx or -1, g.cy or -1, g.x, g.y, g.lost or 0))
            -- Keep each roster below the 400-byte script trace limit even with ten-digit IDs.
            if g.task == "attack" then
                for first = 1, #g.units, 28 do
                    print(string.format("group.roster id=%d home=%d,%d units=%s", g.id, view.town_x, view.town_y,
                        table.concat(g.units, ",", first, math.min(first + 27, #g.units))))
                end
            end
        end
    end
end

-- the enemy to fight: the one with the largest economy seen (the most citizens and boats seen at once), a known town
-- first; nil when none is known
function M.pick_enemy(view, mem)
    mem.econ = mem.econ or {}
    for _, e in ipairs(view.enemies or {}) do
        if (mem.econ[e.player] or 0) < e.citizens_seen then
            mem.econ[e.player] = e.citizens_seen
        end
    end
    local best, best_score = nil, -1
    for _, e in ipairs(view.enemies or {}) do
        local spots = (mem.gspots or {})[e.player]
        if e.town_x >= 0 or (spots ~= nil and #ai.keys(spots) > 0) then
            local score = (mem.econ[e.player] or 0) * 10 + e.epoch * 100 + (e.town_x >= 0 and 1 or 0)
            if score > best_score then
                best, best_score = e, score
            end
        end
    end
    return best
end

-- the strength and count of the groups of a task (nil: every group)
function M.strength(mem, task)
    local s, n = 0, 0
    for _, g in ipairs(M.all(mem)) do
        if task == nil or g.task == task then
            s = s + (g.strength or 0)
            n = n + #g.units
        end
    end
    return s, n
end

-- retreat every group but the scouts (or one group) to (x, y), the town by default
function M.retreat(view, mem, g, x, y)
    x = x or view.town_x
    y = y or view.town_y
    if x == nil or x < 0 then
        return
    end
    local list = g ~= nil and {g} or M.all(mem)
    for _, grp in ipairs(list) do
        if grp.task ~= "scout" then
            grp.task = "retreat"
            grp.x, grp.y = x, y
            grp.way_t = 0
            grp.aims = {}
            set_state(grp, "moving")
        end
    end
end

return M
