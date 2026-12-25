-- The classic's answer to a hit on a citizen (EEComputerPlayer::DamageTaken -> EECPRMNoteDanger, EECPRMMilitia,
-- EECPRMFleeRaids in EECPResourceManager.cpp) in the micro step: the personality's militia (military.militia, with
-- militia_towers) or, against a human's raid, the danger zone the gatherers leave; the zones' flight every step.
-- The engine's own reflexes skip the units a script holds (all of this seat's citizens), so the port runs them.
-- require("classic_lua.militia").
local ERA = require("lib.era")
local R = require("classic_lua.resource")

local M = {}

local MILITIA_RANGE, MILITIA_TOWER_RANGE, DEFEND_RANGE = 10, 12, 30
-- Give citizens room to finish a local fight, but no long pursuit.
local PURSUIT_RANGE = 15
local ODDS_K = 1500
local MILITIA_MS = 4000
-- Give evacuees two full decision intervals to withdraw. In the third,
-- only recall them if the defenders have a decisive advantage.
local HOLD_MS, RECALL_MS, RECALL_K = 2 * MILITIA_MS, 3 * MILITIA_MS, 2250
local FLEE_RANGE, DANGER_RANGE, HOME_RANGE, MAX_RAIDERS, DEFENDERS = 8, 10, 12, 2, 4
local LARGE_GROUP, LOCAL_FLEE_RANGE, MAX_RANGE_CHECKS = 20, 4, 12000
local NAVAL_RANGE = 12   -- kNavalFleeRange

local function near(u, x, y, r)
    return R.d2(u.x, u.y, x, y) <= r * r
end

-- the soldiers of a list of seen ids: hit points and attack summed
local function soldiers_of(ids)
    local out, hp, at = {}, 0, 0
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        if u ~= nil and (u.attack or 0) > 0 and (u.hp or 0) > 0 and u.category ~= "citizen" and u.category ~= "building"
            and u.category ~= "boat" then
            out[#out + 1] = u
            hp, at = hp + u.hp, at + u.attack
        end
    end
    return out, hp, at
end

local function retreat(memory, ids, x, y, time, source, notice)
    local rm = R.state(memory)
    local gold, iron = 0, 0
    if memory.cp and memory.cp.era == ERA.copper then
        gold, iron = #rm.lists.gold, #rm.lists.iron
    end
    R.add_idle_batch(rm, ids)
    local mi = memory.militia or {}
    memory.militia = mi
    mi.retreat = mi.retreat or {}
    for _, id in ipairs(ids) do
        mi.retreat[id] = time
    end
    ai.move(ids, x, y, {forced = true})
    -- Keep the withdrawal reason next to the move receipt in the game log.
    if notice then print(notice) end
    -- Losing the last assigned miner can release the Bronze reserve before
    -- the next job assignment, even when the workers all survive.
    if (gold > 0 and #rm.lists.gold == 0) or (iron > 0 and #rm.lists.iron == 0) then
        print(string.format("classic_lua reserve.empty source=%s gold=%d/%d iron=%d/%d pending=%d",
            source, gold, #rm.lists.gold, iron, #rm.lists.iron, memory.civ and memory.civ.advancing and 1 or 0))
    end
end

-- The economy still avoids new jobs within ten tiles. A smaller recall
-- radius lets nearby workers continue jobs outside the immediate fight.
local function add_zone(memory, x, y, time, source, local_only, ship)
    local rm = R.state(memory)
    rm.danger = rm.danger or {}
    local zone = {x = x, y = y, t = time,
        flee_radius2 = local_only and LOCAL_FLEE_RANGE * LOCAL_FLEE_RANGE or nil}
    -- A boat can be attacked from well offshore. For a wider recall,
    -- keep the firing position and allow two tiles beyond weapon range.
    if ship and not local_only and (ship.range or 0) > 0 then
        local reach = ship.range + 200
        zone.sx, zone.sy, zone.reach2 = ship.x, ship.y, reach * reach
    end
    rm.danger[#rm.danger + 1] = zone
    -- A naval hit or an empty retreat can still exclude new jobs.
    print(string.format("classic_lua militia.zone at=%d,%d source=%s flee=%d",
        x, y, source, local_only and LOCAL_FLEE_RANGE or FLEE_RANGE))
end

local function remote_raid(memory, victim)
    return memory.cp and memory.cp.era >= ERA.copper and memory.town_x and memory.town_x >= 0
        and not near(victim, memory.town_x, memory.town_y, 2 * HOME_RANGE)
end

-- A nearby tower can be the centre of the raid itself. Don't send
-- workers into the fighting or draw them out to an isolated outpost.
local function shelter(memory, tower, victim, raiders)
    if not tower or near(tower, victim.x, victim.y, 3) or remote_raid(memory, tower) then return false end
    if memory.cp and memory.cp.era >= ERA.copper then
        for _, r in ipairs(raiders) do
            if near(r, tower.x, tower.y, FLEE_RANGE) then return false end
        end
    end
    return true
end

local function nearest_first(list, x, y)
    table.sort(list, function(a, b)
        local da, db = R.d2(a.x, a.y, x, y), R.d2(b.x, b.y, x, y)
        if da ~= db then return da < db end
        return a.id < b.id
    end)
end

-- The workers cannot stand and fight. Give a small, nearby force time
-- to cover their withdrawal even when the whole raid is too strong.
local function cover_retreat(mi, time, soldiers, raiders, x, y)
    if #soldiers == 0 or time < (mi.cover_at or 0) then return end
    mi.cover_at = time + 8000
    local target, best
    for _, r in ipairs(raiders) do
        local d = R.d2(r.x, r.y, x, y)
        if not best or d < best then target, best = r, d end
    end
    nearest_first(soldiers, x, y)
    local ids = {}
    for _, s in ipairs(soldiers) do
        if #ids == DEFENDERS then break end
        if ai.can_hurt(s.type, target.type) and ai.reach(s.x, s.y, target.x, target.y) then
            ids[#ids + 1] = s.id
        end
    end
    if #ids == 0 then return end
    local code, _, n = ai.attack(ids, target.id)
    if code ~= "ok" or (n or 0) == 0 then return end
    mi.fight = mi.fight or {}
    for _, id in ipairs(ids) do mi.fight[id] = math.max(mi.fight[id] or 0, time + 12000) end
    print(string.format("classic_lua militia.screen sent=%d at=%d,%d raiders=%d", n, x, y, #raiders))
end

-- Keep the per-pair test small. A crowded defense can reach
-- thousands of checks in one 300,000-instruction micro step.
local function exposed(x, y, raiders, reach2)
    for i = 1, #raiders do
        local r = raiders[i]
        local dx, dy = x - r.x, y - r.y
        if dx * dx + dy * dy <= reach2[i] then return true end
    end
    return false
end

local function exposed_workers(citizens, victim, raiders)
    -- Range is in hundredths of a tile. Allow two tiles for movement
    -- and unit footprints, with at least three tiles for melee.
    local reach2 = {}
    for i, r in ipairs(raiders) do
        local reach = math.max(3, 2 + (r.range or 0) / 100)
        reach2[i] = reach * reach
    end
    -- Grouped workers can share a tile. Cache both safe and unsafe
    -- results, keeping the victim exception specific to that worker.
    local tiles, pull = {}, {}
    for _, c in ipairs(citizens) do
        local x, y = c.x, c.y
        local column = tiles[x]
        if not column then
            column = {}
            tiles[x] = column
        end
        if column[y] == nil then column[y] = exposed(x, y, raiders, reach2) end
        if c.id == victim.id or column[y] then pull[#pull + 1] = c end
    end
    return pull
end

local function targeted_retreat(memory)
    return memory.cp and memory.cp.era >= ERA.copper and not memory.t.deathmatch
end

-- Compare the average positions of the workers actually going and the
-- attackers. Only change a fallback pointing back into the raid or across
-- water, and only when a clear drop on the workers' side is available.
local function away(workers, raiders, x, y, hx, hy, memory)
    local cx, cy, rx, ry = 0, 0, 0, 0
    for _, c in ipairs(workers) do cx, cy = cx + c.x, cy + c.y end
    for _, r in ipairs(raiders) do rx, ry = rx + r.x, ry + r.y end
    local n = #workers
    local dx, dy = cx * #raiders - rx * n, cy * #raiders - ry * n
    local function ahead(a, b)
        return (a * n - cx) * dx + (b * n - cy) * dy > 0
    end
    if ahead(hx, hy) and ai.reach(x, y, hx, hy) then return hx, hy end
    local best, ax, ay
    for _, d in ipairs(R.drops(false)) do
        local dd = R.d2(x, y, d.x, d.y)
        if d.built and not remote_raid(memory, d) and dd > MILITIA_RANGE * MILITIA_RANGE
            and (best == nil or dd < best)
            and ahead(d.x, d.y) and ai.reach(x, y, d.x, d.y)
            and not R.danger_at(memory, d.x, d.y)
            and #ai.seen{enemy=true, armed=true, near={d.x, d.y, 8}, limit=1} == 0 then
            best, ax, ay = dd, d.x, d.y
        end
    end
    if best then
        print(string.format("classic_lua militia.away n=%d from=%d,%d to=%d,%d", n, hx, hy, ax, ay))
        return ax, ay
    end
    return hx, hy
end

-- EECPRMMilitia: the citizens within 10 tiles and the soldiers within 30 not attacking (and the built towers within
-- 12) fight when their hit points x attack is 1.5 x the raiders' within 10 (the soldiers first, then the nearest
-- citizens as the odds need); else the citizens run to the nearest tower within 30, the town centre, or the drop site
-- farthest from the attack. Once every 4 s. The raiders' strength: every one with the manifest's sees_all
-- (ai.enemy_force), else DEVIATION (fog) the attacker's soldiers seen
local function militia(memory, victim, attacker_player, time)
    local mi = memory.militia or {}
    memory.militia = mi
    if mi.last ~= nil and time - mi.last < MILITIA_MS then
        return
    end
    mi.last = time
    if mi.retreat ~= nil then
        for _, id in ipairs(ai.keys(mi.retreat)) do
            if time - mi.retreat[id] >= RECALL_MS then
                mi.retreat[id] = nil
            end
        end
    end
    local x, y = victim.x, victim.y
    local raiders, rhp, rat = soldiers_of(ai.seen{player = attacker_player, near = {x, y, MILITIA_RANGE}})
    -- (with the manifest's sees_all the odds count every raider, seen or not, as the classic's: ai.enemy_force; the
    -- fighters still go for the raiders seen)
    local force = #raiders
    if memory.t.sees_all and ai.enemy_force ~= nil then
        local n, ahp, aat = ai.enemy_force(attacker_player, x, y, MILITIA_RANGE)
        if n ~= nil and n > 0 then
            rhp, rat = ahp, aat
            -- Use the same head count as the strength estimate for the
            -- decision to commit workers. Keep targeting visible units.
            if targeted_retreat(memory) then force = math.max(force, n) end
        end
    end
    if #raiders == 0 then
        return
    end
    if #raiders <= MAX_RAIDERS and force > MAX_RAIDERS then
        print(string.format("classic_lua militia.count at=%d,%d visible=%d force=%d", x, y, #raiders, force))
    end
    -- Don't pull the main force away from town to defend a remote mine.
    -- From Copper onward, leave large raids to the army. A tower's hit
    -- points cannot absorb the damage being dealt to field workers.
    local remote = remote_raid(memory, victim)
    local army_only = memory.cp and memory.cp.era >= ERA.copper and force > MAX_RAIDERS
    -- A lone warship can bombard the shore. Citizens sent to fight
    -- it bunch up at the water's edge. Keep them out of the attack
    -- and out of the strength estimate, even with a tower in range.
    for _, raider in ipairs(raiders) do
        if raider.category == "ship" then
            army_only = true
            break
        end
    end
    local citizens, soldiers = {}, {}
    local hp, at = 0, 0
    for _, id in ipairs(ai.units{category = "citizen", near = {x, y, MILITIA_RANGE}}) do
        local u = ai.unit(id)
        if u ~= nil and u.inside == nil and u.action ~= "build" then
            citizens[#citizens + 1] = u
            if not army_only then hp, at = hp + (u.hp or 0), at + (u.attack or 0) end
        end
    end
    for _, id in ipairs(ai.units{category = "soldier", near = {x, y, remote and HOME_RANGE or DEFEND_RANGE}}) do
        local u = ai.unit(id)
        if u ~= nil and u.inside == nil and u.action ~= "attack" and (u.attack or 0) > 0 then
            soldiers[#soldiers + 1] = u
            hp, at = hp + (u.hp or 0), at + (u.attack or 0)
        end
    end
    local tower, cover
    if memory.t.personality.militia_towers then
        local best
        for _, id in ipairs(ai.units{category = "building", built = true, near = {x, y, DEFEND_RANGE}}) do
            local u = ai.unit(id)
            if u ~= nil and (u.attack or 0) > 0 and u.type:find("tower") ~= nil then
                if force <= MAX_RAIDERS and near(u, x, y, MILITIA_TOWER_RANGE) then
                    hp, at = hp + (u.hp or 0), at + u.attack
                    if not army_only and targeted_retreat(memory) and force == #raiders then
                        cover = cover or {}
                        for i, r in ipairs(raiders) do
                            if 10000 * R.d2(u.x, u.y, r.x, r.y) <= (u.range or 0)^2
                                    and ai.can_hurt(u.type, r.type) then
                                cover[i] = true
                            end
                        end
                    end
                end
                local dd = R.d2(u.x, u.y, victim.x, victim.y)
                if best == nil or dd < best then
                    best, tower = dd, u
                end
            end
        end
    end
    local rm = R.state(memory)
    -- Never count evacuees toward a fight they cannot join. Keep the
    -- full list for retreat so a fresh threat can still redirect them.
    local full_strength = hp * at * 1000
    local required = ODDS_K * rhp * rat
    local eligible = citizens
    if army_only then
        eligible = {}
    elseif mi.retreat ~= nil then
        local strong = full_strength >= RECALL_K * rhp * rat
        eligible = {}
        for _, c in ipairs(citizens) do
            local fled = mi.retreat[c.id]
            if fled ~= nil and (not strong or time - fled < HOLD_MS) then
                hp, at = hp - (c.hp or 0), at - (c.attack or 0)
            else
                eligible[#eligible + 1] = c
            end
        end
    end
    -- When only the full force could fight, let the retreat continue.
    -- Reissuing it would restart the timer on each reassessment.
    if hp * at * 1000 >= required then
        local all, mobilized = {}, {}
        local nhp, nat = 0, 0
        -- Use the nearest sufficient force. The same trimmed roster
        -- receives orders and the 20-second group lock below.
        if memory.cp and memory.cp.era >= ERA.copper and #soldiers > 2 then
            nearest_first(soldiers, x, y)
            local defenders, health, damage = {}, 0, 0
            for _, s in ipairs(soldiers) do
                defenders[#defenders + 1] = s
                health, damage = health + s.hp, damage + s.attack
                if #defenders >= 2 and health * damage * 1000 >= required then break end
            end
            if #defenders < #soldiers then
                print(string.format("classic_lua militia.dispatch sent=%d spared=%d", #defenders, #soldiers - #defenders))
                soldiers = defenders
            end
        end
        for _, s in ipairs(soldiers) do
            all[#all + 1] = s
            nhp, nat = nhp + (s.hp or 0), nat + (s.attack or 0)
        end
        -- Leave the work crew on its jobs if every raider is already
        -- within a tower's range. Soldiers can still intercept.
        if cover and cover[1] and (#raiders == 1 or cover[2])
                and #eligible > 0 and nhp * nat * 1000 < required then
            print(string.format("classic_lua militia.cover at=%d,%d raiders=%d crew=%d soldiers=%d",
                x, y, #raiders, #eligible, #soldiers))
            eligible = {}
        end
        nearest_first(eligible, x, y)
        for _, c in ipairs(eligible) do
            if nhp * nat * 1000 >= required then
                break
            end
            all[#all + 1] = c
            nhp, nat = nhp + (c.hp or 0), nat + (c.attack or 0)
            if mi.retreat ~= nil then
                mi.retreat[c.id] = nil
            end
            mobilized[#mobilized + 1] = c.id
        end
        R.add_idle_batch(rm, mobilized)
        print(string.format("classic_lua militia fight citizens=%d soldiers=%d raiders=%d odds=%.2f tower=%d", #all - #soldiers,
            #soldiers, #raiders, rhp * rat > 0 and hp * at / (rhp * rat) or 0, tower ~= nil and 1 or 0))
        -- each to the nearest raider (batched by target)
        local by = {}
        for _, u in ipairs(all) do
            local t, bd
            for _, r in ipairs(raiders) do
                local dd = R.d2(r.x, r.y, u.x, u.y)
                if bd == nil or dd < bd then
                    t, bd = r, dd
                end
            end
            by[t.id] = by[t.id] or {}
            by[t.id][#by[t.id] + 1] = u.id
        end
        -- Soldiers can pursue a fleeing raider. A citizen is here
        -- only to defend the site of this hit. Remember the order
        -- so a later change of job takes precedence.
        local militia_ids
        if #mobilized > 0 and targeted_retreat(memory) then
            militia_ids = {}
            for _, id in ipairs(mobilized) do militia_ids[id] = true end
        end
        for _, rid in ipairs(ai.keys(by)) do
            local code = ai.attack(by[rid], rid)
            if militia_ids and code == "ok" then
                mi.pursuit = mi.pursuit or {}
                for _, id in ipairs(by[rid]) do
                    if militia_ids[id] then
                        mi.pursuit[id] = {x = x, y = y, time = time, target = rid}
                    end
                end
            end
        end
        -- (the soldiers sent stay in the fight: their groups give them no orders for the militia's period - in the
        -- classic the militia's goal outlasts the sub-group's next order, which the port's groups would give at once)
        mi.fight = mi.fight or {}
        for _, s in ipairs(soldiers) do
            mi.fight[s.id] = time + 20000
        end
    elseif full_strength < required then
        if not remote and #citizens > 0 then cover_retreat(mi, time, soldiers, raiders, x, y) end
        local hx, hy
        local tx, ty = memory.town_x, memory.town_y
        local fallback = false
        if shelter(memory, tower, victim, raiders) then
            hx, hy = tower.x, tower.y
        elseif tx ~= nil and tx >= 0 and not near(victim, tx, ty, HOME_RANGE) then
            hx, hy = tx, ty
        else
            local far
            fallback = true
            for _, d in ipairs(R.drops(false)) do
                local dd = R.d2(d.x, d.y, x, y)
                if d.built and (far == nil or dd > far) then
                    far, hx, hy = dd, d.x, d.y
                end
            end
            if far == nil or far <= MILITIA_RANGE * MILITIA_RANGE then
                hx = nil
            end
        end
        -- If a raid reaches a busy town, the ten-tile search can include
        -- most of the economy. Keep the original count for the army alert.
        -- Fall back to the group order in battles too large to check each
        -- worker against each raider within the script instruction budget.
        local nearby = #citizens
        local targeted = hx ~= nil and nearby >= LARGE_GROUP and nearby * #raiders <= MAX_RANGE_CHECKS
            and targeted_retreat(memory)
        if targeted then
            citizens = exposed_workers(citizens, victim, raiders)
            if fallback and #citizens >= LARGE_GROUP then hx, hy = away(citizens, raiders, x, y, hx, hy, memory) end
            print(string.format("classic_lua militia.focus at=%d,%d nearby=%d pulled=%d", x, y, nearby, #citizens))
        end
        print(string.format("classic_lua militia run citizens=%d soldiers=%d raiders=%d odds=%.2f tower=%d", hx ~= nil and #citizens or 0,
            #soldiers, #raiders, rhp * rat > 0 and full_strength / (1000 * rhp * rat) or 0, tower ~= nil and 1 or 0))
        if hx ~= nil and #citizens > 0 then
            local ids = {}
            for _, c in ipairs(citizens) do
                ids[#ids + 1] = c.id
            end
            retreat(memory, ids, hx, hy, time, "militia")
        end
        if hx ~= nil and nearby > 0 then
            add_zone(memory, x, y, time, "militia", targeted)
            -- A raid on the town edge can disappear from the town
            -- threat estimate while workers are still withdrawing.
            if army_only and not remote and nearby > DEFENDERS and #raiders > DEFENDERS and #raiders > #soldiers then
                mi.home_evacuation = time
                print(string.format("classic_lua militia.evacuate at=%d,%d workers=%d soldiers=%d raiders=%d",
                    x, y, #citizens, #soldiers, #raiders))
            end
        end
    end
end

-- EECPRMNoteDanger against a human's raid (no militia): a harassing raid of at most 2 soldiers away from home makes a
-- danger zone, and up to 4 of the nearest soldiers within 30 not attacking go for the raider
local function note_danger(memory, victim, attacker, time)
    local a = ai.unit(attacker)
    if a == nil then
        return
    end
    local n = 0
    for _, id in ipairs(ai.seen{player = a.player, armed = true, near = {victim.x, victim.y, DANGER_RANGE}}) do
        local u = ai.unit(id)
        if u ~= nil and u.category ~= "citizen" and u.category ~= "boat" and u.category ~= "building" then
            n = n + 1
            if n > MAX_RAIDERS then
                return
            end
        end
    end
    local tx, ty = memory.town_x, memory.town_y
    if tx ~= nil and tx >= 0 and R.d2(victim.x, victim.y, tx, ty) < HOME_RANGE * HOME_RANGE then
        return
    end
    local new = not R.danger_at(memory, victim.x, victim.y)
    add_zone(memory, victim.x, victim.y, time, "raid")
    if not new then
        return
    end
    local list = {}
    local range = remote_raid(memory, victim) and HOME_RANGE or DEFEND_RANGE
    for _, id in ipairs(ai.units{category = "soldier", near = {a.x, a.y, range}}) do
        local u = ai.unit(id)
        if u ~= nil and u.action ~= "attack" and (u.attack or 0) > 0 then
            list[#list + 1] = id
            if #list >= DEFENDERS then
                break
            end
        end
    end
    if #list > 0 then
        ai.attack(list, attacker)
    end
end

-- Catapults are soldiers in the engine. Check the data's siege and
-- artillery lines to distinguish them from the escort in front.
local SIEGE_RANGE, SIEGE_FORCE = 22, 2
local function siege_weapon(u)
    if u.category == "siege" then return true end
    if u.category ~= "soldier" then return false end
    local kind = R.class_of(u.type).ai_kind
    return kind == 0x14 or kind == 0x10
end

-- dbfamily.csv rows for mounted archers, lancers, cuirassiers and
-- mounted spears. The sword AI line includes both infantry and riders.
local MOUNTED = {[14] = true, [15] = true, [19] = true, [41] = true}
local SWORD_LINE = 4

local RANGED_REACH = 300

-- Do not empty a patrol or turn around an outgoing raid. A rider
-- already in contact or responding to another alarm stays put.
local function screen_force(memory, x, y, dx, dy, now)
    local busy = {}
    local groups = memory.army and memory.army.groups or {}
    for _, key in ipairs(ai.keys(groups)) do
        local g = groups[key]
        if g.manual or g.sea or g.air or g.role == "raid" or g.role == "push" or g.mission == 2
            or (g.mission == 1 and g.x and g.x >= 0 and not near(g, x, y, 14)) then
            for _, id in ipairs(g.units) do busy[id] = true end
        end
    end
    local guard, riders = 0, {}
    local fight = memory.militia and memory.militia.fight or {}
    for _, id in ipairs(ai.units{category = "soldier", near = {x, y, 14}}) do
        local u = R.unit(id)
        if u and not u.inside and not busy[id] and (u.speed or 0) > 0 and (u.attack or 0) > 0
            and R.class_of(u.type).domain == "land" and not siege_weapon(u) then
            guard = guard + 1
            if MOUNTED[R.class_of(u.type).family] and (u.range or 0) < RANGED_REACH and now >= (fight[id] or 0) then
                local foe = u.action == "attack" and u.target and R.unit(u.target)
                if not foe or not near(foe, u.x, u.y, 2) then
                    riders[#riders+1] = {id = id, side = dx*(u.y-y) - dy*(u.x-x)}
                end
            end
        end
    end
    if guard < 10 or #riders < 3 then return end
    table.sort(riders, function(a, b)
        local i, j = math.abs(a.side), math.abs(b.side)
        if i ~= j then return i > j end
        return a.id < b.id
    end)
    return riders, guard
end

-- Observe a slow column twice while still outside the town. Stage
-- at the side nearest the outer rider, leaving four guards in place.
local function stage_flank(memory, now, x, y, dx, dy, count)
    local last = memory.siege_column
    memory.siege_column = {time = now, dx = dx, dy = dy}
    if not last or now - last.time > 4500 or dx*last.dx + dy*last.dy <= 0 then return end
    local length = math.sqrt(dx*dx + dy*dy)
    if length < 6 then return end
    local riders, guard = screen_force(memory, x, y, dx, dy, now)
    if not riders then return end
    local side = riders[1].side >= 0 and 1 or -1
    local ids = {}
    for width = 7, 4, -1 do
        local a = x + math.floor(0.5 + (dx*3 - dy*width*side) / length)
        local b = y + math.floor(0.5 + (dy*3 + dx*width*side) / length)
        local tile = ai.tile(a, b)
        if tile and tile.explored then
            local ready = {}
            for i = 1, math.min(6, #riders, guard-4) do
                local u = R.unit(riders[i].id)
                if ai.reach(u.x, u.y, a, b) then ready[#ready+1] = u.id end
            end
            if #ready >= 3 then
                for _, id in ipairs(ready) do
                    if ai.move({id}, a, b, {forced = true}) == "ok" then ids[#ids+1] = id end
                end
                if #ids > 0 then break end
            end
        end
    end
    if #ids == 0 then return end
    memory.siege_flank = {ids = ids, wait = now + 20000, deadline = now + 62000}
    memory.next_flank = now + 90000
    print(string.format("classic_lua siege.form enemy=%d guard=%d sent=%d", count, guard, #ids))
    return memory.siege_flank
end

local function attack_gun(u, guns)
    local target, best
    for _, gun in ipairs(guns) do
        local d = R.d2(u.x, u.y, gun.x, gun.y)
        if (not best or d < best or d == best and gun.id < target.id)
            and ai.can_hurt(u.type, gun.type) and ai.reach(u.x, u.y, gun.x, gun.y) then
            target, best = gun, d
        end
    end
    return target and (u.action == "attack" and u.target == target.id or ai.attack({u.id}, target.id) == "ok")
end

local function flank_column(view, memory, x, y, visible)
    local now, flank = view.time, memory.siege_flank
    if not flank and (view.era < ERA.bronze or #visible < 3 or now < (memory.next_flank or 0)) then
        memory.siege_column = nil
        return
    end
    local sx, sy, count, guns, engine = 0, 0, 0, {}, false
    for _, id in ipairs(visible) do
        local u = R.unit(id)
        if u and not u.inside and (u.category == "soldier" or u.category == "siege")
            and R.class_of(u.type).domain == "land" and ai.reach(x, y, u.x, u.y) then
            -- If an engine is already visible, keep the ordinary response.
            if siege_weapon(u) then
                if not flank then
                    memory.siege_column = nil
                    return
                end
                engine = true
            end
            if near(u, x, y, 17) then
                sx, sy, count = sx + u.x, sy + u.y, count + 1
                if siege_weapon(u) and (u.range or 0) >= RANGED_REACH then guns[#guns+1] = u end
            end
        end
    end
    if not flank then
        if count < 3 then memory.siege_column = nil; return end
        flank = stage_flank(memory, now, x, y, sx//count-x, sy//count-y, count)
        if not flank then return end
    end
    -- Turn only on visible artillery. If no gun appears, release
    -- back to the ordinary guard. Keep a hard limit on any pursuit.
    if #guns > 0 then flank.engaged = true end
    -- Hand distant artillery and rams back to the ordinary response
    -- as soon as they appear. The wing only chases nearby guns.
    local done = count == 0 or now >= flank.deadline
        or (#guns == 0 and (engine or flank.engaged or now >= flank.wait))
    local assigned = {}
    local mi = memory.militia or {}
    memory.militia = mi
    mi.fight = mi.fight or {}
    for _, id in ipairs(flank.ids) do
        local u = R.unit(id)
        if u and not u.inside and u.player == memory.me then
            local far = not near(u, x, y, 18)
            if done or far then
                if flank.engaged or far then ai.move({id}, x, y, {forced = true}) end
            elseif not flank.engaged or attack_gun(u, guns) then
                assigned[#assigned+1] = id
                mi.fight[id] = math.max(mi.fight[id] or 0, now + 4000)
            end
        end
    end
    flank.ids = assigned
    if #assigned == 0 then memory.siege_flank = nil end
    return #assigned > 0
end

-- After repeated failed approaches, give other visible guns priority.
-- If only the blocked one remains, try a shot from at least three tiles.
local function siege_target(x, y, previous, blocked, visible)
    local target, best, screened
    for _, id in ipairs(visible) do
        local u = R.unit(id)
        if u and not u.inside and siege_weapon(u) and ai.reach(x, y, u.x, u.y) then
            if blocked and blocked.id == id and blocked.hp == u.hp then
                screened = u
            elseif id == previous then
                return u, false
            else
                local d = R.d2(x, y, u.x, u.y)
                if not best or d < best or (d == best and id < target.id) then
                    target, best = u, d
                end
            end
        end
    end
    if target then return target, false end
    return screened, true
end

-- Prefer any normal replacement over drawing on the next age. If
-- artillery is already at home, allow one pair of melee riders per
-- epoch and leave enough food to replace two citizens.
local function relief_rank(U, view, memory, target, ranged, class, name)
    local cost = U.cost(name)
    if U.can_afford(view, memory, cost, 1, name) then
        return MOUNTED[class.family] and 3 or class.ai_kind == SWORD_LINE and 2 or 1
    end
    if ranged or view.era < ERA.bronze or memory.siege_pair_epoch == view.epoch
            or not MOUNTED[class.family] or (class.range or 0) >= RANGED_REACH
            or (target.range or 0) < RANGED_REACH or not near(target, view.town_x, view.town_y, 16) then return end
    local share, reserve = U.reserve_share(view, memory)
    if not reserve or share <= 0 then return end
    local stock = ai.stock()
    if stock.food < 100 + 2*(cost.food or 0) or stock.wood < 2*(cost.wood or 0)
            or stock.stone < 2*(cost.stone or 0) or stock.gold < 2*(cost.gold or 0)
            or stock.iron < 2*(cost.iron or 0) then return end
    return 0
end

-- At most two replacements and one ranged specialist every
-- 90 seconds, from idle producers within reach of the gun.
local function reinforce(view, memory, target, ranged)
    local timer = ranged and "siege_ranged" or "siege_relief"
    if view.time < (memory[timer] or 0) then return end
    memory[timer] = view.time + 6000
    local U = require("classic_lua.units")
    local best, producer, priority, power
    for _, c in ipairs(view.costs or {}) do
        if c.military and not c.building then
            local k, tech = ai.class(c.type), U.class_tech(view, c.type)
            if k and k.domain == "land" and k.category == "soldier" and (k.speed or 0) > 0 and (k.attack or 0) > 0
                and (not ranged or (k.range or 0) >= RANGED_REACH)
                and not siege_weapon(k) and not k.converts and not k.medic and tech and tech.producible and not tech.obsolete
                and ai.can_hurt(c.type, target.type) then
                local rank = relief_rank(U, view, memory, target, ranged, k, c.type)
                local score = k.attack * k.speed
                if rank and (not best or rank > priority or (rank == priority and score > power)) then
                    for _, b in ipairs(U.producers(view, c.type, true)) do
                        if b.queue == 0 and near(b, target.x, target.y, SIEGE_RANGE)
                                and ai.reach(b.x, b.y, target.x, target.y) then
                            best, producer, priority, power = c.type, b.id, rank, score
                            break
                        end
                    end
                end
            end
        end
    end
    if not best then return end
    local pair = priority == 0
    local count = (pair or not ranged and U.can_afford(view, memory, U.cost(best), 2, best)) and 2 or 1
    local code, _, n = ai.train(producer, best, count)
    if code == "ok" and (n or 0) > 0 then
        R.touch(producer)
        memory[timer] = view.time + 90000
        if pair then
            memory.siege_pair_epoch = view.epoch
            print(string.format("classic_lua siege.pair target=%d age=%d type=%s stable=%d n=%d",
                target.id, view.epoch, best, producer, n))
        else
            print(string.format("classic_lua siege.relief type=%s sent=%d", best, n))
        end
    end
end

-- Send a small detachment while the rest hold off the escort.
function M.counter_siege(view, memory)
    local x, y = R.town(view)
    if not x or view.time < (memory.next_siege_check or 0) then return end
    memory.next_siege_check = view.time + 3000
    local blocked = memory.siege_blocked
    if blocked and view.time >= blocked.retry then memory.siege_blocked = nil end
    local visible = ai.seen{enemy = true, armed = true, near = {x, y, SIEGE_RANGE}}
    if flank_column(view, memory, x, y, visible) then return end
    local target, ranged = siege_target(x, y, memory.siege_target, memory.siege_blocked, visible)
    memory.siege_target = target and target.id or nil
    if not target then return end

    local troops = ai.units{category = "soldier", near = {target.x, target.y, SIEGE_RANGE}}
    if #troops < 4 and not ranged then reinforce(view, memory, target) end
    local available = {}
    for _, id in ipairs(troops) do
        local u = R.unit(id)
        if u and not u.inside and (u.attack or 0) > 0 and (u.speed or 0) > 0
                and (not ranged or (u.range or 0) >= RANGED_REACH) and not siege_weapon(u) then
            local mounted = MOUNTED[R.class_of(u.type).family] == true
            local d = R.d2(u.x, u.y, target.x, target.y)
            -- A melee fighter can turn on a short-range siege unit in the line.
            -- Leave guns behind the escort to riders and shooters.
            local close = #troops >= 5 and d <= 9
                and ((target.range or 0) < RANGED_REACH or (u.range or 0) >= RANGED_REACH)
            local free = u.action ~= "attack" or u.target == target.id or mounted or close
            if free and ai.can_hurt(u.type, target.type) and ai.reach(u.x, u.y, target.x, target.y) then
                available[#available + 1] = {unit = u, mounted = mounted, travel = d * 1000 // (u.speed * u.speed)}
            end
        end
    end
    if #available == 0 then
        if ranged then reinforce(view, memory, target, true) end
        return
    end
    table.sort(available, function(a, b)
        if a.mounted ~= b.mounted then return a.mounted end
        if a.travel ~= b.travel then return a.travel < b.travel end
        return a.unit.id < b.unit.id
    end)
    local sent = math.min(#available, SIEGE_FORCE)
    local orders, riders = {}, 0
    for i = 1, sent do
        local u = available[i].unit
        if available[i].mounted then riders = riders + 1 end
        if u.action ~= "attack" or u.target ~= target.id then
            orders[#orders + 1] = u.id
        end
    end
    if #orders > 0 then
        local code, _, n = ai.attack(orders, target.id)
        if code ~= "ok" or (n or 0) == 0 then return end
        -- Units on the same continent can still be separated by an
        -- obstacle. After three orders without progress, let the riders
        -- fight elsewhere for 30 s or until the target takes damage.
        local last = memory.siege_last
        local count = last and last.id == target.id and last.hp == target.hp and last.count + 1 or 1
        memory.siege_last = {id = target.id, hp = target.hp, count = count}
        if count >= 3 then
            memory.siege_blocked = {id = target.id, hp = target.hp, retry = view.time + 30000}
            memory.siege_last = nil
            print(string.format("classic_lua siege.blocked target=%d", target.id))
        end
        print(string.format("classic_lua siege.respond target=%d type=%s sent=%d cavalry=%d", target.id, target.type,
            sent, riders))
    end
    -- Army.step respects the militia's temporary assignments.
    local mi = memory.militia or {}
    memory.militia = mi
    mi.fight = mi.fight or {}
    for i = 1, sent do
        local id = available[i].unit.id
        mi.fight[id] = math.max(mi.fight[id] or 0, view.time + 5000)
    end
end

local function enemy_guard_tower(memory, a)
    return a and a.type and a.type:find("b_guard_tower_", 1, true) == 1
        and a.player and a.player > 0 and a.player ~= memory.me and not (memory.allies or {})[a.player]
end

-- A warship can stop short and shoot a boat on the near edge of a
-- tower's range. Check the point where a direct pursuer could fire.
-- Range and speed are in hundredths of a tile, positions in tiles.
local function covered_shot(tower, x, y, enemy, start)
    local dist = R.d2(x, y, enemy.x, enemy.y)
    if dist <= start + 9 or dist * 10000 <= enemy.range^2 then return false end
    local fraction = enemy.range / (100 * math.sqrt(dist))
    local sx = x + fraction * (enemy.x - x)
    local sy = y + fraction * (enemy.y - y)
    return R.d2(tower.x, tower.y, sx, sy) * 10000 <= tower.range^2
end

-- Two points on the same sea can be on opposite sides of a cape.
local function open_water(boat, x, y, sea)
    local dx, dy = x - boat.x, y - boat.y
    local steps = math.max(math.abs(dx), math.abs(dy))
    -- Test the destination first. Most tiles around a tower are dry.
    for i = steps, 1, -1 do
        local px = boat.x + (dx * i + steps // 2) // steps
        local py = boat.y + (dy * i + steps // 2) // steps
        local tile = ai.tile(px, py)
        if not tile or tile.sea ~= sea then return false end
    end
    return true
end

-- The engine skips detached boats. Only pull the one taking fire
-- and only when it can retreat to a stronger, existing guard tower.
local function shelter_boat(memory, boat, enemy, time)
    if not memory.cp or memory.cp.era < ERA.stone
        or boat.player ~= memory.me or boat.held ~= "lua" or boat.inside or not boat.speed or not enemy.range
        or (memory.boat_escape and memory.boat_escape[boat.id]) then return end
    local groups = require("lib.groups")
    if groups.over_share(350) then return end
    local here = ai.tile(boat.x, boat.y)
    if not here or (here.sea or 0) == 0 then return end
    local class = require("classic_lua.tune").tower_class(memory.cp.era)
    if not class or not ai.can_hurt(class, enemy.type) then return end
    local towers = {}
    for _, id in ipairs(ai.units{type = class, built = true, near = {boat.x, boat.y, DEFEND_RANGE}}) do
        local t = ai.unit(id)
        if t and (t.attack or 0) > 0 and (t.range or 0) > enemy.range then
            towers[#towers + 1] = t
        end
    end
    nearest_first(towers, boat.x, boat.y)
    -- Budget the micro step. Search at most three 9x9 neighborhoods.
    -- Prefer a short trip and a berth close to the tower. A berth
    -- over 30 seconds away leaves the boat exposed for too long.
    local start = R.d2(boat.x, boat.y, enemy.x, enemy.y)
    local reach = (boat.speed * 30)^2
    local best, cover, bx, by
    for i = 1, math.min(#towers, 3) do
        local t = towers[i]
        local radius = math.min(4, t.range // 100)
        for dx = -radius, radius do
            if groups.over_share(500) then break end
            for dy = -radius, radius do
                local x, y = t.x + dx, t.y + dy
                local offset = dx * dx + dy * dy
                local trip = R.d2(boat.x, boat.y, x, y)
                local cost = trip + 4 * offset
                if offset * 10000 <= t.range^2 and trip * 10000 <= reach
                    and (not best or cost < best) and covered_shot(t, x, y, enemy, start)
                    and open_water(boat, x, y, here.sea) then
                    best, cover, bx, by = cost, t, x, y
                end
            end
        end
    end
    if cover and ai.move({boat.id}, bx, by, {forced = true}) == "ok" then
        memory.boat_escape = memory.boat_escape or {}
        memory.boat_escape[boat.id] = {tower = cover.id, until_ms = time + 45000}
        print(string.format("classic_lua sea.withdraw boat=%d from=%d,%d to=%d,%d enemy=%s pos=%d,%d d=%d clear=%d"
            .. " attacker=%d tower=%d center=%d,%d range=%d sea=%d shot=%d speed=%d",
            boat.id, boat.x, boat.y, bx, by, enemy.type, enemy.x, enemy.y, start, R.d2(bx, by, enemy.x, enemy.y),
            enemy.id, cover.id, cover.x, cover.y, cover.range, here.sea, enemy.range, boat.speed))
    end
end

-- The micro step answers hits on citizens and fishing boats.
function M.on_events(memory, events, time)
    local personality = memory.t ~= nil and memory.t.personality or nil
    if personality == nil then
        return
    end
    local humans = memory.humans or {}
    -- the herds given up (resource.lua herd_banned): a hunter hit by an enemy tower is remembered for 5 s; if it dies
    -- in that time, the herd there is given up
    memory.tower_hits = memory.tower_hits or {}
    for _, e in ipairs(events) do
        if memory.rm and memory.rm.cutting then
            if e.kind == "died" then
                R.cutter_lost(memory.rm, e.unit, e.killer, time)
            elseif e.kind == "swapped" or e.kind == "converted" then
                memory.rm.cutting[e.unit] = nil
            end
        end
        -- A lethal first hit can remove the worker before ai.unit returns it.
        if e.kind == "died" and e.killer and (e.type == "citizen" or e.type == "female_citizen") then
            local a = ai.unit(e.killer)
            if enemy_guard_tower(memory, a) then
                R.note_tower(memory, a, time, e.unit)
            end
            if memory.rm and memory.rm.mine_orders then memory.rm.mine_orders[e.unit] = nil end
        end
        if e.kind == "died" and memory.tower_hits[e.unit] ~= nil then
            local h = memory.tower_hits[e.unit]
            if time - h.t <= 5000 then
                local rm = R.state(memory)
                rm.herd_bans = rm.herd_bans or {}
                rm.herd_bans[#rm.herd_bans + 1] = {x = h.x, y = h.y, t = time}
                print(string.format("classic_lua herd.ban at=%d,%d", h.x, h.y))
            end
            memory.tower_hits[e.unit] = nil
        elseif e.kind == "attacked" and e.attacker ~= nil then
            local v = ai.unit(e.unit)
            local a = ai.unit(e.attacker)
            if v and v.category == "citizen" and enemy_guard_tower(memory, a) then
                R.note_tower(memory, a, time, e.unit, v)
            end
            if v ~= nil and a ~= nil and v.category == "citizen" and a.category == "building" and a.player ~= nil
                and a.player > 0 and a.player ~= memory.me and R.is_animal(v.target) then
                memory.tower_hits[e.unit] = {x = v.x, y = v.y, t = time}
            end
        end
    end
    for id, h in pairs(memory.tower_hits) do
        if time - h.t > 5000 then
            memory.tower_hits[id] = nil
        end
    end
    for _, e in ipairs(events) do
        if e.kind == "attacked" and e.attacker ~= nil then
            local v = ai.unit(e.unit)
            local a = ai.unit(e.attacker)
            -- Keep the engine's four-second naval flight interval for
            -- the script's own boats and land gatherer danger zones.
            if v ~= nil and a ~= nil and a.category == "ship" and v.category ~= "building" and a.player ~= nil
                and a.player > 0 and a.player ~= memory.me and not (memory.allies or {})[a.player] and personality.naval_flee
                and (memory.naval_zone == nil or time - memory.naval_zone >= MILITIA_MS) then
                memory.naval_zone = time
                local boat = v.category == "boat"
                if boat then shelter_boat(memory, v, a, time) end
                local left = false
                for _, id in ipairs(ai.units{near = {v.x, v.y, NAVAL_RANGE}}) do
                    local u = R.unit(id)
                    if u ~= nil and u.inside == nil then
                        if boat then
                            left = u.category == "boat"
                        else
                            left = u.category == "citizen" or ((u.category == "soldier" or u.category == "hero")
                                and (u.range or 0) < 300)
                        end
                        if left then
                            break
                        end
                    end
                end
                if left then
                    -- If home itself is in the danger zone, the wider
                    -- recall can repeatedly send the whole town back.
                    local at_home = targeted_retreat(memory) and memory.town_x and memory.town_x >= 0
                        and near(v, memory.town_x, memory.town_y, FLEE_RANGE)
                    add_zone(memory, v.x, v.y, time, "naval", at_home, boat and targeted_retreat(memory) and a)
                end
            end
            if v ~= nil and a ~= nil and v.category == "citizen" and a.player ~= nil and a.player > 0
                and a.player ~= memory.me and not (memory.allies or {})[a.player] then
                if personality.militia then
                    militia(memory, v, a.player, time)
                elseif humans[a.player] then
                    note_danger(memory, v, e.attacker, time)
                end
            end
        end
    end
end

-- An upgrade can replace the tower's id. Only reopen a route after
-- scouting the tile and confirming that no hostile guard tower remains.
local function tower_gone(memory, t)
    local tile = ai.tile(t.x, t.y)
    if not tile or not tile.visible then return false end
    local function matches(u)
        if not enemy_guard_tower(memory, u) or u.x ~= t.x or u.y ~= t.y then return false end
        t.id, t.player, t.radius = u.id, u.player, R.tower_radius(u)
        return true
    end
    if matches(ai.unit(t.id)) then return false end
    for _, id in ipairs(ai.seen{enemy = true, category = "building", near = {t.x, t.y, 1}}) do
        if matches(ai.unit(id)) then return false end
    end
    return true
end

-- End the citizen's attack if either party leaves the area that
-- triggered it. A target lost in fog gives us only our own position.
-- Mobilization already put these workers on the idle list. Stopping
-- the chase lets the economy assign work without forcing a retreat.
local function end_pursuit(view, memory)
    local mi = memory.militia
    local active = mi and mi.pursuit
    if not active then return end
    local ids = ai.keys(active)
    if #ids == 0 then
        mi.pursuit = nil
        return
    end
    local stop, first = {}
    for _, id in ipairs(ids) do
        local task = active[id]
        -- Allow the engine to apply this tick's orders first.
        if view.time > task.time then
            local u = ai.unit(id)
            if not u or u.player ~= memory.me or u.inside ~= nil or u.category ~= "citizen"
                    or u.action ~= "attack" or u.target ~= task.target
                    or (mi.retreat and mi.retreat[id]) then
                active[id] = nil
            else
                local enemy = R.unit(task.target)
                if not near(u, task.x, task.y, PURSUIT_RANGE)
                        or (enemy and not near(enemy, task.x, task.y, PURSUIT_RANGE)) then
                    first = first or task
                    stop[#stop + 1] = id
                end
            end
        end
    end
    if first then
        local code, _, n = ai.stop(stop)
        if code == "ok" and n == #stop then
            for _, id in ipairs(stop) do active[id] = nil end
        end
        print(string.format("classic_lua militia.pursuit selected=%d stopped=%d code=%s first=%d target=%d at=%d,%d elapsed=%d",
            #stop, n or 0, tostring(code), stop[1], first.target, first.x, first.y, view.time - first.time))
    end
end

-- EECPRMFleeRaids: recall gatherers for 30 s. Older saves and ordinary
-- raids use the original eight tiles. Local recalls use four.
function M.flee(view, memory)
    end_pursuit(view, memory)
    local rm = R.state(memory)
    -- Apply the same tower memory to existing work orders. A safe destination
    -- does not guarantee a safe path or a safe return to the drop site.
    if memory.worker_towers and view.town_x and view.town_x >= 0 then
        local run, chosen = {}, {}
        local gather, build, other = 0, 0, 0
        for k = #memory.worker_towers, 1, -1 do
            local t = memory.worker_towers[k]
            local gone = false
            if t.id and view.time < (t.mine_until or 0) and view.time >= (t.check_at or 0) then
                t.check_at = view.time + 10000
                gone = tower_gone(memory, t)
            end
            local r = t.radius + 3
            if gone or view.time >= t.until_ms then
                table.remove(memory.worker_towers, k)
            elseif R.d2(view.town_x, view.town_y, t.x, t.y) > r * r and #run < 12 then
                local ids = ai.units{category = "citizen", near = {t.x, t.y, r}}
                for _, id in ipairs(ids) do
                    if #run >= 12 then break end
                    local u = ai.unit(id)
                    if u and not u.inside and not chosen[id] and (u.action == "gather" or u.action == "build"
                        or (u.action == "move" and rm.mine_orders and rm.mine_orders[id])
                        or u.action == "idle" or u.action == "explore")
                        and ai.reach(u.x, u.y, view.town_x, view.town_y) then
                        R.note_mine(memory, t, view.time, id, u)
                        chosen[id] = true
                        run[#run + 1] = id
                        if u.action == "gather" then gather = gather + 1
                        elseif u.action == "build" then build = build + 1
                        else other = other + 1 end
                    end
                end
            end
        end
        if #run > 0 then
            retreat(memory, run, view.town_x, view.town_y, view.time, "tower",
                string.format("classic_lua tower.recall gather=%d build=%d other=%d", gather, build, other))
        end
    end
    -- the herds given up: they expire after 10 minutes; the hunters within their range leave
    if rm.herd_bans ~= nil and #rm.herd_bans > 0 and view.town_x ~= nil and view.town_x >= 0 then
        for k = #rm.herd_bans, 1, -1 do
            if view.time - rm.herd_bans[k].t > R.HERD_BAN_MS then
                table.remove(rm.herd_bans, k)
            end
        end
        local leave = {}
        for _, id in ipairs(rm.lists.food) do
            local u = ai.unit(id)
            if u ~= nil and u.category == "citizen" and u.inside == nil and R.is_animal(u.target)
                and R.herd_banned(memory, u.x, u.y) then
                leave[#leave + 1] = id
            end
        end
        if #leave > 0 then
            for _, id in ipairs(leave) do
                R.add_idle(rm, id)
            end
            ai.move(leave, view.town_x, view.town_y, {forced = true})
        end
    end
    if rm.danger == nil or #rm.danger == 0 or view.town_x == nil or view.town_x < 0 then
        return
    end
    local run = {}
    for _, r in ipairs(R.RES) do
        local ids = rm.lists[r]
        local c = ai.get(ids, {"category", "inside", "x", "y"})
        for k, id in ipairs(ids) do
            if c.category[k] == "citizen" and c.inside[k] == nil then
                for _, z in ipairs(rm.danger) do
                    local d = R.d2(c.x[k], c.y[k], z.x, z.y)
                    if d <= (z.flee_radius2 or FLEE_RANGE * FLEE_RANGE)
                            and (not z.reach2 or d <= LOCAL_FLEE_RANGE * LOCAL_FLEE_RANGE
                                or 10000 * R.d2(c.x[k], c.y[k], z.sx, z.sy) <= z.reach2) then
                        run[#run + 1] = id
                        break
                    end
                end
            end
        end
    end
    if #run > 0 then
        retreat(memory, run, view.town_x, view.town_y, view.time, "danger",
            string.format("classic_lua flee n=%d zones=%d", #run, #rm.danger))
    end
end

return M
