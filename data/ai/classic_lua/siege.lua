-- Coordinated land attacks with ranged siege. Work from visible
-- units, known buildings and hits reported by the current player.
local G = require("lib.groups")
local weapon = require("lib.tactics").SIEGE
local M = {}
local OPENING_MS = 180000
local VOLLEY_MS = 25000

local function d2(x, y, a, b)
    return (a-x)*(a-x) + (b-y)*(b-y)
end

local function near(x, y, a, b, r)
    return d2(x, y, a, b) <= r*r
end

local function round(x)
    return math.floor(x + 0.5)
end

local function offensive(g)
    return not g.sea and g.x >= 0 and (g.task == "attack" or g.task == "raid" or g.task == "push")
end

local function same_goal(g, assignment)
    return assignment.gx == g.x and assignment.gy == g.y and assignment.task == g.task
end

-- Let a raid finish a volley or use the opening it just made.
-- Its normal checks for peace, casualties and retreat still apply.
function M.raid_goal(g, now)
    local line, hole = g.line, g.opening
    if line and line.firing and same_goal(g, line)
            and now-line.firing <= 2200 and now-line.last <= 14000 then return line end
    if hole and same_goal(g, hole) and now < (g.advance_until or 0) then return hole end
end

-- Keep the last assignment long enough to recognize an escort
-- whose guns have just fallen. A wall order cannot qualify it.
function M.recent_tower(g, now)
    local line = g.line
    return line and line.gun and line.id and not line.wall and line.firing and same_goal(g, line)
        and now - line.firing <= VOLLEY_MS
end

-- An opening only applies to this approach. A second wall behind
-- it can still block the way to the target.
function M.passed(g, u, now)
    local h = g.opening
    if not h or now-(h.confirmed or h.at) >= OPENING_MS or not same_goal(g, h) then return false end
    -- On a shallow approach a nearby gate along the broken wall can
    -- project well beyond the gap. A raid should press on to the target.
    -- Seeing the hole again doesn't refresh our knowledge of the wall.
    if now-h.at < OPENING_MS then
        if h.axis == "x" and u.y == h.y and math.abs(u.x-h.x) <= G.ENGAGE then return true end
        if h.axis == "y" and u.x == h.x and math.abs(u.y-h.y) <= G.ENGAGE then return true end
    end
    local x, y = h.gx-h.x, h.gy-h.y
    return (u.x-h.x)*x + (u.y-h.y)*y <= 4*math.sqrt(x*x+y*y)
end

-- Fog leaves the tile unknown. Even a replacement foundation closes the gap.
local function wall_gap(h)
    local tile = ai.tile(h.x, h.y)
    if not (tile and tile.visible) then return end
    for _, id in ipairs(ai.seen{enemy=true, category="building", near={h.x, h.y, 1}}) do
        local u = ai.unit(id)
        if u and u.x == h.x and u.y == h.y and G.is_wall(u.type) then return false end
    end
    return true
end

local function check_opening(g, now, force)
    local h = g.opening
    if not h or not same_goal(g, h) or (not force and now < (h.check or 0)) then return end
    h.check = now + 5000
    local open = wall_gap(h)
    if open == false then
        g.opening, g.advance_until, g.wait_until = nil, nil, nil
    elseif open then
        h.confirmed = now
        return true
    end
end

local function stage(g, now, fighting)
    g.way_t, g.path = 0, nil
    if not fighting then g.aims = {} end
    g.wait_until, g.advance_until = now + 9000, now + 41000
end

local function aim_across(g, h)
    h.gx, h.gy = g.x, g.y
    local dx, dy = g.x-h.x, g.y-h.y
    local step = 5 / math.max(5, math.sqrt(dx*dx+dy*dy))
    h.ax, h.ay = h.x + round(dx*step), h.y + round(dy*step)
end

local function passage(g, x, y, now, fighting)
    g.opening = {x=x, y=y, task=g.task, at=now}
    aim_across(g, g.opening)
    stage(g, now, fighting)
end

-- Infer the axis only from a visible straight section. A corner,
-- an isolated piece or a destination along the wall is ambiguous.
local function wall_axis(h)
    local row, column = false, false
    for _, id in ipairs(ai.seen{enemy=true, category="building", near={h.x, h.y, 1}}) do
        local u = ai.unit(id)
        if u and G.is_wall(u.type) then
            if u.y == h.y and math.abs(u.x-h.x) == 1 then row = true end
            if u.x == h.x and math.abs(u.y-h.y) == 1 then column = true end
        end
    end
    if row and not column and h.gy ~= h.y then return "x" end
    if column and not row and h.gx ~= h.x then return "y" end
end

-- Both destinations must lie beyond the wall from the firing position.
-- A tower on the near side is no reason to cross.
local function across(origin, wall, first, next_goal)
    return (origin < wall and first > wall and next_goal > wall)
        or (origin > wall and first < wall and next_goal < wall)
end

-- A town push can change buildings before it finishes crossing the
-- wall. Keep the original breach clock and never call the guns back.
local function reuse_gap(g, now)
    local h = g.opening
    if not h or not h.sx or g.task ~= "push" or h.task ~= "push" or same_goal(g, h)
            or now-h.at >= OPENING_MS or not near(g.cx, g.cy, h.x, h.y, G.ENGAGE)
            or not wall_gap(h) then return end
    local axis = wall_axis(h)
    if not (axis == "x" and across(h.sy, h.y, h.gy, g.y)
            or axis == "y" and across(h.sx, h.x, h.gx, g.x)) then return end
    print(string.format("classic_lua fort.reuse group=%d at=%d,%d from=%d,%d goal=%d,%d axis=%s origin=%d,%d",
        g.id, h.x, h.y, h.gx, h.gy, g.x, g.y, axis, h.sx, h.sy))
    h.axis, h.confirmed, h.check = axis, now, now + 5000
    aim_across(g, h)
end

local function breach(g, line, now, fighting)
    passage(g, line.x, line.y, now, fighting)
    g.opening.move_guns = true
    if g.task == "raid" and line.built then g.opening.axis = wall_axis(g.opening) end
    if g.task == "push" and line.built then g.opening.sx, g.opening.sy = line.sx, line.sy end
    print(string.format("classic_lua fort.passage group=%d task=%s target=%d at=%d,%d",
        g.id, g.task, line.id, line.x, line.y))
end

-- Move up to the near edge once, while the group is still assembling.
-- A quick sortie can delay this move. After a long fight the column may
-- already be beyond the opening, so don't call its guns back.
local function approach(g, guns, sx, sy, tower, now)
    local h = g.opening
    if not h or not h.move_guns then return end
    h.move_guns = nil
    if tower or now >= g.wait_until or not same_goal(g, h) then return end
    if now > h.at then
        if not check_opening(g, now, true) then return end
        stage(g, now)
    end
    local dx, dy = h.x-sx, h.y-sy
    local dist = math.max(1, math.sqrt(dx*dx+dy*dy))
    local x, y = h.x-round(dx/dist), h.y-round(dy/dist)
    if not near(sx, sy, x, y, 1) and ai.reach(sx, sy, x, y) then
        local advance = {}
        for _, u in ipairs(guns) do advance[#advance+1] = u.id end
        ai.move(advance, x, y, {forced=true})
    end
end

local function crossing(g, now)
    local h = g.opening
    if not h or now >= (g.advance_until or 0) or not M.passed(g, h, now)
            or near(g.cx, g.cy, g.x, g.y, G.ARRIVE) then return end
    if now < g.wait_until then return "hold" end
    if near(g.cx, g.cy, h.ax, h.ay, 3) then return end
    return "advance", h.ax, h.ay
end

-- Keep the infantry back even after a move finishes. They can
-- reacquire the tower automatically before the next strategy step.
local function screen(line, recs, target, fresh)
    local pull = {}
    for _, u in ipairs(recs) do
        if not G.committed[u.id] and not weapon[u.type]
                and (fresh or u.action == "attack" or not near(u.x, u.y, line.hx, line.hy, 4)
                    or (target.armed and near(u.x, u.y, target.x, target.y, (target.range or 0)//100+1)))
                and not (u.action == "move" and u.tx and near(u.tx, u.ty, line.hx, line.hy, 2)) then
            pull[#pull+1] = u.id
        end
    end
    return #pull == 0 or ai.move(pull, line.hx, line.hy, {forced=true}) == "ok"
end

-- Try a firing tile on the near side. An attack order alone can
-- leave a gun behind its own formation just outside firing range.
local function post(gun, t, range, opening)
    local from = opening and near(gun.x, gun.y, opening.x, opening.y, 6) and opening or gun
    local dx, dy = from.x-t.x, from.y-t.y
    local dist = math.max(1, math.sqrt(dx*dx+dy*dy))
    local reach = range/100 - 0.65
    -- The combat reach check for a projectile adds the attacker's
    -- collision radius. A guard tower's radius is one tile.
    local offset = t.type:find("^b_guard_tower_") and 100 or 50
    local defs = G.defences_near(t.x, t.y, 26, 1)
    for _, side in ipairs({0, 1, -1, 2, -2}) do
        local x = t.x + round((dx*reach - dy*side)/dist)
        local y = t.y + round((dy*reach + dx*side)/dist)
        local dd = d2(x, y, t.x, t.y)*10000
        if dd < range*range and dd > ((t.range or 0)+offset)^2 and not G.defended(defs, x, y) then
            local tile = ai.tile(x, y)
            if tile and tile.explored and ai.reach(gun.x, gun.y, x, y) then return x, y end
        end
    end
end

-- A single arrow can be in flight when a gun stops. Reposition
-- only the gun taking sustained fire at half health or less. Let the
-- next attack order bring it back to the edge of its own range.
local function pull_gun(line, u, t, hits, now, count)
    local step = line.pull and line.pull[u.id]
    if step then
        if now < step.until_ms and u.action == "move" and u.tx and near(u.tx, u.ty, step.x, step.y, 1) then
            return true
        end
        if now < step.ready then return false end
        line.pull[u.id] = nil
    end
    if not (t.armed and hits and hits[u.id] == t.id) then return false end
    line.incoming = line.incoming or {}
    local prior = line.incoming[u.id]
    line.incoming[u.id] = now
    if count > 1 then
        -- Compare the damage taken by this gun with the tower's
        -- losses to the whole battery over the same span. Keep firing
        -- if the tower should fall for less than half our remaining HP.
        line.exposure = line.exposure or {}
        local first = line.exposure[u.id]
        if not first or not prior or now-prior > 8500 then
            line.exposure[u.id] = {gun=u.hp, tower=t.hp}
            return false
        end
        local dealt = first.tower - t.hp
        local lost = math.max(0, first.gun - u.hp)
        if dealt > 0 and dealt * u.hp > 2 * lost * t.hp then return false end
    end
    if not prior or now-prior > 8500 or u.hp*2 > u.hp_max then return false end
    if not u.px or not t.px then return false end
    local dx, dy = u.px-t.px, u.py-t.py
    local dist = math.max(1, math.sqrt(dx*dx+dy*dy))
    local shift = math.max(100, u.range + 150 - dist)
    local x, y = (u.px + round(dx*shift/dist))//100, (u.py + round(dy*shift/dist))//100
    local tile = ai.tile(x, y)
    if not tile or not tile.explored or not ai.reach(u.x, u.y, x, y) then return false end
    if ai.move({u.id}, x, y, {forced=true}) ~= "ok" then return false end
    line.pull = line.pull or {}
    line.pull[u.id] = {x=x, y=y, until_ms=now+7500, ready=now+30000}
    print(string.format("classic_lua fort.adjust gun=%d tower=%d range=%d reply=%d at=%d,%d dist=%d hp=%d guns=%d",
        u.id, t.id, u.range, t.range, x, y, round(dist), u.hp, count))
    return true
end

-- A repairer can undo more damage than one gun deals. Keep the
-- salvo together if it could finish the building now. Otherwise
-- allow one gun to target a visible repairer.
local function repair_crew(guns, target)
    if #guns < 2 or not target.hp_max or target.hp >= target.hp_max then return end
    local damage = 0
    for _, u in ipairs(guns) do
        damage = damage + (u.attack or 0) * ai.damage(u.type, target.type) // 100
    end
    if damage == 0 or target.hp <= damage then return end
    local crew = {}
    for _, id in ipairs(ai.seen{enemy=true, category="citizen", near={target.x,target.y,5}}) do
        local w = ai.unit(id)
        if w and w.action == "repair" and w.target == target.id then crew[#crew+1] = w end
    end
    return crew
end

-- Do not pull a gun into tower range or move the screen to chase
-- a citizen. An interrupted repair loses priority on the next check.
local function suppress(gun, crew, target)
    for _, worker in ipairs(crew) do
        if d2(gun.x,gun.y,worker.x,worker.y)*10000 <= gun.range*gun.range
                and ai.can_hurt(gun.type, worker.type) then
            if gun.target == worker.id then return true end
            if ai.attack({gun.id}, worker.id) == "ok" then
                print(string.format("classic_lua fort.crew gun=%d target=%d citizen=%d",
                    gun.id, target.id, worker.id))
                return true
            end
        end
    end
end

local function aim(line, guns, t, range, now, opening, hits)
    local forward, fire = {}, {}
    local crew = repair_crew(guns, t)
    for _, u in ipairs(guns) do
        local busy = pull_gun(line, u, t, hits, now, #guns)
        if not busy and crew and suppress(u, crew, t) then
            crew, busy = nil, true
        end
        local outside = not busy and not (line.pull and line.pull[u.id]) and t.armed
            and d2(u.x, u.y, t.x, t.y)*10000 > u.range*u.range
        if outside and not line.px and now >= (line.check or 0) then
            line.px, line.py = post(u, t, range, opening)
            line.check = now + 8000
        end
        if outside and line.px then
            if now >= (line.go_at or 0) and not (u.action == "move" and u.tx and near(u.tx, u.ty, line.px, line.py, 1)) then
                forward[#forward+1] = u.id
            end
        elseif not busy and (u.action ~= "attack" or u.target ~= t.id) then
            fire[#fire+1] = u.id
        end
    end
    if #forward > 0 then
        line.go_at = now + 6500
        if ai.move(forward, line.px, line.py, {forced=true}) ~= "ok" then return false end
    end
    return #fire == 0 or ai.attack(fire, t.id) == "ok"
end

-- Focus the tower that hit us. Hand the group back to ordinary
-- combat when riders reach the guns, the enemy army is stronger
-- or the guns cannot outrange a visible defence.
local function choose(g, recs, view, sx, sy, range)
    local dx, dy = g.x-sx, g.y-sy
    local len = dx*dx+dy*dy
    local line, struck = g.line, {}
    if view.guard_hits then
        for _, u in ipairs(recs) do
            local id = view.guard_hits[u.id]
            if id then struck[id] = true end
        end
    end
    local tower, td, wall, wd, blocked
    local threat = 0
    for _, id in ipairs(ai.seen{enemy=true, near={sx, sy, 14}}) do
        local t = ai.unit(id)
        -- Armed citizens can defend a work site. They are not a field army.
        if t and t.category ~= "citizen" then
            local wx, wy = t.x-sx, t.y-sy
            local dd = wx*wx+wy*wy
            if t.armed and g.target ~= 0 and t.player ~= g.target then return end
            if t.armed and t.category ~= "building" then
                if t.category ~= "soldier" then return end
                threat = threat + t.hp*(t.attack or 0)
                local close = math.max(6, (t.range or 0)//100+2)
                if dd <= close*close then return end
            elseif t.armed then
                if (t.range or 0) + 50 >= range then return end
                -- An arrow hitting the screen at the next tower does not
                -- justify abandoning a target the battery can finish here.
                if line and line.id == id and dd*10000 <= range*range then
                    dd = -3
                elseif struck[id] then dd = -2 elseif line and line.id == id then dd = -1 end
                if not td or dd < td then tower, td = t, dd end
            elseif t.category == "building" and (g.target == 0 or t.player == g.target) and G.is_wall(t.type) then
                if line and t.x == line.x and t.y == line.y then blocked = true end
                local dot, cross = wx*dx+wy*dy, wx*dy-wy*dx
                if line and id == line.id then
                    wall, wd = t, -1
                elseif dot > 0 and dot <= len and cross*cross <= 9*len and not M.passed(g, t, view.time) then
                    -- A wall segment next to a gate is usually much cheaper to break.
                    local rank = (t.type:find("^b_gate_") and 10000 or 0) + cross*cross*10//len + dd
                    if not wd or rank < wd then wall, wd = t, rank end
                end
            end
        end
    end
    if threat > g.strength or (threat > 0 and not tower and not wall) then return end
    return true, tower, wall, blocked, threat
end

-- Resist a sortie at the gun line. Avoid chasing a defender under
-- a tower. Keep the rest of the escort back for the next shot.
local function intercept(recs, target, sx, sy)
    if G.defended(G.defences_near(target.x, target.y, 24, 1), target.x, target.y) then return end
    local troops = {}
    for _, u in ipairs(recs) do
        if not G.committed[u.id] and not weapon[u.type] and near(u.x, u.y, sx, sy, 9)
                and ai.can_hurt(u.type, target.type) then
            troops[#troops+1] = u
        end
    end
    table.sort(troops, function(a,b)
        local d = d2(a.x, a.y, target.x, target.y)
        local e = d2(b.x, b.y, target.x, target.y)
        if d ~= e then return d < e end
        return a.id < b.id
    end)
    local attack = {}
    for i = 1, math.min(4, #troops) do
        local u = troops[i]
        if u.action == "attack" and u.target == target.id then
            G.committed[u.id] = true
        else
            attack[#attack+1] = u.id
        end
    end
    if #attack > 0 and ai.attack(attack, target.id) == "ok" then
        for _, id in ipairs(attack) do G.committed[id] = true end
    end
end

-- Hold the escort behind the gun and clear of the tower.
local function rally_point(x, y, t)
    local dx, dy = x-t.x, y-t.y
    local dist = math.max(1, math.sqrt(dx*dx + dy*dy))
    local back = math.max(1, (t.range or 0)/100 + 4 - dist)
    return x+round(dx*back/dist), y+round(dy*back/dist)
end

-- A gun already within reach can dismantle the battery while the
-- usual assignment keeps firing at a tower or an escort. Concentrate
-- on the weakest exposed gun, using distance to break ties. Do not
-- close a range disadvantage by sending artillery ahead of its screen.
local function counterfire(g, guns, x, y)
    local targets = {}
    local shore = g.landing and g.landing.expedition
    local filter = {enemy=true, near={x, y, 14}}
    if shore then filter.category, filter.armed = "soldier", true else filter.type = ai.keys(weapon) end
    for _, id in ipairs(ai.seen(filter)) do
        local t = ai.unit(id)
        if t and (weapon[t.type] or shore and t.type:match("^gun_at"))
                and not t.inside and t.hp > 0 then targets[#targets+1] = t end
    end
    if #targets == 0 then return end
    local firing = false
    for _, u in ipairs(guns) do
        local aim, best
        for _, t in ipairs(targets) do
            local distance = d2(u.x, u.y, t.x, t.y)
            if distance*10000 <= u.range*u.range and ai.can_hurt(u.type, t.type)
                    and (not aim or t.hp < aim.hp or t.hp == aim.hp and distance < best) then
                aim, best = t, distance
            end
        end
        if aim then
            local firing_now = u.action == "attack" and u.target == aim.id
            if firing_now or ai.attack({u.id}, aim.id) == "ok" then
                g.aims[u.id], G.committed[u.id], firing = aim.id, true, true
                if not firing_now then
                    print(string.format("classic_lua battery.reply group=%d gun=%d target=%d hp=%d",
                        g.id, u.id, aim.id, aim.hp))
                end
            end
        end
    end
    return firing
end

local function battery_position(recs, guard)
    local guns, sx, sy, range = nil, 0, 0, 10000
    for _, u in ipairs(recs) do
        if weapon[u.type] and not G.committed[u.id] and (not guard or (u.range or 0) >= 300) then
            guns = guns or {}
            guns[#guns+1] = u
            sx, sy = sx+u.x, sy+u.y
            range = math.min(range, u.range or 0)
        end
    end
    if guns then return guns, sx // #guns, sy // #guns, range end
end

-- Called before the ordinary raid strength check. Towers the
-- battery can shell safely need not send the whole force home.
function M.battery(g, recs, view)
    local now = view.time
    -- Defenders can shoot from the post. A single remaining gun
    -- can fire without starting the offensive formation logic.
    if g.task == "defend" and (g.role == "army" or g.role == "pool")
            and not g.sea and not g.air and not g.crossing and g.x >= 0 then
        local guns, x, y = battery_position(recs, true)
        if guns then counterfire(g, guns, x, y) end
        return
    end
    if not offensive(g) then return end
    reuse_gap(g, now)
    check_opening(g, now)
    if #recs < 2 then return end
    local line = g.line
    if line and (not same_goal(g, line) or now-line.last > VOLLEY_MS) then
        g.line, line = nil, nil
        g.retry_at = now + 10000
    end
    if now < (g.retry_at or 0) then return end
    local guns, sx, sy, range = battery_position(recs)
    if not guns or range < 300 then return end
    -- Keep the escort and any other guns in the ordinary group fight.
    if g.task == "attack" and counterfire(g, guns, sx, sy) then return end
    local escorts = 0
    for _, u in ipairs(recs) do
        if not G.committed[u.id] and not weapon[u.type] and (u.attack or 0) > 0 and near(u.x, u.y, sx, sy, 12) then
            escorts = escorts + 1
        end
    end
    if escorts < 3 and #guns < 2 then return end
    local ok, tower, wall, blocked, threat = choose(g, recs, view, sx, sy, range)
    if not ok then
        -- Combat takes over before the ordinary breach check. Keep the
        -- fighters' targets, but remember the gap before the volley expires.
        if line and line.wall and not ai.unit(line.id) and wall_gap(line) then
            breach(g, line, now, true)
            g.line = nil
        end
        return
    end
    -- Once the defenders are gone, keep the battery together to
    -- open one passage. Do not relax the guard against a sortie.
    local alone = #guns >= 2 and not tower and threat == 0
    if escorts < 3 and not alone then return end
    if line and not blocked and not ai.unit(line.id) then
        local tile = ai.tile(line.x, line.y)
        -- Pulling the forward spotter out can hide a tower before the
        -- gun reaches its firing position. Finish the move. Never fire
        -- on a hidden unit or mistake loss of vision for a breach.
        if not tower and not line.wall and line.px and tile and not tile.visible
                and now-line.last <= 18000 then
            local gun = ai.unit(line.gun)
            if gun and gun.action == "move" and gun.tx and near(gun.tx, gun.ty, line.px, line.py, 1) then
                line.firing = now
                return "hold"
            end
        end
        if tile and tile.visible then
            if line.wall then
                breach(g, line, now)
                if wall and M.passed(g, wall, now) then wall = nil end
            elseif g.opening and M.passed(g, g.opening, now) then
                g.advance_until, g.way_t = now + 32000, 0
            end
            g.line, line = nil, nil
        end
    end
    approach(g, guns, sx, sy, tower, now)
    if not tower and (not wall or now < (g.wait_until or 0)) then return crossing(g, now) end
    -- If the party is already past the obstacle, do not call it
    -- back to a slow gun. A tower still warrants a withdrawal.
    if not tower and not line and (d2(g.cx, g.cy, g.x, g.y) < d2(wall.x, wall.y, g.x, g.y)
            or (escorts*3 < #recs and not alone)) then return end
    local t = tower or wall
    if not t or not ai.can_hurt(guns[1].type, t.type) then return end
    local fresh = not line or line.id ~= t.id
    if fresh then
        line = {id=t.id, x=t.x, y=t.y, task=g.task, gx=g.x, gy=g.y,
                wall=not tower, hp=t.hp, last=now, gun=guns[1].id, sx=sx, sy=sy}
        g.line, g.aims = line, {}
        print(string.format("classic_lua fort.volley group=%d task=%s target=%d type=%s at=%d,%d guns=%d"
            .. " escorts=%d range=%d reply=%d gun=%d origin=%d,%d goal=%d,%d hp=%d",
            g.id, g.task, t.id, t.type, t.x, t.y, #guns, escorts, range, t.range or 0,
            guns[1].id, sx, sy, g.x, g.y, t.hp))
    elseif t.hp < line.hp then
        line.hp, line.last = t.hp, now
    end
    local h = g.opening
    if line.wall then line.built = t.built end
    if not aim(line, guns, t, range, now, h and M.passed(g, h, now) and h, view.guard_hits) then
        g.line, g.retry_at = nil, now + 10000
        return
    end
    line.hx, line.hy = rally_point(sx, sy, t)
    line.firing, line.gun = now, guns[1].id
    screen(line, recs, t, fresh)
    return "hold"
end

-- When a melee attacker has reached a gun, cross the screen. A
-- withdrawal needs a real escort on this side and a safe landing.
local function cross_screen(g, recs, gun, attacker)
    if (attacker.range or 1000) > 100 or not near(gun.x, gun.y, attacker.x, attacker.y, 3) then return end
    local ax, ay = gun.x-attacker.x, gun.y-attacker.y
    -- A second weapon may already cover the other side of the
    -- formation. Check the landing against both guns and troops.
    local fire = G.defences_near(gun.x, gun.y, 30, 1)
    for _, id in ipairs(ai.seen{enemy=true, armed=true, near={gun.x, gun.y, 30}}) do
        local foe = ai.unit(id)
        if foe and foe.armed and foe.category ~= "building" then
            fire[#fire+1] = {x=foe.x, y=foe.y, r=math.max(2, (foe.range or 0)//100+1)}
        end
    end
    local best, dist, x, y
    for _, u in ipairs(recs) do
        local dx, dy = u.x-gun.x, u.y-gun.y
        local delta = dx*dx + dy*dy
        if delta >= 1 and delta <= 4^2 and (not dist or delta < dist)
                and dx*ax+dy*ay >= 0 and not weapon[u.type] and (u.attack or 0) > 0
                and ai.can_hurt(u.type, attacker.type) then
            local len = math.sqrt(delta)
            local tx, ty = u.x + round(2*dx/len), u.y + round(2*dy/len)
            if not G.defended(fire, tx, ty) then
                local tile = ai.tile(tx, ty)
                if tile and tile.explored and ai.reach(gun.x, gun.y, tx, ty) then
                    best, dist, x, y = u, delta, tx, ty
                end
            end
        end
    end
    if not best then return end
    if ai.move({gun.id}, x, y, {forced=true}) == "ok" then
        G.committed[gun.id], g.aims[gun.id] = true, nil
        g.gun_cover = g.gun_cover or {task=g.task, gx=g.x, gy=g.y}
        g.gun_cover[gun.id] = {x=x, y=y}
        print(string.format("classic_lua fort.screen group=%d gun=%d foe=%d guard=%d at=%d,%d",
            g.id, gun.id, attacker.id, best.id, x, y))
    end
end

local function crossing_screen(g, recs)
    local step = g.gun_cover
    if not step then return end
    local retained
    if same_goal(g, step) then
        for _, u in ipairs(recs) do
            -- Older saved groups have one destination on the record itself.
            local dest = step[u.id] or (step.gun == u.id and step)
            if dest and not G.committed[u.id] and u.action == "move" and u.tx
                    and near(u.tx, u.ty, dest.x, dest.y, 1) and not near(u.x, u.y, dest.x, dest.y, 1) then
                G.committed[u.id] = true
                retained = retained or {task=g.task, gx=g.x, gy=g.y}
                retained[u.id] = {x=dest.x, y=dest.y}
            end
        end
    end
    g.gun_cover = retained
end

-- A civilian or building should not hold the entire attack's
-- attention while an enemy strikes an unprotected gun.
local function rescue(g, recs, view)
    local help = g.rescue
    if help and view.time >= help.expires then g.rescue, help = nil, nil end
    if not help and not view.guard_hits then return end
    -- Keep the escort on one target. A second gun can still move on
    -- its own hit while the first one is getting behind the line.
    local assigned
    for _, u in ipairs(recs) do
        if weapon[u.type] and not G.committed[u.id] then
            local hit = view.guard_hits and view.guard_hits[u.id]
            local id = hit or (not assigned and help and help.gun == u.id and help.target)
            local t = id and ai.unit(id)
            if t and t.armed and t.category == "soldier" and t.player == g.target
                    and near(u.x, u.y, t.x, t.y, 9) then
                if hit and not assigned then
                    if not help or help.gun ~= u.id or help.target ~= t.id then
                        print(string.format("classic_lua fort.rescue group=%d gun=%d target=%d at=%d,%d near=%d,%d",
                            g.id, u.id, t.id, u.x, u.y, t.x, t.y))
                    end
                    g.rescue = {gun=u.id, target=t.id, expires=view.time+8000}
                end
                if hit then cross_screen(g, recs, u, t) end
                if not assigned then
                    intercept(recs, t, u.x, u.y)
                    assigned = true
                end
            end
        end
    end
end

-- Keep the group movement and target picker from immediately
-- sending a wounded escort back. A rejected move commits nobody.
local function shelter_move(g, recs, h, gun, id, post, hit)
    if not near(post.x, post.y, gun.x, gun.y, 8) then return end
    local pull = {}
    for _, u in ipairs(recs) do
        if h.waiting[u.id] == id and not G.committed[u.id] then
            local moving = u.action == "move"
            if (moving and u.tx and near(u.tx, u.ty, post.x, post.y, 2))
                    or (not moving and u.action ~= "attack" and near(u.x, u.y, post.x, post.y, 3)) then
                G.committed[u.id] = true
            else
                pull[#pull+1] = u.id
            end
        end
    end
    if #pull > 0 and ai.move(pull, post.x, post.y, {forced=true}) == "ok" then
        for _, uid in ipairs(pull) do G.committed[uid], g.aims[uid] = true, nil end
        if hit then
            print(string.format("classic_lua fort.withdraw group=%d gun=%d hit=%d target=%d n=%d at=%d,%d"
                .. " from=%d,%d origin=%d,%d tower=%d,%d",
                g.id, gun.id, hit.id, id, #pull, post.x, post.y,
                hit.x, hit.y, gun.x, gun.y, post.tx, post.ty))
        end
    end
end

local function cover_point(g, gun, id, now)
    local t = ai.unit(id)
    if not t or not t.armed or not t.type:find("^b_guard_tower_") or t.player == ai.me()
            or (g.target ~= 0 and g.target ~= t.player) or t.range + 50 >= gun.range
            or not near(gun.x, gun.y, t.x, t.y, 15) or not ai.can_hurt(gun.type, t.type) then return end
    local x, y = rally_point(gun.x, gun.y, t)
    if x >= 0 and y >= 0 and ai.reach(gun.x, gun.y, x, y) then
        return {x=x, y=y, tx=t.x, ty=t.y, until_ms=now+8000}
    end
end

-- Each firing tower has its own rally point and eight-second clock.
-- A second hit can change an escort's destination, never its teammates'.
local function shelter(g, recs, view)
    local h, hits, now = g.shelter, view.guard_hits, view.time
    if h and (not same_goal(g, h) or now >= h.until_ms) then
        g.shelter, h = nil, nil
    end
    if not h and not hits then return end
    local gun
    for _, u in ipairs(recs) do
        if weapon[u.type] and not G.committed[u.id] and (not gun or u.range > gun.range) then gun = u end
    end
    if not gun then g.shelter = nil; return end
    if h and h.gun ~= gun.id then g.shelter, h = nil, nil end
    if h and not h.posts then
        -- Resume a withdrawal from the older single-tower state.
        h.posts = {[h.id]={x=h.x, y=h.y, until_ms=h.until_ms}}
        for _, id in ipairs(ai.keys(h.waiting)) do h.waiting[id] = h.id end
    end
    if h then
        for _, id in ipairs(ai.keys(h.posts)) do
            if now >= h.posts[id].until_ms then
                h.posts[id] = nil
                for _, uid in ipairs(ai.keys(h.waiting)) do
                    if h.waiting[uid] == id then h.waiting[uid] = nil end
                end
            end
        end
    end
    local recent = {}
    if hits then
        for _, u in ipairs(recs) do
            local id = hits[u.id]
            if id and not G.committed[u.id] and not weapon[u.type] and (u.attack or 0) > 0 then
                local post = recent[id] and h.posts[id] or cover_point(g, gun, id, now)
                if post then
                    h = h or {gx=g.x, gy=g.y, task=g.task, gun=gun.id, posts={}, waiting={}}
                    g.shelter, h.until_ms, h.posts[id] = h, post.until_ms, post
                    h.waiting[u.id], recent[id] = id, u
                end
            end
        end
    end
    if not h then return end
    for _, id in ipairs(ai.keys(h.posts)) do
        shelter_move(g, recs, h, gun, id, h.posts[id], recent[id])
    end
end

-- The group fight usually keeps an existing attack until the target
-- dies. A defender can arrive while a formation works on a building.
-- Return fire within reach without breaking a siege or chasing a scout.
local function answer_defenders(g, recs, cands)
    if not g.aims or not cands[1] or cands[1].kind ~= "soldier" then return end
    local sites, threats, blast = {}, {}, false
    for _, c in ipairs(cands) do
        if c.kind == "building" or c.kind == "wall" then sites[c.u.id] = true end
        if c.kind == "soldier" and (c.u.attack or 0) > 0 then
            threats[#threats+1] = c
            if c.u.type == "mech_furies" then blast = true end
        end
    end
    if not blast and (not next(sites) or not next(g.aims)) then return end
    local n, priority = 0, 0
    for _, u in ipairs(recs) do
        local aim, range = g.aims[u.id], (u.range or 0)//100
        local site = sites[aim]
        if (site or blast and range >= 4) and not weapon[u.type] and not G.committed[u.id] then
            local best, score
            for _, c in ipairs(threats) do
                local v = c.u
                -- A Furies drops a bomb with a two-tile radius on death.
                -- Let ranged weapons intercept it outside the formation.
                local danger = v.type == "mech_furies" and range >= 4
                local reach = danger and range+1 or math.max(2, range)
                local dd = d2(u.x, u.y, v.x, v.y)
                if (site or danger) and dd <= reach*reach and ai.can_hurt(u.type, v.type) then
                    -- Prefer a favorable damage multiplier among nearby targets.
                    local value = danger and 10000-dd or ai.damage(u.type, v.type)*2 - dd
                    if not best or score < value then best, score = c, value end
                end
            end
            if best and best.u.id ~= aim then
                cands.shots = cands.shots or {}
                cands.shots[u.id], n = best, n+1
                if best.u.type == "mech_furies" then priority = priority+1 end
            end
        end
    end
    if n > 0 then
        print(string.format("classic_lua attack.turn id=%d n=%d enemy=%d furies=%d", g.id, n, #threats, priority))
    end
end

-- A separate attack with the same approach can see the same
-- target before or after its battery receives this step's orders.
function M.escort(g, recs, mem, cands, view)
    if not offensive(g) then return end
    crossing_screen(g, recs)
    shelter(g, recs, view)
    -- If the battery handed back a close fight, use the whole
    -- escort. A separate rescue would split the response.
    if not g.line then rescue(g, recs, view) end
    if g.task == "raid" then return end
    answer_defenders(g, recs, cands)
    local now, towers = view.time, nil
    for _, c in ipairs(cands) do
        if c.kind == "soldier" or c.kind == "ship" then return end
        if c.kind == "tower" then
            towers = towers or {}
            towers[c.u.id] = c.u
        end
    end
    local wait = g.wait_gun
    if wait and (now-wait.at > 300000 or not same_goal(g, wait)) then g.wait_gun, wait = nil, nil end
    if wait and not towers then
        local other = mem.groups[wait.group]
        local h = other and other.opening
        if h and not wait.crossed and h.at >= wait.at and now-h.at < 5000 then
            local dx, dy, ax, ay = g.x-g.cx, g.y-g.cy, h.x-g.cx, h.y-g.cy
            local dot, len = ax*dx+ay*dy, dx*dx+dy*dy
            if near(g.cx, g.cy, h.x, h.y, 15) and dot >= 0 and dot < len and (ax*dy-ay*dx)^2 <= 36*len then
                passage(g, h.x, h.y, now)
                wait.crossed, wait.at = true, now
                print(string.format("classic_lua fort.follow group=%d battery=%d at=%d,%d", g.id, other.id, h.x, h.y))
                return "hold"
            end
        end
    end
    local linked = wait and now-wait.at <= (wait.crossed and 20000 or 5000)
    if towers or linked then
        for _, other in ipairs(G.all(mem)) do
            local line = other.line
            local paired = linked and wait.group == other.id
            if other ~= g and line and line.firing and now-line.firing <= 2200 and now-line.last <= 14000
                    and same_goal(other, line) then
                local t = (towers and towers[line.id]) or (paired and ai.unit(line.id))
                if not t and paired and now-wait.at <= 1800 then return "hold" end
                local gun = t and ai.unit(line.gun)
                if gun and gun.player == ai.me() and not gun.inside and not G.committed[gun.id]
                        and near(t.x, t.y, gun.x, gun.y, gun.range//100 + 5)
                        and near(g.cx, g.cy, gun.x, gun.y, 14) and ai.reach(g.cx, g.cy, line.hx, line.hy)
                        and screen(line, recs, t) then
                    if not paired or wait.target ~= t.id then
                        print(string.format("classic_lua fort.wait group=%d task=%s battery=%d gun=%d target=%d at=%d,%d",
                            g.id, g.task, other.id, gun.id, t.id, line.hx, line.hy))
                    end
                    g.wait_gun = {group=other.id, at=now, target=t.id, gx=g.x, gy=g.y, task=g.task}
                    g.aims = {}
                    if g.opening then g.advance_until = now + 32000 end
                    return "hold"
                end
            end
        end
    end
    if not towers then return crossing(g, now) end
end

-- During an island deathmatch only the troops already on the far
-- shore need the battery formation. Leave the home defense alone.
M.ashore = {
    battery = function(g, ...)
        if g.landing then return M.battery(g, ...) end
    end,
    escort = function(g, ...)
        if g.landing then return M.escort(g, ...) end
    end,
}

return M
