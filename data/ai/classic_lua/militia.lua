local T = require("classic_lua.tune")
-- Respond to attacks on workers with local defenders and a warning
-- against new jobs in the area. Withdraw exposed crews selectively.
-- require("classic_lua.militia").
local ERA = require("lib.era")
local Fire = require("lib.fire_support")
local R = require("classic_lua.resource")

local M = {}
local D = require("classic_lua.dispatch")

local MILITIA_RANGE, MILITIA_TOWER_RANGE, DEFEND_RANGE = 10, 12, 30
-- Give citizens room to finish a local fight, but no long pursuit.
local PURSUIT_RANGE = 15
local ODDS_K = 1500
local MILITIA_MS = 4000
-- Workers leaving a route blocked by an enemy tower get two full
-- intervals to return. Rejoin on the third only with decisive odds.
local HOLD_MS, RECALL_MS, RECALL_K = 2 * MILITIA_MS, 3 * MILITIA_MS, 2250
local DANGER_RANGE, HOME_RANGE, MAX_RAIDERS, DEFENDERS = 10, 12, 2, 4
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

local function leave_tower(memory, ids, x, y, time, notice)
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
        if memory.field_trips then memory.field_trips[id] = nil end
    end
    ai.move(ids, x, y, {forced = true})
    -- Keep the withdrawal reason next to the move receipt in the game log.
    print(notice)
    -- Losing the last assigned miner can release the Bronze reserve before
    -- the next job assignment, even when the workers all survive.
    if (gold > 0 and #rm.lists.gold == 0) or (iron > 0 and #rm.lists.iron == 0) then
        print(string.format("classic_lua reserve.empty source=tower gold=%d/%d iron=%d/%d pending=%d",
            gold, #rm.lists.gold, iron, #rm.lists.iron, memory.civ and memory.civ.advancing and 1 or 0))
    end
end

-- New assignments avoid recent attacks. A raid does not interrupt
-- existing work, including the rest of a staffed mine or Granary.
local function add_zone(memory, x, y, time, source)
    local rm = R.state(memory)
    rm.danger = rm.danger or {}
    rm.danger[#rm.danger + 1] = {x = x, y = y, t = time}
    print(string.format("classic_lua militia.zone at=%d,%d source=%s flee=0", x, y, source))
end

local function remote_raid(memory, victim)
    return memory.cp and memory.cp.era >= ERA.copper and memory.town_x and memory.town_x >= 0
        and not near(victim, memory.town_x, memory.town_y, 2 * HOME_RANGE)
end

local function nearest_first(list, x, y)
    if #list < 2 then return end
    -- A crowded defense sorts hundreds of units in a single micro
    -- step. Compute each distance once before the comparisons.
    local distance = {}
    for _, u in ipairs(list) do distance[u] = R.d2(u.x, u.y, x, y) end
    table.sort(list, function(a, b)
        local da, db = distance[a], distance[b]
        if da ~= db then return da < db end
        return a.id < b.id
    end)
end

-- Keep the first sighting on each tile. A whole formation can be
-- defending the same worker, with many units on just a few tiles.
local function raider_index(raiders)
    local columns, by_x = {}, {}
    for i, r in ipairs(raiders) do
        local column = by_x[r.x]
        if not column then
            column = {x=r.x, seen={}}
            by_x[r.x], columns[#columns+1] = column, column
        end
        if not column.seen[r.y] then
            column.seen[r.y] = true
            column[#column+1] = i
        end
    end
    return {columns=columns, cache={}}
end

local function nearest_raider(raiders, x, y, index)
    if not index then
        local target, best
        for _, r in ipairs(raiders) do
            local d = R.d2(r.x, r.y, x, y)
            if not best or d < best then target, best = r, d end
        end
        return target
    end
    local cache = index.cache[x]
    if not cache then
        cache = {}
        index.cache[x] = cache
    elseif cache[y] then
        return cache[y]
    end
    -- Columns further than the closest target cannot improve it.
    -- Equal distances still use the original sighting order.
    local target, best
    for _, column in ipairs(index.columns) do
        local dx = x - column.x
        local dx2 = dx * dx
        if not best or dx2 <= best then
            for _, i in ipairs(column) do
                local dy = y - raiders[i].y
                local d = dx2 + dy * dy
                if not best or d < best or d == best and i < target then
                    target, best = i, d
                end
            end
        end
    end
    cache[y] = raiders[target]
    return cache[y]
end

-- Only a short step to contact for melee. A shooter on the losing
-- side of a raid must already have a shot. Measure live weapon reach
-- against precise positions, including an escort in front of the guns.
local function immediate_target(s, raiders, x, y)
    local reach = math.max(200, s.range or 0)
    if not near(s, x, y, MILITIA_RANGE + reach//100 + 2) then return end
    -- Leave time for the remaining unit reads and group orders when
    -- two large formations overlap the town in a single micro step.
    if require("lib.groups").over_share(600) then return end
    -- The sightings are nearest the worker first. Discard distant
    -- tiles before comparing precise positions in a crowded fight.
    local radius = (reach + 99)//100
    local left, right, top, bottom = s.x-radius, s.x+radius, s.y-radius, s.y+radius
    for _, r in ipairs(raiders) do
        if r.x >= left and r.x <= right and r.y >= top and r.y <= bottom
            and Fire.distance2(s, r) <= reach*reach and ai.can_hurt(s.type, r.type)
            and ai.reach(s.x, s.y, r.x, r.y) then return r end
    end
end

-- Send a nearby screen when the raiders are too strong for the militia.
local function cover_workers(mi, time, soldiers, raiders, x, y, contacts)
    if #soldiers == 0 or time < (mi.cover_at or 0) then return end
    mi.cover_at = time + 8000
    local target = not contacts and nearest_raider(raiders, x, y)
    nearest_first(soldiers, x, y)
    local by, selected, sent = {}, 0, 0
    for _, s in ipairs(soldiers) do
        if selected == DEFENDERS then break end
        local t
        if contacts then
            t = contacts[s.id] or immediate_target(s, raiders, x, y)
        elseif ai.can_hurt(s.type, target.type) and ai.reach(s.x, s.y, target.x, target.y) then
            t = target
        end
        if t then
            by[t.id] = by[t.id] or {}
            by[t.id][#by[t.id] + 1] = s.id
            selected = selected + 1
        end
    end
    for _, rid in ipairs(ai.keys(by)) do
        local ids = by[rid]
        local code, _, n = ai.attack(ids, rid)
        if code == "ok" and (n or 0) > 0 then
            sent = sent + n
            mi.fight = mi.fight or {}
            for _, id in ipairs(ids) do mi.fight[id] = math.max(mi.fight[id] or 0, time + 12000) end
        end
    end
    if sent > 0 then
        print(string.format("classic_lua militia.screen sent=%d at=%d,%d raiders=%d", sent, x, y, #raiders))
    end
end

local function limited_militia(memory)
    return memory.cp and memory.cp.era >= ERA.copper and not memory.t.deathmatch
end

-- Assess local strength every four seconds. Send the nearest defenders
-- first. A tower can help against a small raid. A larger force is the
-- army's job even if the local workers are numerous.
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
    local force, assessed = #raiders, #raiders
    if memory.t.sees_all and ai.enemy_force ~= nil then
        local n, ahp, aat = ai.enemy_force(attacker_player, x, y, MILITIA_RANGE)
        if n ~= nil and n > 0 then
            rhp, rat, assessed = ahp, aat, n
            -- Use the same head count as the strength estimate for the
            -- decision to commit workers. Keep targeting visible units.
            if limited_militia(memory) then force = math.max(force, n) end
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
    -- A reserve up to 30 tiles away can make a losing fight look
    -- winnable. Leave vulnerable melee with their group unless
    -- they can already engage a nearby attacker.
    local line = limited_militia(memory) and Fire.line(raiders, MAX_RAIDERS + 1)
    local contacts, held = line and {}, 0
    for _, id in ipairs(ai.units{category = "soldier", near = {x, y, remote and HOME_RANGE or DEFEND_RANGE}}) do
        local u = ai.unit(id)
        if u ~= nil and u.inside == nil and u.action ~= "attack" and (u.attack or 0) > 0 then
            local exposed = line and Fire.exposed(line, u)
            if exposed then contacts[u.id] = immediate_target(u, raiders, x, y) end
            if exposed and not contacts[u.id] then
                held = held + 1
            else
                soldiers[#soldiers + 1] = u
                hp, at = hp + (u.hp or 0), at + (u.attack or 0)
            end
        end
    end
    if held > 0 then
        print(string.format("classic_lua militia.line at=%d,%d guns=%d held=%d ready=%d",
            x, y, line.guns, held, #soldiers))
    end
    local tower, cover
    if memory.t.personality.militia_towers then
        for _, id in ipairs(ai.units{category = "building", built = true, near = {x, y, DEFEND_RANGE}}) do
            local u = ai.unit(id)
            if u ~= nil and (u.attack or 0) > 0 and u.type:find("tower") ~= nil then
                if force <= MAX_RAIDERS and near(u, x, y, MILITIA_TOWER_RANGE) then
                    hp, at = hp + (u.hp or 0), at + u.attack
                    if not army_only and limited_militia(memory) and force == #raiders then
                        cover = cover or {}
                        for i, r in ipairs(raiders) do
                            if 10000 * R.d2(u.x, u.y, r.x, r.y) <= (u.range or 0)^2
                                    and ai.can_hurt(u.type, r.type) then
                                cover[i] = true
                            end
                        end
                    end
                end
                tower = true
            end
        end
    end
    local rm = R.state(memory)
    -- Workers leaving a hostile tower cannot join a defense yet.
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
        print(string.format("classic_lua militia fight citizens=%d soldiers=%d raiders=%d odds=%.2f tower=%d"
                .. " at=%d,%d assessed=%d remote=%d", #all - #soldiers,
            #soldiers, #raiders, rhp * rat > 0 and hp * at / (rhp * rat) or 0, tower and 1 or 0,
            x, y, assessed, remote and 1 or 0))
        -- Keep close contacts. Otherwise, attack the nearest raider.
        local index = #all * #raiders > 256 and raider_index(raiders)
        local by = {}
        for _, u in ipairs(all) do
            local t = contacts and contacts[u.id] or nearest_raider(raiders, u.x, u.y, index)
            by[t.id] = by[t.id] or {}
            by[t.id][#by[t.id] + 1] = u.id
        end
        -- Soldiers can pursue a fleeing raider. A citizen is here
        -- only to defend the site of this hit. Remember the order
        -- so a later change of job takes precedence.
        local militia_ids
        if #mobilized > 0 and memory.cp and not memory.t.deathmatch then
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
        if not remote and #citizens > 0 then cover_workers(mi, time, soldiers, raiders, x, y, contacts) end
        if #citizens > 0 then
            add_zone(memory, x, y, time, "militia")
            -- Retain the town alarm used by the raid planner. It is
            -- independent of how many workers actually took damage.
            local alarm = army_only and not remote and #citizens > DEFENDERS
                and #raiders > DEFENDERS and #raiders > #soldiers
            if alarm then
                mi.home_evacuation = time
                if limited_militia(memory) then mi.farm_alarm = {x=x, y=y, time=time} end
            end
            print(string.format("classic_lua militia.hold at=%d,%d workers=%d soldiers=%d raiders=%d alarm=%d assessed=%d remote=%d",
                x, y, #citizens, #soldiers, #raiders, alarm and 1 or 0, assessed, remote and 1 or 0))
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
local SIEGE_RANGE, SIEGE_FORCE = T.siege_range, 2
local function siege_weapon(u)
    if u.category == "siege" then return true end
    if u.category ~= "soldier" then return false end
    local kind = R.class_of(u.type).ai_kind
    return kind == 0x14 or kind == 0x10
end

-- dbfamily.csv rows for mounted archers, lancers, cuirassiers and
-- mounted spears. The sword AI line includes both infantry and riders.
local MOUNTED = T.mounted

local RANGED_REACH = T.ranged_reach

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

-- Count the screen around the gun, including visible troops on its
-- far side. Do not count reinforcements still crossing town as support.
local SCREEN_RANGE, SORTIE_MAX = 8, 6
local function screened_party(target, available, support)
    local foes = ai.seen{enemy = true, armed = true, category = "soldier",
        near = {target.x, target.y, SCREEN_RANGE}}
    if #foes < 4 or #foes <= support then return end
    local escort = 0
    for _, id in ipairs(foes) do
        local u = R.unit(id)
        if u and not u.inside and not siege_weapon(u) and R.class_of(u.type).domain == "land" then
            escort = escort + 1
        end
    end
    if escort < 4 or escort <= support then return end

    -- Take shots from the line first. Only try a longer approach
    -- with at least two nearby riders, even for a blocked gun.
    local line, wing = {}, {}
    for _, a in ipairs(available) do
        local u = a.unit
        local reach = math.max(2, (u.range or 0) // 100 + 1)
        if near(u, target.x, target.y, reach) then
            line[#line + 1] = a
        elseif a.mounted and near(u, target.x, target.y, 10) then
            wing[#wing + 1] = a
        end
    end
    if #wing >= 2 and #line <= SORTIE_MAX - 2 then
        for _, a in ipairs(wing) do line[#line + 1] = a end
    end
    return line, escort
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
    D.needs(view).artillery = {target=target, ranged=ranged, nearby=#troops}
    local available, support = {}, 0
    local check = view.era >= ERA.bronze and (target.range or 0) >= RANGED_REACH
    for _, id in ipairs(troops) do
        local u = R.unit(id)
        if u and not u.inside and (u.attack or 0) > 0 and (u.speed or 0) > 0 and not siege_weapon(u) then
            local class = R.class_of(u.type)
            local mounted = MOUNTED[class.family] == true
            local d = R.d2(u.x, u.y, target.x, target.y)
            if check and d <= SCREEN_RANGE^2 and class.domain == "land" then support = support + 1 end
            -- A melee fighter can turn on a short-range siege unit in the line.
            -- Leave guns behind the escort to riders and shooters.
            local close = #troops >= 5 and d <= 9
                and ((target.range or 0) < RANGED_REACH or (u.range or 0) >= RANGED_REACH)
            local free = u.action ~= "attack" or u.target == target.id or mounted or close
            if free and (not ranged or (u.range or 0) >= RANGED_REACH)
                    and ai.can_hurt(u.type, target.type) and ai.reach(u.x, u.y, target.x, target.y) then
                available[#available + 1] = {unit = u, mounted = mounted, travel = d * 1000 // (u.speed * u.speed)}
            end
        end
    end
    if #available == 0 then
        D.needs(view).artillery.unanswered = true
        return
    end
    table.sort(available, function(a, b)
        if a.mounted ~= b.mounted then return a.mounted end
        if a.travel ~= b.travel then return a.travel < b.travel end
        return a.unit.id < b.unit.id
    end)
    local limit = SIEGE_FORCE
    if check then
        local party, escort = screened_party(target, available, support)
        if party then
            print(string.format("classic_lua siege.screened target=%d escort=%d support=%d available=%d close=%d",
                target.id, escort, support, #available, #party))
            if #party == 0 then return end
            available, limit = party, SORTIE_MAX
        elseif #available > SIEGE_FORCE and support >= 4 then
            -- Bring a second pair when several guns can fire on
            -- the defenders. The escort check still has priority.
            for _, id in ipairs(visible) do
                local gun = id ~= target.id and R.unit(id)
                if gun and not gun.inside and siege_weapon(gun) and (gun.range or 0) >= RANGED_REACH
                        and near(gun, target.x, target.y, SCREEN_RANGE) then
                    limit = 4
                    print(string.format("classic_lua siege.cluster target=%d other=%d support=%d available=%d",
                        target.id, id, support, #available))
                    break
                end
            end
        end
    end
    local selected = math.min(#available, limit)
    local orders, riders = {}, 0
    for i = 1, selected do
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
        -- Count only the accepted new order as sent. The whole selection
        -- (including its cavalry count) can include troops already on target.
        print(string.format("classic_lua siege.respond target=%d type=%s sent=%d cavalry=%d"
            .. " selected=%d continuing=%d eligible=%d", target.id, target.type,
            n, riders, selected, selected - #orders, #available))
    end
    -- Army.step respects the militia's temporary assignments.
    local mi = memory.militia or {}
    memory.militia = mi
    mi.fight = mi.fight or {}
    for i = 1, selected do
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
    local class = require("classic_lua.tune").guard(memory.cp)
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

-- The unit can start its own flight before Lua receives an attack.
-- Redirect only the miner taking the hit. Keep a short step local to
-- its assigned deposit, and only start if a soldier or tower can help.
local STEP_MS, DELAY_MS, MINE_RADIUS = 900, 15000, 3
local STEPS = {{2,0}, {0,2}, {-2,0}, {0,-2}, {1,1}, {-1,1}, {-1,-1}, {1,-1},
    {1,0}, {0,1}, {-1,0}, {0,-1}}

local function mine_guard(site, enemy)
    local guard, distance
    for _, id in ipairs(ai.units{category = "soldier", near = {site.x, site.y, 9}}) do
        local u = ai.unit(id)
        if u and not u.inside and (u.speed or 0) > 0 and (u.attack or 0) > 0 then
            local d = R.d2(site.x, site.y, u.x, u.y)
            if d <= 81 and (not distance or d < distance) and ai.can_hurt(u.type, enemy.type)
                    and ai.reach(u.x, u.y, site.x, site.y) then
                guard, distance = u, d
            end
        end
    end
    if guard then return guard end
    -- When no soldier can intervene, keep the chase near a working
    -- tower. An edge shot on a passing raider gives too little cover.
    for _, id in ipairs(ai.units{category="building", built=true, near={site.x, site.y, 9}}) do
        local u = ai.unit(id)
        if u and (u.attack or 0) > 0 and (u.range or 0) > 0 and u.type:find("tower") then
            local d = R.d2(site.x, site.y, u.x, u.y)
            local reach = u.range^2
            if d <= 81 and (not distance or d < distance) and 10000 * d <= reach
                    and 10000 * R.d2(u.x, u.y, enemy.x, enemy.y) <= reach
                    and ai.can_hurt(u.type, enemy.type) then
                guard, distance = u, d
            end
        end
    end
    -- A single tower can punish a small raid. Against a field army
    -- keep the engine's escape order instead of circling the deposit.
    if guard and #ai.seen{enemy=true, armed=true, category="soldier",
                         near={site.x, site.y, MILITIA_RANGE}} > 4 then return end
    return guard
end

local function assigned_mine(memory, u)
    local orders = memory.rm and memory.rm.mine_orders
    local id = orders and orders[u.id]
    if not id or u.inside or u.held ~= "lua" or u.player ~= memory.me or u.category ~= "citizen" then return end
    local site = ai.unit(id)
    if site and (site.amount or 0) > 0 and near(u, site.x, site.y, MINE_RADIUS)
            and not R.tower_risk(memory, u, site, true) then return site end
end

local function sidestep(memory, u, site, foe, time, task)
    local guard = mine_guard(site, foe)
    if not guard then return end
    local best, dx, dy
    for _, step in ipairs(STEPS) do
        local x, y = u.x + step[1], u.y + step[2]
        -- Prefer opening a gap to the attacker, then moving toward help.
        local score = 4 * R.d2(x, y, foe.x, foe.y) - R.d2(x, y, guard.x, guard.y)
        if (not best or score > best) and near(site, x, y, MINE_RADIUS) and (x ~= site.x or y ~= site.y) then
            local tile = ai.tile(x, y)
            if tile and (tile.continent or 0) > 0 and ai.reach(u.x, u.y, x, y)
                    and not R.tower_risk(memory, u, {x=x, y=y}, true) then
                best, dx, dy = score, x, y
            end
        end
    end
    if not dx or (task and u.action == "move" and u.tx == dx and u.ty == dy) then return end
    local code, _, n = ai.move({u.id}, dx, dy, {forced = true})
    if code ~= "ok" or n ~= 1 then return end
    R.touch(u.id)
    local mi = memory.militia
    mi.dodging = mi.dodging or {}
    task = task or {mine=site.id, start=time}
    task.x, task.y, task.time = dx, dy, time
    mi.dodging[u.id] = task
    print(string.format("classic_lua militia.step worker=%d mine=%d site=%d,%d from=%d,%d to=%d,%d elapsed=%d guard=%d at=%d,%d%s",
        u.id, site.id, site.x, site.y, u.x, u.y, dx, dy, time - task.start, guard.id, guard.x, guard.y,
        guard.category == "building" and " cover=tower" or ""))
end

local function mine_hit(memory, u, a, time)
    if a.category ~= "soldier" or (a.range or 0) >= 300 or not near(u, a.x, a.y, 2)
            or (u.action ~= "move" and u.action ~= "gather") then return end
    local mi = memory.militia
    local task = mi.dodging and mi.dodging[u.id]
    if task and (time - task.time < STEP_MS or time - task.start >= DELAY_MS) then return end
    local site = assigned_mine(memory, u)
    if not site or (u.target and u.target ~= site.id) or (task and task.mine ~= site.id) then return end
    sidestep(memory, u, site, a, time, task)
end

local function follow_miner(memory, id, task, time)
    local u = ai.unit(id)
    if not u or (u.action ~= "idle" and (u.action ~= "move" or u.tx ~= task.x or u.ty ~= task.y)) then return end
    local site = assigned_mine(memory, u)
    if not site or task.mine ~= site.id then return end
    local foe, gap
    for _, rid in ipairs(ai.seen{enemy = true, armed = true, category = "soldier", near = {u.x, u.y, 4}}) do
        local a = ai.unit(rid)
        local d = a and R.d2(u.x, u.y, a.x, a.y)
        if d and (not gap or d < gap) then foe, gap = a, d end
    end
    if foe then
        if time - task.start >= DELAY_MS then return end
        if gap <= 5 then sidestep(memory, u, site, foe, time, task) end
        return true
    end
    if R.gatherers(site.id) < require("classic_lua.tune").b(memory, "mining_limit")
            and R.send_to_gather(memory, id, site) then
        print(string.format("classic_lua militia.resume worker=%d mine=%d elapsed=%d", id, site.id, time - task.start))
    end
end

local function finish_dodges(view, memory)
    local active = memory.militia and memory.militia.dodging
    if not active then return end
    for _, id in ipairs(ai.keys(active)) do
        local t = active[id]
        if view.time - t.time >= STEP_MS and not follow_miner(memory, id, t, view.time) then active[id] = nil end
    end
    if not next(active) then memory.militia.dodging = nil end
end

-- Siege can kill a worker before the usual reaction to a hit.
-- Withdraw only the miners still at this deposit. A tower beside
-- the ore may be inside the same gun's range.
local function shelter_mine(memory, death, gun)
    local jobs = memory.rm and memory.rm.mine_orders
    local id = jobs and jobs[death.unit]
    if not id or not death.x or not death.y or not memory.cp or memory.t.deathmatch
            or (memory.cp.era or 0) < ERA.copper or not gun or not gun.player
            or gun.player <= 0 or gun.player == memory.me or (memory.allies or {})[gun.player]
            or (gun.range or 0) < RANGED_REACH or not siege_weapon(gun) then return end
    local site = R.unit(id)
    if not site or not near(site, death.x, death.y, MINE_RADIUS) then return end

    local crew = {}
    for _, key in ipairs(ai.units{category="citizen", near={site.x, site.y, MINE_RADIUS}}) do
        if key ~= death.unit and jobs[key] == id then
            local u = R.unit(key)
            if u and not u.inside and u.held == "lua" and u.action == "gather" and u.target == id then
                crew[#crew + 1] = u
            end
        end
    end
    if #crew < 2 then return end

    local cover = {}
    for _, key in ipairs(ai.units{category="building", built=true, near={site.x, site.y, 16}}) do
        local tower = R.unit(key)
        if tower and (tower.attack or 0) > 0 and tower.type:find("^b_guard_tower_") then
            local dist = R.d2(site.x, site.y, tower.x, tower.y)
            if dist >= 4^2 and dist <= 16^2
                    and R.d2(gun.x, gun.y, tower.x, tower.y) * 10000 > (gun.range + 100)^2 then
                cover[#cover + 1] = {tower=tower, dist=dist}
            end
        end
    end
    table.sort(cover, function(a,b)
        if a.dist ~= b.dist then return a.dist < b.dist end
        return a.tower.id < b.tower.id
    end)
    for _, option in ipairs(cover) do
        local ids, tower = {}, option.tower
        for _, u in ipairs(crew) do
            if ai.reach(u.x, u.y, tower.x, tower.y) and R.travel_clear(memory, u, tower, "return", true) then
                ids[#ids + 1] = u.id
            end
        end
        if #ids >= 2 then
            local code, _, sent = R.return_crew(memory, ids, tower.x, tower.y)
            if code == "ok" and sent == #ids then
                print(string.format("classic_lua mine.pull site=%d kind=%s at=%d,%d gun=%d tower=%d to=%d,%d ids=%s",
                    id, site.kind, site.x, site.y, gun.id, tower.id, tower.x, tower.y, table.concat(ids, ",")))
            end
            return
        end
    end
end

-- The micro step answers hits on citizens and fishing boats.
function M.on_events(memory, events, time)
    local personality = memory.t ~= nil and memory.t.personality or nil
    if personality == nil then
        return
    end
    local humans = memory.humans or {}
    -- A hit can precede the death event by several steps. Keep the hunter's
    -- last exposed position for five seconds. A tower warning takes priority
    -- even if a soldier also hits the same worker.
    memory.tower_hits = memory.tower_hits or {}
    for _, e in ipairs(events) do
        if (e.kind == "created" or e.kind == "swapped") and e.type and e.type:match("^s%d%d?_") then
            -- An epoch upgrade creates a second ID for the same hull.
            local prior = e.kind == "swapped" and (" old=" .. e.unit) or ""
            print(string.format("classic_lua vessel.%s id=%d name=%s%s", e.kind, e.new or e.unit, e.type, prior))
        end
        -- An epoch upgrade replaces even an unfinished tower. Keep the
        -- original foundation linked to later shots and building losses.
        if (e.kind == "swapped" or e.kind == "built") and e.type
                and e.type:match("^b_guard_tower_") then
            if e.kind == "swapped" then
                print(string.format("classic_lua tower.swap old=%d new=%d type=%s", e.unit, e.new, e.type))
            else
                print(string.format("classic_lua tower.built id=%d type=%s", e.unit, e.type))
            end
        end
        if e.kind == "died" or e.kind == "swapped" or e.kind == "converted" then
            if e.kind ~= "died" then memory.tower_hits[e.unit] = nil end
            D.end_scout(memory, e, time)
            if memory.mine_hits then R.end_mine_trip(memory, e, time) end
            if memory.field_trips then R.end_field_trip(memory, e, time) end
        end
        if memory.rm and memory.rm.cutting then
            if e.kind == "died" then
                R.cutter_lost(memory.rm, e.unit, e.killer, time)
            elseif e.kind == "attacked" and (e.damage or 0) > 0 then
                -- The worker can be hit by a shooter outside our sight.
                R.cutter_hit(memory.rm, e.unit, time)
            elseif e.kind == "swapped" or e.kind == "converted" then
                memory.rm.cutting[e.unit] = nil
            end
        end
        -- A lethal first hit can remove the worker before ai.unit returns it.
        if e.kind == "died" and e.killer and (e.type == "citizen" or e.type == "female_citizen") then
            local a = ai.unit(e.killer)
            shelter_mine(memory, e, a)
            if enemy_guard_tower(memory, a) then
                R.note_tower(memory, a, time, e.unit)
            end
            if memory.rm and memory.rm.mine_orders then memory.rm.mine_orders[e.unit] = nil end
        end
        if e.kind == "died" and memory.tower_hits[e.unit] ~= nil then
            local h = memory.tower_hits[e.unit]
            if time - h.t <= 5000 and (not h.mobile or e.killer) then
                local rm = R.state(memory)
                rm.herd_bans = rm.herd_bans or {}
                rm.herd_bans[#rm.herd_bans + 1] = {
                    x = h.x, y = h.y, t = time, mobile = h.mobile,
                }
                print(string.format("classic_lua herd.ban at=%d,%d", h.x, h.y))
                if h.mobile then
                    print(string.format("classic_lua herd.loss worker=%d at=%d,%d", e.unit, h.x, h.y))
                end
            end
            memory.tower_hits[e.unit] = nil
        elseif e.kind == "attacked" and e.attacker ~= nil then
            local v = ai.unit(e.unit)
            local a = ai.unit(e.attacker)
            if v and v.category == "citizen" and a and a.player and a.player > 0 and a.player ~= memory.me
                    and not (memory.allies or {})[a.player] and (e.damage or 0) > 0 then
                R.miner_hit(memory, v, time)
            end
            if v and v.category == "citizen" and enemy_guard_tower(memory, a) then
                R.note_tower(memory, a, time, e.unit, v)
            end
            if v ~= nil and a ~= nil and v.category == "citizen" and a.category == "building" and a.player ~= nil
                and a.player > 0 and a.player ~= memory.me and R.is_animal(v.target) then
                memory.tower_hits[e.unit] = {x = v.x, y = v.y, t = time}
            elseif v and v.category == "citizen" and a and a.category == "soldier"
                and a.player and a.player > 0 and a.player ~= memory.me and not (memory.allies or {})[a.player]
                and (e.damage or 0) > 0 and memory.town_x and memory.town_x >= 0
                and not D.in_core(memory, v.x, v.y) and require("classic_lua.units").hire_for_jobs(memory)
                and (not memory.tower_hits[e.unit] or memory.tower_hits[e.unit].mobile)
                and R.is_animal(v.target) then
                memory.tower_hits[e.unit] = {x = v.x, y = v.y, t = time, mobile=true}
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
                    add_zone(memory, v.x, v.y, time, "naval")
                end
            end
            if v ~= nil and a ~= nil and v.category == "citizen" and a.player ~= nil and a.player > 0
                and a.player ~= memory.me and not (memory.allies or {})[a.player] then
                if personality.militia then
                    militia(memory, v, a.player, time)
                    mine_hit(memory, v, a, time)
                elseif humans[a.player] then
                    note_danger(memory, v, e.attacker, time)
                end
            end
        end
    end
end

-- A visible empty tile overrides old reports. In fog a remembered
-- hostile tower can renew a warning, but silence proves nothing.
local function tower_present(memory, t, expiring)
    local tile = ai.tile(t.x, t.y)
    if not tile or not tile.visible then
        if expiring then
            for _, m in ipairs(ai.memory{buildings=true, armed=true, enemy=true, near={t.x,t.y,1}}) do
                if m.x == t.x and m.y == t.y and enemy_guard_tower(memory, m) then
                    return true
                end
            end
        end
        return nil
    end
    local function matches(u)
        if not enemy_guard_tower(memory, u) or u.x ~= t.x or u.y ~= t.y then return false end
        t.id, t.player, t.radius = u.id, u.player, R.tower_radius(u)
        return true
    end
    if matches(ai.unit(t.id)) then return true end
    -- An upgrade can replace the tower's id.
    for _, id in ipairs(ai.seen{enemy = true, category = "building", near = {t.x, t.y, 1}}) do
        if matches(ai.unit(id)) then return true end
    end
    return false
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

-- A single naval volley can kill a whole stand before a damage event
-- reaches us. Move only the local crew, leaving the other cutters at work.
local function cutter(u)
    return u and u.held == "lua" and not u.inside and R.gather_kind(u) == "wood"
end

local function ashore(rm, id, now)
    rm.ashore = rm.ashore or {}
    rm.ashore[id] = now + R.SHORE_REST_MS
    if now >= (rm.shore_after or 0) then rm.shore_after = now + RECALL_MS end
    -- A late inland job cannot postpone the next ordinary rescue.
    rm.shore_next = math.min(now + MILITIA_MS, rm.shore_after)
end

-- The next ship can already be firing at a different crew. Leave
-- a redirected worker three checks to get away or reach a new tree.
local function exposed_cutter(view, rm, u)
    return cutter(u) and (not rm.ashore or not rm.ashore[u.id]
        or view.time >= rm.ashore[u.id] - R.SHORE_REST_MS + RECALL_MS)
end

local function shelter_cutters(view, memory, rm, exposed, ship, blocked)
    local x, y, tx, ty = exposed.x, exposed.y, view.town_x, view.town_y
    if R.d2(x, y, tx, ty) < 6^2 or R.d2(ship.x, ship.y, tx, ty) <= R.d2(x, y, ship.x, ship.y) then return end
    local ids = {}
    for _, id in ipairs(ai.units{category="citizen", near={x, y, 3}}) do
        local u = R.unit(id)
        if not blocked[id] and exposed_cutter(view, rm, u) and near(u, x, y, 3)
                and R.d2(u.x, u.y, tx, ty) >= 5^2 then
            if ai.reach(u.x, u.y, tx, ty) and R.travel_clear(memory, u, {x=tx, y=ty}, "return", true) then
                ids[#ids+1] = id
                if #ids == 4 then break end
            else
                blocked[id] = true
            end
        end
    end
    if #ids == 0 then return end
    -- Between normal rescues, only accept a working tree inland.
    local extra = view.time < (rm.shore_after or 0)
    local home = {}
    for _, id in ipairs(ids) do
        if not (rm.ashore and (rm.ashore[id] or 0) > view.time)
                and R.redirect_cutter(view, memory, R.unit(id), exposed, ship) then
            ashore(rm, id, view.time)
        else
            home[#home+1] = id
        end
    end
    -- False permits the ordinary land watch when no tree was safe.
    if extra then return #home < #ids end
    ids = home
    if #ids == 0 then return true end
    local code, _, sent = R.return_crew(memory, ids, tx, ty)
    -- A partial receipt cannot identify which workers moved. Avoid
    -- sending another order to the same crew during this review.
    if code ~= "ok" or sent ~= #ids then return true end
    for _, id in ipairs(ids) do ashore(rm, id, view.time) end
    print(string.format("classic_lua cutters.evade at=%d,%d home=%d,%d foe=%d crew=%d want=%d stock=%d n=%d ids=%s",
        x, y, tx, ty, ship.id, #rm.lists.wood, rm.wanted.wood, view.stock.wood, sent, table.concat(ids, ",")))
    return true
end

-- Reachability only checks land masses. If the first few tiles of
-- the walk home cross a solid row of trees, the path around it can
-- lead straight into the raid. Check the local trees once per crew.
local function trees_near(x, y)
    local ids = ai.resources{kind="wood", near={x, y, 9}}
    local trees = {}
    if #ids > 0 then
        local pos = ai.get(ids, {"x", "y"})
        for i = 1, #ids do
            if pos.x[i] then trees[pos.x[i] * 65536 + pos.y[i]] = true end
        end
    end
    return trees
end

local function through_trees(trees, u, tx, ty)
    local dx, dy = tx - u.x, ty - u.y
    local steps = math.max(math.abs(dx), math.abs(dy))
    local across = math.abs(dx) > math.abs(dy) and 1 or 65536
    for k = 1, math.min(4, steps) do
        local x = u.x + (k * dx + steps // 2) // steps
        local y = u.y + (k * dy + steps // 2) // steps
        local tile = x * 65536 + y
        if trees[tile] and trees[tile-across] and trees[tile+across] then return true end
    end
end

-- Stay on this side of the trees. Take at most two steps away
-- from the closest visible soldier, using the same offsets as miners.
local function sidestep_cutters(memory, trees, front, foes)
    local threat, nearest
    for _, id in ipairs(foes) do
        local v = R.unit(id)
        if v then
            local dist = R.d2(v.x, v.y, front.x, front.y)
            if not nearest or dist < nearest then threat, nearest = v, dist end
        end
    end
    if not threat then return end
    local bx, by, best = nil, nil, nearest
    for _, step in ipairs(STEPS) do
        local x, y = front.x + step[1], front.y + step[2]
        local d = R.d2(x, y, threat.x, threat.y)
        if d > best and not trees[x * 65536 + y] and not through_trees(trees, front, x, y) then
            local tile = ai.tile(x, y)
            if tile and (tile.continent or 0) > 0 and ai.reach(front.x, front.y, x, y)
                    and R.travel_clear(memory, front, {x=x, y=y}, "return", true) then
                bx, by, best = x, y, d
            end
        end
    end
    return bx, by
end

local function shelter_crew(view, memory, front, foes)
    local x, y, tx, ty = front.x, front.y, view.town_x, view.town_y
    if R.d2(x, y, tx, ty) < 7^2 then return end
    if 4 * #ai.units{category="soldier", armed=true, near={x, y, 8}} >= #foes then return end
    local crew = {}
    for _, id in ipairs(ai.units{category="citizen", near={x, y, 4}}) do
        local u = R.unit(id)
        if cutter(u) and near(u, x, y, 4) then crew[#crew+1] = u end
    end
    if #crew < 4 then return end
    -- Soldiers seen across the trees can be fighting somewhere else.
    -- Count only those within two steps of hitting the stand.
    local ready = 0
    for _, id in ipairs(foes) do
        local u = R.unit(id)
        if u and R.d2(u.x, u.y, x, y) * 10000 <= ((u.range or 0) + 200)^2 then
            ready = ready + 1
            if ready >= 4 then break end
        end
    end
    if ready < 4 then return end
    local trees = trees_near(x, y)
    local blocked = through_trees(trees, front, tx, ty)
    if blocked then
        tx, ty = sidestep_cutters(memory, trees, front, foes)
        if not tx then return end
    end
    -- Keep the short sidestep to one crew. Where a clear path
    -- home exists, take up to six more from this same stand only
    -- if an attacker is also within two steps of hitting them.
    local function exposed(u)
        for _, id in ipairs(foes) do
            local v = R.unit(id)
            if v and R.d2(u.x, u.y, v.x, v.y) * 10000 <= ((v.range or 0) + 200)^2 then return true end
        end
        return false
    end
    local ids, limit = {}, blocked and 6 or 12
    for _, u in ipairs(crew) do
        local close = blocked and near(u, x, y, 1)
        if (close or (not blocked and R.d2(u.x, u.y, tx, ty) >= 5^2))
                and (#ids < 6 or exposed(u))
                and not through_trees(trees, u, tx, ty) and ai.reach(u.x, u.y, tx, ty)
                and R.travel_clear(memory, u, {x=tx, y=ty}, "return", true) then
            ids[#ids+1] = u.id
            if #ids == limit then break end
        end
    end
    if #ids == 0 then return end
    local code, _, sent = R.return_crew(memory, ids, tx, ty)
    if code == "ok" and sent == #ids then
        D.note_cutter_return(memory, x, y)
        print(string.format("classic_lua cutters.pull at=%d,%d to=%d,%d mode=%s n=%d ids=%s foes=%d nearby=%d",
            x, y, tx, ty, blocked and "step" or "home", sent, table.concat(ids, ","), #foes, #crew))
    end
    -- Even a partial receipt can have moved a worker. End this review.
    return true
end

local function wood_watch(view, memory, rm)
    if not view.era or view.era < ERA.copper or memory.t.deathmatch
            or not view.town_x or view.town_x < 0 or view.time % MILITIA_MS >= 1050 or #rm.lists.wood < 4 then
        return
    end
    if not D.home_under_attack(memory) or not D.can_recall_cutters(memory) then return end
    if #ai.seen{enemy=true, category="soldier", armed=true, near={view.town_x, view.town_y, 32}} < 6 then
        return
    end
    -- Check one cutter per four-tile square and send one crew at most.
    local checked = {}
    for _, id in ipairs(rm.lists.wood) do
        local u = R.unit(id)
        if cutter(u) and near(u, view.town_x, view.town_y, 24) then
            local key = (u.x // 4) * 65536 + u.y // 4
            if not checked[key] then
                checked[key] = true
                local foes = ai.seen{enemy=true, category="soldier", armed=true, near={u.x, u.y, 11}}
                if #foes >= 8 and shelter_crew(view, memory, u, foes) then return end
            end
        end
    end
end

local function shore_watch(view, memory, rm)
    if not view.era or view.era < ERA.bronze or view.time % MILITIA_MS >= 1050
            or view.time < (rm.shore_next or rm.shore_after or 0) or not view.town_x or view.town_x < 0
            or not memory.t.personality.naval_flee or memory.t.island or memory.t.planets or memory.t.deathmatch
            or view.stock.wood < R.SHORE_WOOD or #rm.lists.wood < rm.wanted.wood + 8 then return end
    local ships = ai.seen{enemy=true, armed=true, category="ship", near={view.town_x, view.town_y, 48}}
    -- Overlapping crews can include the same worker under several ships.
    -- Every approach leads to the same home tile. A move ends this review,
    -- and the next review starts with a fresh route check.
    local blocked = {}
    for _, id in ipairs(ships) do
        local ship = R.unit(id)
        if ship and (ship.range or 0) > 0 then
            -- Allow a tile and a half for closing during the next check.
            local reach = ship.range + 150
            -- Ignore passing ships whose ordinary shot cannot kill this worker.
            local damage = (ship.attack or 0) * ai.damage(ship.type, "citizen")
            for _, uid in ipairs(ai.units{category="citizen", near={ship.x, ship.y, (reach + 99) // 100}}) do
                local u = R.unit(uid)
                if exposed_cutter(view, rm, u) and (u.hp or 0) > 0 and damage >= u.hp * 100
                        and R.d2(u.x, u.y, ship.x, ship.y) * 10000 <= reach^2 then
                    local sent = shelter_cutters(view, memory, rm, u, ship, blocked)
                    if sent ~= nil then return sent end
                end
            end
        end
    end
end

-- One exposed farm crew can leave a losing fight. Keep the army
-- alarm independent, including when no guarded route is available.
-- The incidents and draw checks are in docs/Ai/CLASSIC_FIELD_SHELTER.md.
local MIN_FARM_CREW, MAX_FARM_CREW = 2, 6
local FARM_RADIUS, GUARD_RADIUS = 4, 16
local FARM_RECALL_MS = 300000
local function shelter_farm(view, memory)
    local mi = memory.militia
    local hit = mi and mi.farm_alarm
    if not hit then return end
    mi.farm_alarm = nil
    if view.time - hit.time >= MILITIA_MS or not D.home_under_attack(memory)
            or not view.town_x or view.town_x < 0 or near(hit, view.town_x, view.town_y, 6)
            or (mi.farm_return and view.time - mi.farm_return < FARM_RECALL_MS) then return end
    -- A missile tower cannot protect the crew from a ground raid.
    local tower, best
    for _, id in ipairs(ai.units{category="building", built=true, near={hit.x, hit.y, GUARD_RADIUS}}) do
        local u = R.unit(id)
        if u and (u.attack or 0) > 0 and u.type:find("^b_guard_tower_") then
            local d = R.d2(hit.x, hit.y, u.x, u.y)
            if d >= FARM_RADIUS^2 and d <= GUARD_RADIUS^2 and (not best or d < best) then
                tower, best = u, d
            end
        end
    end
    if not tower then return end
    local ids = {}
    for _, id in ipairs(ai.units{category="citizen", near={hit.x, hit.y, FARM_RADIUS}, limit=24}) do
        local u = R.unit(id)
        local plot = u and u.action == "gather" and u.target and R.unit(u.target)
        if plot and plot.type == T.C.farm and u.held == "lua" and not u.inside
                and near(u, hit.x, hit.y, FARM_RADIUS) and not near(u, tower.x, tower.y, 2)
                and ai.reach(u.x, u.y, tower.x, tower.y)
                and R.travel_clear(memory, u, tower, "return", true) then
            ids[#ids+1] = id
            if #ids == MAX_FARM_CREW then break end
        end
    end
    -- Leave a lone farmer at work and keep the recall for a crew.
    if #ids < MIN_FARM_CREW then return end
    local code, _, sent = R.return_crew(memory, ids, tower.x, tower.y)
    if code == "ok" and sent == #ids then
        mi.farm_return = view.time
        print(string.format("classic_lua fields.pull at=%d,%d to=%d,%d ids=%s",
            hit.x, hit.y, tower.x, tower.y, table.concat(ids, ",")))
    end
end

-- Review threatened crews before abandoning blocked routes and unworkable hunts.
function M.flee(view, memory)
    end_pursuit(view, memory)
    finish_dodges(view, memory)
    shelter_farm(view, memory)
    local rm = R.state(memory)
    if not shore_watch(view, memory, rm) then wood_watch(view, memory, rm) end
    -- Apply the same tower memory to existing work orders. A safe destination
    -- does not guarantee a safe path or a safe return to the drop site.
    if memory.worker_towers and view.town_x and view.town_x >= 0 then
        local run, chosen = {}, {}
        local gather, build, other = 0, 0, 0
        for k = #memory.worker_towers, 1, -1 do
            local t = memory.worker_towers[k]
            local gone = false
            local expiring = view.time + 10000 >= t.until_ms
            if t.id and view.time >= (t.check_at or 0) and (expiring or view.time < (t.mine_until or 0)) then
                t.check_at = view.time + 10000
                local present = tower_present(memory, t, expiring)
                gone = present == false
                if present and expiring then
                    if not t.held then
                        print(string.format("classic_lua tower.present id=%d at=%d,%d end_ms=%d",
                            t.id, t.x, t.y, t.until_ms))
                        t.held = true
                    end
                    t.until_ms = t.check_at + 10000
                end
            end
            local r = t.radius + 3
            if gone or view.time >= t.until_ms then
                table.remove(memory.worker_towers, k)
            elseif R.d2(view.town_x, view.town_y, t.x, t.y) > r * r and #run < 12 then
                local ids = ai.units{category = "citizen", near = {t.x, t.y, r}}
                for _, id in ipairs(ids) do
                    if #run >= 12 then break end
                    local u = ai.unit(id)
                    -- A builder approaching an untouched field still reports move.
                    local field = memory.field_trips and memory.field_trips[id] and u and u.action == "move"
                    if u and not u.inside and not chosen[id] and (field or u.action == "gather" or u.action == "build"
                        or (u.action == "move" and rm.mine_orders and rm.mine_orders[id])
                        or u.action == "idle" or u.action == "explore")
                        and ai.reach(u.x, u.y, view.town_x, view.town_y) then
                        R.note_mine(memory, t, view.time, id, u)
                        chosen[id] = true
                        run[#run + 1] = id
                        if u.action == "gather" then gather = gather + 1
                        elseif field or u.action == "build" then build = build + 1
                        else other = other + 1 end
                    end
                end
            end
        end
        if #run > 0 then
            leave_tower(memory, run, view.town_x, view.town_y, view.time,
                string.format("classic_lua tower.recall gather=%d build=%d other=%d", gather, build, other))
        end
    end
    -- The engine can carry a crew on to the next animal. Check active
    -- hunts against the same sites that recruiting avoids.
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
            local code = ai.move(leave, view.town_x, view.town_y, {forced = true})
            print(string.format("classic_lua herd.return at=%d,%d result=%s crew=%s",
                view.town_x, view.town_y, code or "missing", table.concat(leave, ",")))
        end
    end
end

return M
