-- One dispatch decision for Classic's workers and forces. Only expiry
-- times, objectives and positions survive a save. Unit observations and
-- route decisions belong to the current step, including after a reload.
local R = require("classic_lua.resource")
local ERA = require("lib.era")
local D = {}
local d2 = R.d2
local CORE, FRONT = 16, 25
-- Search for unescorted mining jobs out to the same distance.
D.MINE_RADIUS = 40
local ALERT_MS = 24000

-- Reports live for exactly one player step. They may contain live
-- unit records. Never put them in memory, which is saved and reloaded.
function D.needs(view)
    if not view.needs then view.needs = {} end
    return view.needs
end

-- Cargo alone cannot tell us whether a ship is free. A new crossing
-- has already chosen its hulls before the first passenger gets aboard.
-- Consult the live voyages, including changes earlier in this step.
function D.free_transports(memory)
    local used = {}
    local function reserve(plan)
        if not plan then return end
        for _, id in ipairs(plan.ships) do
            local u = ai.unit(id)
            used[u and u.id or id] = true
        end
    end
    local trip = memory.ferry and memory.ferry.trip
    local raid = memory.sea and memory.sea.raid
    reserve(trip and trip.L)
    if memory.ferry and memory.ferry.returning then
        for _, plan in ipairs(memory.ferry.returning) do reserve(plan) end
    end
    -- Once the raiders are ashore they book a new ride for the return.
    if raid and raid.phase ~= "raid" then reserve(raid.L) end
    for _, g in pairs(memory.army and memory.army.groups or {}) do
        reserve(g.crossing and g.crossing.L)
    end
    local free = {}
    for _, ship in ipairs(require("lib.navy").transports("sea")) do
        if ship.cargo == 0 and not used[ship.id] then free[#free+1] = ship end
    end
    return free
end

local function home(memory, x, y, radius)
    local tx = memory.town_x
    return tx and tx >= 0 and d2(tx, memory.town_y, x, y) <= radius * radius
end

function D.in_core(memory, x, y)
    return home(memory, x, y, CORE)
end

local function contacts()
    local ids = ai.seen{enemy=true, armed=true}
    local out = {}
    if #ids == 0 then return out end
    local u = ai.get(ids, {"x","y","category","range","inside"})
    for i = 1, #ids do
        local k = u.category[i]
        if u.x[i] and not u.inside[i] and (k == "soldier" or k == "hero" or k == "siege"
                or k == "ship" or k == "building") then
            local reach = math.max(4, (u.range[i] or 0) // 100 + 2)
            out[#out+1] = {id=ids[i], x=u.x[i], y=u.y[i], r2=reach*reach, land=k=="soldier" or k=="hero" or k=="siege"}
        end
    end
    return out
end

local function enemies()
    return R.memo("dispatch_enemies", contacts)
end

local function report(memory, key, why, x, y)
    local state = memory.dispatch
    local logs = state.logs
    if state.time < (logs[key] or 0) then return end
    logs[key] = state.time + 15000
    print(string.format("classic_lua dispatch.hold task=%s why=%s at=%d,%d", key, why, x or -1, y or -1))
end

-- Record a strike on the town, not every skirmish the army starts on
-- the far side of the map. A civilian lost to a first strike can already
-- be gone, so use the death position if available.
local function strike(memory, e)
    local death = e.kind == "died" and e.killer and (e.type == "citizen" or e.type == "female_citizen")
    if not death and (e.kind ~= "attacked" or (e.damage or 0) <= 0 or not e.attacker) then return end
    local v = death and e or R.unit(e.unit)
    if not v or not v.x or not home(memory, v.x, v.y, FRONT) then return end
    local a = R.unit(death and e.killer or e.attacker)
    if not a or not a.player or a.player <= 0 or a.player == memory.me or (memory.allies or {})[a.player] then return end
    if death or v.category == "citizen" or v.category == "building" or
            (home(memory, v.x, v.y, CORE) and a.category ~= "building") then
        local attacker
        if death or v.category == "citizen" then attacker = death and e.killer or e.attacker end
        return v.x, v.y, attacker
    end
end

function D.observe(view, memory, events)
    local s = memory.dispatch or {logs={}}
    memory.dispatch = s
    s.time = view.time
    local x, y, why, attacker
    for _, e in ipairs(events) do
        x, y, attacker = strike(memory, e)
        if x then why = "hit" break end
    end
    if not x then
        local n = 0
        for _, u in ipairs(enemies()) do
            if u.land and home(memory, u.x, u.y, CORE) then
                n = n + 1
                if n >= 2 then x, y, why = u.x, u.y, "incursion" break end
            end
        end
    end
    local was = s.alert
    if x then
        s.x, s.y, s.alert = x, y, view.time + ALERT_MS
        s.worker_attacker = attacker
    elseif s.alert and view.time >= s.alert then
        s.x, s.y, s.alert = nil, nil, nil
        s.worker_attacker, s.responder = nil, nil
    end
    if s.alert and not was then
        print(string.format("classic_lua dispatch.defend why=%s at=%d,%d", why, x, y))
    elseif was and not s.alert then
        print("classic_lua dispatch.clear")
    end
end

function D.home_under_attack(memory)
    local s = memory.dispatch
    return s ~= nil and s.alert ~= nil and s.time < s.alert
end

-- Wait on the home side of an existing tower after local jobs run
-- out. Leave workers in cover alone. Never pull an active crew.
function D.cover_idle(view, memory, worker)
    local tx, ty = memory.town_x, memory.town_y
    if not tx or tx < 0 or not memory.dispatch or worker.action ~= "idle"
            or worker.category ~= "citizen" or worker.inside or D.in_core(memory, worker.x, worker.y) then return end
    local class = require("classic_lua.tune").guard(view)
    if not class then return end
    local best, nearest
    for _, id in ipairs(R.of_type(class)) do
        local u = R.unit(id)
        if u and u.built and (u.attack or 0) > 0 and (u.range or 0) >= 300 then
            local distance = d2(worker.x, worker.y, u.x, u.y)
            if distance * 10000 <= u.range^2 then return end
            if distance <= 16^2 and (not nearest or distance < nearest)
                    and 2 * u.hp >= u.hp_max and not R.danger_at(memory, u.x, u.y)
                    and d2(tx, ty, u.x, u.y) < d2(tx, ty, worker.x, worker.y) then
                nearest, best = distance, u
            end
        end
    end
    if not best then return end
    local function side(delta)
        return math.max(-2, math.min(2, delta))
    end
    local x, y = best.x + side(tx - best.x), best.y + side(ty - best.y)
    local tile = ai.tile(x, y)
    if not tile or (tile.continent or 0) <= 0 or R.danger_at(memory, x, y)
            or not ai.reach(worker.x, worker.y, x, y)
            or not R.travel_clear(memory, worker, {x=x,y=y}, "cover", true) then return end
    local code, _, count = ai.move({worker.id}, x, y)
    if code ~= "ok" or count ~= 1 then return end
    R.touch(worker.id)
    print(string.format("classic_lua dispatch.cover id=%d tower=%d from=%d,%d to=%d,%d",
        worker.id, best.id, worker.x, worker.y, x, y))
    return true
end

-- A land worker can explore when no job is available. A dog has its
-- own orders. Only count trips that started away from a fight.
local SCOUT_TRIP, LOSS_WINDOW, SCOUT_PAUSE = 300000, 90000, 600000

function D.explore_idle(view, memory, worker)
    if D.home_under_attack(memory) then return end
    -- A spare worker on an outlying island is the next miner,
    -- builder or repairer. Leave scouting that coast to the fleet.
    local t = memory.t
    if t and t.island and not t.deathmatch and not t.planets then
        local tx, ty = R.town(view)
        if tx and not ai.reach(tx, ty, worker.x, worker.y) then
            if view.time % 60000 < 10000 and not view.shore_idle then
                view.shore_idle = true
                print(string.format("classic_lua outpost.idle worker=%d at=%d,%d",
                    worker.id, worker.x, worker.y))
            end
            return
        end
    end
    local s = memory.dispatch
    local watch = s and view.era >= ERA.copper and require("classic_lua.units").hire_for_jobs(memory)
    if watch and view.time < (s.scout_after or 0) then return end
    local code = ai.explore({worker.id})
    R.touch(worker.id)
    if watch and code == "ok" and not R.danger_at(memory, worker.x, worker.y)
            and not R.enemy_near(worker.x, worker.y) then
        s.scouts = s.scouts or {}
        s.scouts[worker.id] = view.time
    end
end

-- The engine can report a move while an exploration order is running.
-- Check the same worker snapshot the economy uses for assignment.
function D.review_scouts(memory, records, now)
    local s = memory.dispatch
    local scouts = s and s.scouts
    if not scouts then return end
    for id, since in pairs(scouts) do
        local u = records[id]
        if not u or u.inside or now - since >= SCOUT_TRIP
                or (u.action ~= "explore" and u.action ~= "move" and u.action ~= "other") then
            scouts[id] = nil
        end
    end
    if not next(scouts) then s.scouts = nil end
end

function D.end_scout(memory, e, time)
    local s = memory.dispatch
    local since = s and s.scouts and s.scouts[e.unit]
    if not since then return end
    s.scouts[e.unit] = nil
    if e.kind ~= "died" or not e.killer or time - since >= SCOUT_TRIP
            or (e.type ~= "citizen" and e.type ~= "female_citizen") then return end
    if s.scout_loss and time - s.scout_loss <= LOSS_WINDOW then
        if time >= (s.scout_after or 0) then
            print(string.format("classic_lua scout.loss worker=%d since=%d resume=%d",
                e.unit, since, time + SCOUT_PAUSE))
        end
        s.scout_after = time + SCOUT_PAUSE
    end
    s.scout_loss = time
end

function D.offense_ready(memory, task)
    if not D.home_under_attack(memory) then return true end
    report(memory, task, "home", memory.dispatch.x, memory.dispatch.y)
    return false
end

local function soldiers()
    local ids = ai.units{category="soldier"}
    if #ids == 0 then return {} end
    local u = ai.get(ids, {"x","y","inside","hp","hp_max","attack","action"})
    local out = {}
    for i = 1, #ids do
        if u.x[i] and not u.inside[i] and (u.attack[i] or 0) > 0 and 2 * u.hp[i] >= u.hp_max[i] then
            out[#out+1] = {x=u.x[i], y=u.y[i], action=u.action[i]}
        end
    end
    return out
end

local function covering_tower(memory, site)
    local class = require("classic_lua.tune").guard(memory.cp)
    if not class then return end
    for _, id in ipairs(R.of_type(class)) do
        local t = R.unit(id)
        if t and t.built and (t.attack or 0) > 0
                and d2(site.x, site.y, t.x, t.y) * 10000 <= (t.range or 0)^2 then return id end
    end
end

-- Enemy influence spans several regions. A distant unit in the
-- same region need not close a mine covered by a working tower.
-- Keep the ordinary route checks for each prospective worker.
local function protected_mine(memory, site)
    if R.danger_at(memory, site.x, site.y) or R.tower_risk(memory, nil, site, true) then return false end
    local id = covering_tower(memory, site)
    if not id then return false end
    -- At an outpost the town may never sound the alarm. Two riders
    -- outside weapon range can still reach the mine before help.
    local threats = 0
    for _, foe in ipairs(enemies()) do
        local dist = d2(foe.x, foe.y, site.x, site.y)
        if dist <= math.max(10^2, foe.r2) then return false end
        if foe.land and dist <= CORE^2 then threats = threats + 1 end
    end
    if threats >= 2 and (D.home_under_attack(memory) or not home(memory, site.x, site.y, 18)) then
        local defenders = 0
        for _, u in ipairs(R.memo("dispatch_guards", soldiers)) do
            if d2(u.x, u.y, site.x, site.y) <= CORE^2 then defenders = defenders + 1 end
        end
        if threats > defenders then
            local logs, time = memory.dispatch.logs, memory.dispatch.time
            local key = "metal_hold_" .. site.id
            if time >= (logs[key] or 0) then
                logs[key] = time + 30000
                local event = site.kind == "stone" and "quarry.hold" or "metal.hold"
                print(string.format("classic_lua %s patch=%d kind=%s tower=%d own=%d enemy=%d",
                    event, site.id, site.kind, id, defenders, threats))
            end
            return false
        end
    end
    return id
end

local function mine_towers()
    return R.memo("mine_towers", function() return {} end)
end

function D.mining_risk(memory, site)
    if not R.enemy_near(site.x, site.y) then return false end
    local era = memory.cp and memory.cp.era
    if site.kind ~= "gold" and site.kind ~= "iron" and site.kind ~= "stone" then return true end
    local reach = site.kind == "stone" and 18 or D.MINE_RADIUS
    if not memory.dispatch or not memory.spears or not era or era < ERA.copper or era > ERA.industrial
            or not home(memory, site.x, site.y, reach)
            or not require("classic_lua.units").hire_for_jobs(memory) then return true end
    -- Reopen a protected quarry only while we lack the stone for a
    -- replacement tower. Use the player's current discounted price.
    if site.kind == "stone" and not R.memo("short_tower", function()
        local class = require("classic_lua.tune").guard(memory.cp)
        local info = class and ai.class(class)
        local price = info and info.cost and info.cost.stone
        return price and ai.stock().stone < price or false
    end) then return true end
    local checked = mine_towers()
    if checked[site.id] == nil then checked[site.id] = protected_mine(memory, site) end
    return not checked[site.id]
end

-- Record the actual order. A capacity check alone need not send a worker.
function D.miner_sent(worker, site)
    local tower = mine_towers()[site.id]
    if tower then
        local event = site.kind == "stone" and "quarry.resume" or "metal.resume"
        print(string.format("classic_lua %s worker=%d patch=%d kind=%s tower=%d",
            event, worker, site.id, site.kind, tower))
    end
end

function D.guarded(memory, site)
    if covering_tower(memory, site) then return true end
    local cover = 0
    for _, u in ipairs(R.memo("dispatch_guards", soldiers)) do
        -- A raiding party fighting its way through the deposit
        -- will often be gone before the new crew arrives.
        if (u.action == "idle" or u.action == "patrol") and d2(u.x, u.y, site.x, site.y) <= 10^2 then
            cover = cover + 1
            if cover >= 2 then return true end
        end
    end
    return false
end

-- Guard additional distant jobs when a crew already works this mineral.
-- Allow the opening stone supply for towers through Bronze.
function D.mine_ready(memory, site)
    if site.kind ~= "iron" and site.kind ~= "gold" and site.kind ~= "stone" then return true end
    local era = memory.cp and memory.cp.era
    if not memory.dispatch or not memory.spears or not era then return true end
    if site.kind == "stone" and era <= ERA.bronze then return true end
    if not memory.town_x or memory.town_x < 0 or home(memory, site.x, site.y, D.MINE_RADIUS)
            or not require("classic_lua.units").hire_for_jobs(memory) then return true end
    local T = require("classic_lua.tune")
    if #R.state(memory).lists[site.kind] < T.b(memory, "mining_limit") then return true end
    return R.memo("mine_guard_" .. site.id, function()
        if D.guarded(memory, site) then return true end
        report(memory, "mine", "unguarded", site.x, site.y)
        return false
    end)
end

-- Require boots on the ground across a forward line. A soldier in a
-- queue or inside a transport does not protect a builder.
function D.wall_ready(memory, x, y)
    if not memory.dispatch or home(memory, x, y, CORE) then return true end
    if D.home_under_attack(memory) then
        report(memory, "wall", "home", x, y)
        return false
    end
    local cover = 0
    for _, u in ipairs(R.memo("dispatch_guards", soldiers)) do
        if d2(u.x, u.y, x, y) <= 10^2 then
            cover = cover + 1
            if cover >= 2 then return true end
        end
    end
    report(memory, "wall", "unguarded", x, y)
    return false
end

-- Check the approach as well as the destination. Do not trap somebody
-- already in range by prohibiting a move directly away from the shooter.
local function exposed(u, site, guards)
    local dx, dy = site.x - u.x, site.y - u.y
    local len2 = dx*dx + dy*dy
    if len2 == 0 then return end
    for _, foe in ipairs(enemies()) do
        local ox, oy = foe.x - u.x, foe.y - u.y
        local along = ox*dx + oy*dy
        if along > 0 and (not guards or not foe.land) then
            if along >= len2 then
                if d2(foe.x, foe.y, site.x, site.y) <= foe.r2 then return "site" end
            else
                local cross = ox*dy - oy*dx
                if cross * cross <= foe.r2 * len2 then return "approach" end
            end
        end
    end
end

-- Only one nearby crew may leave work in five minutes. Keep the
-- affected trees closed to new assignments while the crew gets clear.
function D.can_recall_cutters(memory)
    local s = memory.dispatch
    return not s.wood_return or s.time - s.wood_return.time >= 300000
end

function D.note_cutter_return(memory, x, y)
    local s = memory.dispatch
    s.wood_return = {x=x, y=y, time=s.time}
end

-- Continue producing at home and at other safe patches during an
-- attack. Do not strip the town to staff a frontier job. A local crew
-- can still work at a remote settlement or repair a standing defence.
function D.worker_ready(memory, worker, site, kind)
    if not memory.dispatch then return true end
    if not worker or not site or not site.x then return false, "missing" end
    if worker.category == "boat" then return true end
    local reason
    local at = memory.dispatch.wood_return
    if at and kind == "gather" and site.kind == "wood"
            and memory.dispatch.time - at.time < 30000 and d2(site.x, site.y, at.x, at.y) <= 10^2 then
        reason = "wood"
    elseif D.home_under_attack(memory) and home(memory, worker.x, worker.y, CORE)
            and not home(memory, site.x, site.y, FRONT) then
        reason = "home"
    else
        reason = exposed(worker, site)
    end
    if reason then
        report(memory, kind, reason, site.x, site.y)
        return false, reason
    end
    return true
end

-- Only motion toward a goal or damage to a target buys more time.
-- Reissuing orders, changing aim and pacing between the same two tiles
-- must not keep the expedition alive indefinitely.
local STALL_MS, REST_MS = 120000, 180000

function D.objective_ready(memory, x, y)
    local s = memory.dispatch
    if not s or not x then return true end
    for _, old in ipairs(s.paused or {}) do
        if old.until_ms > s.time and d2(x, y, old.x, old.y) <= 6^2 then return false end
    end
    return true
end

-- The planner and the unit controller can each select the next
-- objective. Keep the filter transient and out of saved group tables.
function D.objective_filter(memory)
    local s = memory.dispatch
    local last = s and s.paused and s.paused[#s.paused]
    if last and last.until_ms > s.time then
        return function(x, y) return D.objective_ready(memory, x, y) end
    end
end

local function damage(g, watch)
    local targets = {}
    local progress = false
    local function observe(id, hp)
        local before = watch.hp and watch.hp[id]
        if before and hp < before then progress = true end
        targets[id] = math.min(before or hp, hp)
    end
    -- A coordinated battery clears individual aims. Its line records
    -- the lowest observed health of the wall or tower. Merely renewing
    -- an order, or hitting a repaired target back to the same health,
    -- cannot keep a stalled attack alive.
    local line = g.line
    if line and line.firing and line.task == g.task and line.gx == g.x and line.gy == g.y then
        observe(line.id, line.hp)
    end
    for _, id in ipairs(g.units) do
        local target = g.aims and g.aims[id]
        if target and not targets[target] then
            local enemy = R.unit(target)
            if enemy then observe(target, enemy.hp) end
        end
    end
    watch.hp = targets
    return progress
end

-- A gunner can disappear between shots. Stay at the last confirmed
-- work site while the same alarm continues, without pursuing into fog.
function D.covering(memory, g, radius)
    local s = memory.dispatch
    if not s or s.responder ~= g.id or not D.home_under_attack(memory)
            or not g.cx or g.task ~= "defend" or not g.x or g.x < 0
            or home(memory, s.x, s.y, radius) or d2(g.x, g.y, s.x, s.y) > 6^2 then return false end
    for _, foe in ipairs(enemies()) do
        if foe.land then
            if home(memory, foe.x, foe.y, radius) and d2(foe.x, foe.y, g.x, g.y) > radius^2 then
                return false
            end
        elseif d2(foe.x, foe.y, g.x, g.y) <= foe.r2 then return false end
    end
    return not exposed({x=g.cx,y=g.cy}, g, true)
end

-- Send one available patrol before it next picks a task. A group
-- that already covers this shooter can finish its existing order.
function D.relief_group(view, memory, groups, radius)
    local s = memory.dispatch
    if not s or not s.worker_attacker or not D.home_under_attack(memory)
            or (view.era or -1) < ERA.copper or memory.t.deathmatch
            or home(memory, s.x, s.y, radius) then return end
    if s.responder then
        for _, g in ipairs(groups) do
            if g.id == s.responder and #g.units > 0 then return end
        end
        s.responder = nil
    end
    local shooter, count = nil, 0
    for _, foe in ipairs(enemies()) do
        if foe.land then
            if d2(foe.x, foe.y, s.x, s.y) <= radius^2 then
                count = count + 1
                if foe.id == s.worker_attacker then shooter = foe end
            elseif home(memory, foe.x, foe.y, radius) then return end
        end
    end
    if not shooter or home(memory, shooter.x, shooter.y, radius) then return end
    for _, foe in ipairs(enemies()) do
        if not foe.land and (d2(foe.x, foe.y, s.x, s.y) <= foe.r2
                or d2(foe.x, foe.y, shooter.x, shooter.y) <= foe.r2) then return end
    end

    local best, nearest
    for _, g in ipairs(groups) do
        local reserve = g.phase == "wait" and not g.combat and home(memory, g.x, g.y, CORE)
        if g.role == "army" and (reserve or g.phase == "task") and g.task == "defend"
                and g.cx and not g.sea and not g.air and not g.crossing
                and not g.cover_landing and not g.wonder_id and not g.wonder_defend
                and (reserve or g.mission == 1 or (g.mission == 3 and not g.combat and home(memory, g.x, g.y, CORE)))
                and #g.units >= math.max(6, count) then
            local dist = d2(g.cx, g.cy, s.x, s.y)
            if dist <= (reserve and FRONT or CORE)^2 then
                if d2(g.x, g.y, shooter.x, shooter.y) <= (g.radius or 0)^2 then return end
                if (not nearest or dist < nearest) and (g.state == "arrived" or g.state == "moving")
                        and not exposed({x=g.cx, y=g.cy}, s, true)
                        and ai.reach(g.cx, g.cy, s.x, s.y) then
                    best, nearest = g, dist
                end
            end
        end
    end
    if best then
        print(string.format("classic_lua dispatch.relief id=%d n=%d at=%d,%d foe=%d phase=%s",
            best.id, #best.units, s.x, s.y, shooter.id, best.phase))
        s.responder = best.id
        return best, s.x, s.y
    end
end

-- A departing land raid can intercept an attack close by. Do not
-- send it to a stale sighting or into range of a tower or a ship.
function D.response_post(view, memory, g)
    if g.role ~= "raid" or #g.units < 10 or not g.cx or (view.era or -1) < ERA.copper
            or not D.home_under_attack(memory) then return end
    local s = memory.dispatch
    if not s.x or d2(g.cx, g.cy, s.x, s.y) > 16^2 then return end
    local n = 0
    for _, foe in ipairs(enemies()) do
        local dist = d2(foe.x, foe.y, s.x, s.y)
        if not foe.land and dist <= foe.r2 then return end
        if foe.land and dist <= 10^2 then n = n + 1 end
    end
    if n >= 3 and ai.reach(g.cx, g.cy, s.x, s.y) then return s.x, s.y end
end

function D.review(memory, g)
    local s = memory.dispatch
    if not s then return end
    local attack = g.task == "raid" or g.task == "attack" or g.task == "push"
    local march = g.task == "defend" and g.state == "moving" and g.mission ~= 3
    if (not attack and not march) or not g.cx or not g.x or g.x < 0 or g.crossing or g.sea or g.air
            or #g.units == 0 or home(memory, g.x, g.y, CORE) then
        g.progress = nil
        return
    end
    -- An army already fighting abroad can finish its engagement.
    -- Intercept departing columns while they can still defend the town.
    if attack and D.home_under_attack(memory) and home(memory, g.cx, g.cy, FRONT)
            and g.state ~= "fighting" then
        g.progress = nil
        return "home"
    end
    local w = g.progress
    if not w or w.task ~= g.task or d2(w.x, w.y, g.x, g.y) > 6^2 then
        w = {x=g.x, y=g.y, task=g.task, since=s.time}
        g.progress = w
    end
    if s.time < (w.next_check or 0) then return end
    w.next_check = s.time + 5000
    local left = math.max(math.abs(g.cx - w.x), math.abs(g.cy - w.y))
    if not w.best or left <= w.best - 2 then
        w.best, w.since = left, s.time
    end
    if attack then
        if damage(g, w) then w.since = s.time end
        -- A final shot can remove the line between observations. A
        -- newly opened breach counts once, even if it stays visible.
        local gap = g.opening
        if gap and gap.at and gap.task == g.task and gap.gx == g.x and gap.gy == g.y
                and gap.at > w.since and gap.at <= s.time then
            w.since = gap.at
        end
    end
    if s.time < w.since + STALL_MS then return end
    if attack then
        local paused = s.paused or {}
        if #paused >= 8 then table.remove(paused, 1) end
        paused[#paused+1] = {x=w.x, y=w.y, until_ms=s.time + REST_MS}
        s.paused = paused
    end
    g.progress = nil
    return "stalled"
end

-- Once construction starts, a second order can strand the paid
-- foundation. Give all construction and promotion crews a shared
-- record for the rest of this decision, including partial receipts.
local function assignments()
    return R.memo("crew_orders", function() return {} end)
end

-- An order to finish the same foundation keeps the job.
function D.can_join(id, kind, target)
    local first = assignments()[id]
    if not first then return true end
    return target ~= nil and first.target == target and
        (first.kind == kind or first.kind == "build" and kind == "repair")
end

function D.crew_free(ids, kind, target)
    for _, id in ipairs(ids) do
        if not D.can_join(id, kind, target) then
            local first = assignments()[id]
            print(string.format("classic_lua crew.keep worker=%d first=%s other=%s", id, first.kind, kind))
            return false
        end
    end
    return true
end

function D.claim_crew(ids, kind, target)
    local crews = assignments()
    local order = {kind=kind, target=target}
    for _, id in ipairs(ids) do crews[id] = order end
end

return D
