-- Naval fire support for an army waiting to cross. The coast planner
-- tried other beaches first. Keep every passenger ashore until the
-- approach is safe. Only strategy can buy extra hulls or upgrades.
local G = require("lib.groups")
local N = require("lib.navy")
local Coast = require("classic_lua.coast")
local M = {}

local function distance2(a, b)
    local dx, dy = a.x - b.x, a.y - b.y
    return dx*dx + dy*dy
end

-- Hundredths of a hit point per second, before armor and misses.
local function rate(u, cls, target)
    if not cls or (cls.reload or 0) <= 0 then return 0 end
    return (u.attack or cls.attack or 0) * ai.damage(u.type, target) * 1000 // cls.reload
end

-- A little under three minutes of fire after assembly and travel.
-- Ships in tower range only get their estimated survival time,
-- with some allowance for the tower splitting fire.
local function contribution(u, gun, tower, target)
    local cls = ai.class(u.type)
    if not cls or cls.domain ~= "sea" or cls.is_transport or (cls.speed or 0) <= 0 then return 0 end
    local tile = ai.tile(u.x, u.y)
    if not tile or tile.sea ~= gun.sea then return 0 end
    local reach = target and target.range or (tower.base_range or tower.range or 0) + 100
    local seconds = 175
    if (u.range or 0) < reach + 200 then
        local incoming = rate(target or gun, tower, u.type)
        if incoming > 0 then seconds = math.min(seconds, 150 * u.hp // incoming) end
    end
    return rate(u, cls, gun.type) * seconds
end

local function select_ships(a, gun)
    local target, tower = ai.unit(gun.id), ai.class(gun.type)
    if not tower then return end
    local health = target and target.hp or tower.hp
    if not health or health <= 0 then return end
    local hulls, offered = {}, {}
    local function offer(id)
        if offered[id] then return end
        offered[id] = true
        local u = ai.unit(id)
        if not u or u.player ~= ai.me() or u.inside or u.hp <= 0 then return end
        local damage = contribution(u, gun, tower, target)
        if damage > 0 then
            hulls[#hulls+1] = {id=id, value=damage, dist=distance2(u, gun)}
        end
    end
    for _, id in ipairs(ai.units{category="ship", held="engine"}) do offer(id) end
    for _, fleet in ipairs(G.all(a)) do
        if fleet.role == "fleet" or (fleet.role == "army" and fleet.sea and not fleet.wonder_id
                and not fleet.wonder_defend and not fleet.crossing and not fleet.cover_landing
                and fleet.mission ~= 3) then
            for _, id in ipairs(fleet.units) do offer(id) end
        end
    end
    table.sort(hulls, function(l, r)
        if l.value ~= r.value then return l.value > r.value end
        if l.dist ~= r.dist then return l.dist < r.dist end
        return l.id < r.id
    end)
    -- Try to bring twice the needed damage. Never launch when even
    -- the undisturbed estimate barely covers the target's health.
    local total, ids = 0, {}
    for i = 1, math.min(6, #hulls) do
        ids[i] = hulls[i].id
        total = total + hulls[i].value
        if total >= health * 200 then break end
    end
    if total >= health * 116 then return ids end
end

-- Rally outside tower range. Most of the group must actually
-- arrive. A timeout alone is never permission to sail in piecemeal.
local function gather(wing, gun, now)
    if wing.committed then return true end
    if not wing.meet then
        local first = ai.unit(wing.units[1])
        if not first then return false end
        local radius = (ai.class(gun.type).range or 0) // 100 + 7
        wing.sx, wing.sy = Coast.station(first, gun, radius, radius)
        if not wing.sx then
            -- The scout may have seen only the shore. Assemble where
            -- the lead vessel is, without consulting unseen terrain.
            wing.sx, wing.sy = first.x, first.y
        end
        wing.meet = now
    end
    local n, moves, remaining = 0, {}, 0
    local station = {x=wing.sx, y=wing.sy}
    for _, id in ipairs(wing.units) do
        local u = ai.unit(id)
        local dist = u and distance2(u, station)
        if u and dist <= 25 then
            n = n + 1
        elseif u then
            -- This value persists in Lua memory, which only accepts integers.
            remaining = remaining + dist
            if wing.meet == now or u.action ~= "move" then moves[#moves+1] = id end
        end
    end
    local elapsed = now - wing.meet
    if not wing.distance or remaining < wing.distance then
        wing.distance, wing.closing = remaining, now
    end
    if n == #wing.units or n*4 >= 3*#wing.units and elapsed >= 60000
            or n >= 2 and n*3 >= 2*#wing.units and elapsed >= 100000 then
        wing.committed = true
        print(string.format("classic_lua coast.ready id=%d n=%d total=%d ms=%d",
            wing.objective, n, #wing.units, elapsed))
        return true
    end
    if elapsed >= 100000 and now - wing.closing >= 35000 then
        print(string.format("classic_lua coast.stall id=%d n=%d total=%d ms=%d", wing.objective, n, #wing.units, elapsed))
        return false
    end
    if #moves > 0 and ai.move(moves, wing.sx, wing.sy, {forced=true, formation=true}) ~= "ok" then
        return false
    end
    -- Still assembling.
end

-- The last attacker can stay recorded for a long time. Only
-- a fresh HP loss to this tower warrants moving a gun. Pull
-- the threatened ship to the next firing position while others
-- stay on target. Finish a nearly destroyed tower together.
local function withdraw(wing, gun, now)
    local tower, away = ai.unit(gun.id), {}
    if not tower or tower.hp*5 < tower.hp_max or #wing.units < 2 then return away end
    wing.health, wing.rest = wing.health or {}, wing.rest or {}
    for _, id in ipairs(wing.units) do
        local u = ai.unit(id)
        if u and u.player == ai.me() then
            local hit = u.hp < (wing.health[id] or u.hp)
            wing.health[id] = u.hp
            if (wing.rest[id] or 0) > now then
                away[id] = true
            elseif hit and u.attacker == gun.id and u.hp*2 <= u.hp_max and u.range >= tower.range + 100 then
                local radius = (tower.range + 99)//100 + 2
                local x, y = Coast.station(u, gun, radius, radius)
                if x and (x-gun.x)^2 + (y-gun.y)^2 > distance2(u, gun)
                        and ai.move({id}, x, y, {forced=true}) == "ok" then
                    wing.rest[id], away[id] = now + 6000, true
                    print(string.format("classic_lua coast.pull id=%d ship=%d from=%d,%d at=%d,%d",
                        wing.objective, id, u.x, u.y, x, y))
                end
            end
        end
    end
    return away
end

-- Interrupt one actual repair on our current target. Prefer a ship
-- already shooting that worker, then the quickest kill. Never order a
-- chase towards the tower or peel the last ship away from it.
local function interrupt(wing, gun, away)
    local t = ai.unit(gun.id)
    if not t or t.hp <= 0 or t.hp >= t.hp_max or #wing.units < 2 then return end
    if next(away) then
        local firing = 0
        for _, ship in ipairs(wing.units) do
            if not away[ship] then firing = firing + 1 end
        end
        if firing < 2 then return end
    end
    local worker, best, value
    for _, id in ipairs(ai.seen{enemy=true, category="citizen", near={gun.x,gun.y,4}}) do
        local v = ai.unit(id)
        if v and v.action == "repair" and v.target == gun.id then
            for _, ship in ipairs(wing.units) do
                local u = ai.unit(ship)
                if u and not away[ship] and not u.inside and u.player == ai.me() and ai.can_hurt(u.type, v.type)
                        and distance2(u, v)*10000 <= (u.range or 0)^2 then
                    if u.target == id then
                        if wing.cover ~= ship then
                            print(string.format("classic_lua coast.keep id=%d gun=%d ship=%d citizen=%d",
                                wing.objective, gun.id, ship, id))
                        end
                        return ship
                    end
                    local score = rate(u, ai.class(u.type), v.type)*100 // math.max(1, v.hp)
                    if not value or score > value then worker, best, value = v, u, score end
                end
            end
        end
    end
    if best and ai.attack({best.id}, worker.id) == "ok" then
        print(string.format("classic_lua coast.crew id=%d gun=%d ship=%d citizen=%d hp=%d",
            wing.objective, gun.id, best.id, worker.id, t.hp))
        return best.id
    end
end

-- Attacking a remembered building is a legal order. A tower
-- upgrade under fog can retire its ID. In that case sail to the
-- last sighting and let the coast planner identify the new tower.
local function orders(wing, gun, L)
    local away = withdraw(wing, gun, ai.time())
    local tasked = interrupt(wing, gun, away)
    local ready, active = {}, false
    local visible = ai.unit(gun.id)
    local scout = wing.gun == gun.id and wing.scout and not visible
    for _, id in ipairs(wing.units) do
        local u = ai.unit(id)
        if u and u.player == ai.me() and not u.inside and ai.can_hurt(u.type, gun.type) then
            active = true
            local following = wing.gun == gun.id and u.action == "move" and wing.cover ~= id
            if not away[id] and id ~= tasked and not following and u.target ~= gun.id then
                ready[#ready+1] = id
            end
        end
    end
    wing.cover = tasked
    if #ready == 0 then return active end
    local code
    if not scout then
        code = ai.attack(ready, gun.id)
        if code == "refused" and not visible then
            local tile = ai.tile(gun.x, gun.y)
            scout = tile and not tile.visible
        end
    end
    if scout then
        -- Surface ships can only approach from connected water.
        local x, y = ai.shore(gun.x, gun.y, {sea=gun.sea, max=10})
        local sx, sy
        if x then sx, sy = N.water_by(x, y, gun.sea) end
        if not sx then sx, sy = L.water_x, L.water_y end
        if not sx then return false end
        code = ai.move(ready, sx, sy, {forced=true, formation=true})
    end
    if wing.gun ~= gun.id or wing.scout ~= scout or code ~= "ok" then
        print(string.format("classic_lua coast.volley id=%d gun=%d n=%d scout=%d code=%s",
            wing.objective, gun.id, #ready, scout and 1 or 0, code))
    end
    if code ~= "ok" then
        -- The latest shot can destroy the target between a coast
        -- sighting and the next attack. Recheck the beach once before
        -- giving up. Never treat a refused order as a clear route.
        if code == "refused" and not scout and wing.gun == gun.id and wing.recheck ~= gun.id then
            wing.recheck = gun.id
            print(string.format("classic_lua coast.verify id=%d gun=%d hp=%d", wing.objective, gun.id, visible and visible.hp or -1))
            return true
        end
        return false
    end
    wing.recheck = nil
    wing.gun, wing.scout = gun.id, scout
    return true
end

-- A ship or troop shortage still has the ordinary crossing deadline.
-- Allow a battery a fresh interval once, then extend it only while
-- the observed health of a defended target is reaching new lows.
function M.deadline(c, wait)
    if not c.shelling then return c.t + wait end
    local start = c.shelling
    local extra = c.progress and c.progress + 60000 or 0
    return math.min(start + 2*wait, math.max(start + wait, extra))
end

local function progress(c, gun, now, id)
    c.shelling = c.shelling or now
    local u = ai.unit(gun.id)
    if not u then return end
    if c.target ~= u.id then
        c.target, c.low = u.id, u.hp
    elseif u.hp < c.low then
        c.progress, c.low = now, u.hp
    end
    if now >= (c.next_report or 0) then
        print(string.format("classic_lua coast.seen id=%d gun=%d hp=%d", id, u.id, u.hp))
        c.next_report = now + 30000
    end
end

-- One landing at a time. An existing assignment keeps its guns
-- until that column can board, gives up or loses the fleet.
function M.bombard(view, memory, g, L)
    local a, gun = memory.army, L.blocker
    if not a or not gun or not gun.sea or g.mission == 3 then return end
    local wing = G.get(a, a.shore_guns)
    if wing and (wing.objective ~= g.id or wing.water ~= gun.sea) then return end
    if not wing then
        if a.shore_guns then return end
        local ids = select_ships(a, gun)
        if not ids then return end
        wing = G.create(a, {role="shore_guns", task="attack", manual=true})
        -- Skip the automatic move to a member of a forming group.
        -- This squad has its own offshore assembly point.
        wing.state, wing.objective, wing.water = "escort", g.id, gun.sea
        a.shore_guns = wing.id
        G.add(a, wing, ids)
        print(string.format("classic_lua coast.fire id=%d gun=%d at=%d,%d site=%d,%d n=%d ids=%s",
            g.id, gun.id, gun.x, gun.y, L.site_x, L.site_y, #ids, table.concat(ids, ",")))
    end
    if #wing.units == 0 then return end
    progress(g.crossing, gun, view.time, g.id)
    local assembled = gather(wing, gun, view.time)
    if assembled == nil then return true end
    return assembled and orders(wing, gun, L)
end

function M.release(memory)
    local a = memory.army
    if not a or not a.shore_guns then return end
    local wing = G.get(a, a.shore_guns)
    local owner = wing and G.get(a, wing.objective)
    local c = owner and owner.crossing
    if c and not c.home and not c.L and not c.flight and (c.fire or c.approach and c.approach.blocker) then
        return
    end
    if wing then G.disband(a, wing) end
    a.shore_guns = nil
end

return M
