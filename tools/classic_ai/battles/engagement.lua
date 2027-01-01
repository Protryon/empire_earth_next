-- A test-only, two-seat fight. Only deployment can see the map or spawn
-- units. Tactics have the normal fogged view and own-unit events.
local G = require("lib.groups")
local A = require("classic_lua.army")
local S = require("classic_lua.siege")
local Militia = require("classic_lua.militia")
local R = require("classic_lua.resource")
local spec, reserves
local M = {}

-- Each seat has its own Lua state. The batch manifest gives each case
-- a separate entry point because loaded modules are cached by the host.
function M.configure(settings)
    spec, reserves = settings, nil
    return M
end

function M.init()
    ai.reflex{militia = false, danger = false}
end

local function land(x, y)
    local t = ai.test_tile(x, y)
    return t and t.continent > 0 and t.terrain ~= 1 and t.terrain ~= 9
        and t.terrain ~= 10 and t.terrain ~= 12 and t.continent
end

-- Both deployments, the lane between them, and breathing room from
-- unrelated towns. Try a translation before changing the orientation.
local function site()
    local a, b = ai.test_town(1)
    local c, d = ai.test_town(2)
    local map = ai.map()
    local function valid(x, y, dx, dy)
        local region = land(x, y)
        if not region then return false end
        local function check(i, j)
            local u, v = x+i*dx-j*dy, y+i*dy+j*dx
            return (a-u)^2+(b-v)^2 >= 18^2 and (c-u)^2+(d-v)^2 >= 18^2 and land(u,v) == region
        end
        for i = -spec.gap//2, (spec.gap+1)//2 do
            if not check(i, 0) then return false end
        end
        for i = 1, spec.retreat_tiles or 0 do
            if not check(-spec.facing * (spec.gap//2 + i), 0) then return false end
        end
        if spec.footprint then
            for _, p in ipairs(spec.footprint) do
                if not check(p[1], p[2]) then return false end
            end
        else
            for _, p in ipairs(spec.units) do
                if not check(p[3], p[4]) then return false end
            end
        end
        return true
    end
    for _, axis in ipairs({{1,0}, {0,1}}) do
        for _, delta in ipairs({{0,0}, {0,7}, {0,-7}, {7,0}, {-7,0}, {8,8}, {-8,-8},
                {-8,8}, {8,-8}, {0,15}, {0,-15}, {15,0}, {-15,0}, {16,16}, {-16,-16}}) do
            local x, y = map.width//2+delta[1], map.height//2+delta[2]
            if valid(x,y,axis[1],axis[2]) then return x,y,axis[1],axis[2] end
        end
    end
end

local function deploy(m)
    local x, y, dx, dy = site()
    if not x then
        print("battle.skip reason=terrain")
        m.skip = true
        return
    end
    m.x,m.y,m.dx,m.dy = x,y,dx,dy
    print(string.format("battle.site x=%d y=%d dx=%d dy=%d token=%s", x,y,dx,dy,spec.token))
    for _, p in ipairs(spec.units) do
        local u, v = x+p[3]*dx-p[4]*dy, y+p[3]*dy+p[4]*dx
        if (p[5] or 0) > 0 then
            if m.me == p[1] then
                reserves = reserves or {}
                reserves[#reserves+1] = {kind=p[2], x=u, y=v, at=p[5]}
            end
        elseif spec.guard_upgrades and p[1] == spec.attacker then
            -- Give the defenders time to finish the queue before any
            -- artillery can acquire the barracks on its own.
            if m.me == 1 then
                m.late = m.late or {}
                m.late[#m.late+1] = {kind=p[2], x=u, y=v}
            end
        elseif m.me == 1 then
            assert(ai.test_spawn(p[2], u, v, p[1]), "failed to spawn " .. p[2])
        end
    end
end

local function announce(u, at)
    print(string.format("battle.unit id=%d type=%s x=%d y=%d hp=%d max=%d range=%d attack=%d", u.id,u.type,
        u.x,u.y,u.hp,u.hp_max,u.range,u.attack or 0) .. (at and (" due=" .. at) or ""))
end

local function enlist(m)
    local army = {}
    local all = {}
    for _, id in ipairs(ai.units{type=spec.types}) do
        local u = assert(ai.unit(id))
        assert(u.player == m.me and u.built, "incomplete deployment")
        announce(u)
        all[#all+1] = id
        if u.type == "citizen" then
            m.crew = m.crew or {}
            m.crew[#m.crew+1] = id
        elseif u.category ~= "building" then
            army[#army+1] = id
        end
    end
    if #army > 0 then ai.take(army) end
    if m.crew then ai.take(m.crew) end
    m.ids, m.all = army, all
    if spec.guard_upgrades and m.me ~= spec.attacker then
        -- Spend the same amount on the Phalanx line whether or not
        -- part of the replacement budget went to a mounted reserve.
        m.line = {}
        for _, id in ipairs(army) do
            if ai.unit(id).type == "inf04_phalanx" then m.line[#m.line+1] = id end
        end
        local who = assert(m.line[1])
        local plan = spec.guard_upgrades == "line" and {1,1,9,9,14}
            or spec.guard_upgrades == "attack" and {1,1} or {}
        for _, attribute in ipairs(plan) do
            local result = ai.improve(who, attribute)
            assert(result == "ok", "guard improvement refused " .. attribute .. " " .. tostring(result))
        end
    end
    m.sign = (m.me == spec.attacker and 1 or -1) * spec.facing
    m.along = m.sign * (spec.gap//2)
    m.gx, m.gy = m.x + m.dx*m.along, m.y + m.dy*m.along
    m.hx, m.hy = m.x - m.dx*m.along, m.y - m.dy*m.along
    if m.me == spec.attacker then
        m.gx, m.gy = m.gx+m.dx*m.sign*spec.behind, m.gy+m.dy*m.sign*spec.behind
    end
end

-- Keep the same citizens in the idle control. In a repair case,
-- focus on one damaged tower until it falls or is restored. Orders
-- use the defender's own resources and normal worker movement.
local function mend(view, m)
    local t = m.tower and ai.unit(m.tower)
    if t and t.hp > 0 and t.hp < t.hp_max then
        if view.time < m.check_crew then return end
    else
        m.tower, t = nil, nil
        for _, id in ipairs(m.all) do
            local u = ai.unit(id)
            if u and u.type:find("^b_guard_tower_") and u.hp > 0 and u.hp < u.hp_max
                    and (not t or u.hp < t.hp) then t = u end
        end
    end
    if not t then return end
    local workers = {}
    for _, id in ipairs(m.crew) do
        local u = ai.unit(id)
        if u and u.hp > 0 and u.action ~= "build" then workers[#workers+1] = id end
    end
    m.tower, m.check_crew = t.id, view.time + 10000
    if #workers > 0 and ai.repair(workers, t.id) == "ok" then
        print(string.format("battle.repair tower=%d hp=%d n=%d", t.id, t.hp, #workers))
    end
end

-- Create only the soldiers due now. The policy receives no information
-- about the size or timing of future reinforcements.
local function arrive(view, m)
    if not reserves or reserves[1].at > view.time then return end
    local seen, joined = {}, {}
    for _, id in ipairs(m.all) do seen[id] = true end
    for _, p in ipairs(reserves) do
        if p.at > view.time then break end
        if not p.sent then
            assert(ai.test_spawn(p.kind, p.x, p.y, m.me), "failed reinforcement")
            p.sent = true
        end
    end
    for _, id in ipairs(ai.units{type=spec.types}) do
        if not seen[id] then
            local u = assert(ai.unit(id))
            local found
            for i, p in ipairs(reserves) do
                if p.sent and u.type == p.kind and u.x == p.x and u.y == p.y then
                    found = table.remove(reserves, i)
                    break
                end
            end
            assert(found and u.player == m.me and u.built,
                string.format("unexpected reinforcement id=%d type=%s at=%d,%d", u.id, u.type, u.x, u.y))
            announce(u, found.at)
            m.all[#m.all+1] = id
            joined[#joined+1] = id
        end
    end
    if #reserves == 0 then reserves = nil end
    if #joined == 0 then return end
    local g = m.group and m.army.groups[m.group]
    if g then
        G.add(m.army, g, joined)
    else
        -- The previous guard group may already have been wiped out.
        m.group, m.ids = nil, joined
    end
end

-- Reproduce a player selecting all of the infantry and sending them
-- after the same visible siege unit. Return to ordinary defense if
-- contact is lost. The order never uses the hidden starting roster.
local function charge_gun(m)
    local weapons = require("lib.tactics").SIEGE
    local target, best
    for _, id in ipairs(ai.seen{enemy=true, armed=true, near={m.hx, m.hy, 24}}) do
        local u = ai.unit(id)
        if u and weapons[u.type] and not u.inside then
            local d = id == m.mark and -1 or (u.x-m.hx)^2 + (u.y-m.hy)^2
            if not best or d < best or (d == best and id < target) then
                target, best = id, d
            end
        end
    end
    m.mark = target
    if not target then return end
    local send = {}
    for _, id in ipairs(m.ids) do
        local u = ai.unit(id)
        if u and u.hp > 0 and u.player == m.me and not u.inside then
            if u.action == "attack" and u.target == target then
                G.committed[id] = true
            else
                send[#send+1] = id
            end
        end
    end
    if #send > 0 and ai.attack(send, target) == "ok" then
        for _, id in ipairs(send) do G.committed[id] = true end
        print(string.format("classic_lua test.charge gun=%d n=%d", target, #send))
    end
end

local function group(view, m, policy)
    local orders = policy == "groups" and require("trial_groups") or G
    local attack = policy == "classic" or policy == "rush" or policy == "pilot" or policy == "groups"
    if spec.raid and attack then
        -- Use Classic's actual land raid lifecycle. There is no pool at
        -- home to accept survivors or start another party in this fixture.
        if not m.group then
            local back = (spec.retreat_tiles or 0) * m.sign
            local home = {town_x=m.hx-m.dx*back, town_y=m.hy-m.dy*back, time=view.time,
                          era=view.era, epoch=view.epoch}
            local target = {player=3-m.me, town_x=m.gx, town_y=m.gy}
            A.send_raid(home, m, {units={}}, m.ids, target, nil, m.gx, m.gy)
            m.group = G.role(m.army, "raid").id
            m.raid_check = view.time + A.RAID.check_ms
        elseif view.time >= m.raid_check then
            m.raid_check = view.time + A.RAID.check_ms
            local g = G.get(m.army, m.group)
            if not g or A.follow_raid(view, m, g) then return end
        end
    elseif not m.group then
        local hold = not attack
        local g = orders.create(m.army, {role="army", task=hold and "defend" or "attack",
            x=hold and m.hx or m.gx, y=hold and m.hy or m.gy, radius=10, target=3-m.me,
            home_x=m.hx, home_y=m.hy})
        g.mission, g.phase, g.state = hold and 1 or 2, "task", "moving"
        orders.add(m.army, g, m.ids)
        m.group = g.id
    end
    -- The stock siege helpers import lib.groups. Keep their reservations
    -- visible to the attacking controller during the same command pass.
    G.committed = {}
    orders.committed = G.committed
    if policy == "hunt" or policy == "trial" then
        -- Use Classic's real anti-siege orders at the outpost. This
        -- fixture controls all reinforcements, so offer no recruitment options.
        R.begin_step(view)
        local guard = policy == "hunt" and Militia or require("trial_militia")
        guard.counter_siege({time=view.time, epoch=view.epoch, era=view.era, town_x=m.hx, town_y=m.hy, costs={}}, m)
        local fighting = m.militia and m.militia.fight or {}
        for _, id in ipairs(ai.keys(fighting)) do
            if view.time < fighting[id] then G.committed[id] = true end
        end
    elseif policy == "charge_gun" then
        charge_gun(m)
    elseif not attack and policy ~= "defend" and policy ~= "hold_trial" then
        R.begin_step(view)
        require("wings").step(view, m, policy, G.committed)
    end
    local siege = policy == "pilot" and require("trial_siege") or S
    if policy == "hold_trial" then siege = require("trial_guard_siege") end
    orders.step(view, m.army, 0, true, policy ~= "rush" and siege)
end

-- A head-to-head test buys range for each side independently. Keep
-- both groups out of combat until their live stats can be compared.
local function counterbattery(view, m)
    if m.active then return end
    if not m.guns then
        m.guns = ai.units{type="gun_siege04_catapult"}
        local levels = spec.gun_levels[m.me == spec.attacker and 1 or 2]
        for _ = 1, levels do
            assert(ai.improve(m.guns[1], 11) == "ok", "catapult range refused")
        end
    end
    -- Range takes 60 then 75 seconds. Include the first enlistment
    -- and a few player steps for the queue to finish on both sides.
    if view.time >= 140000 then
        local range = ai.unit(m.guns[1]).range
        for _, id in ipairs(m.guns) do assert(ai.unit(id).range == range) end
        print(string.format("battle.duel n=%d range=%d", #m.guns, range))
        m.guns = nil
    end
end

-- All four arms get the same assembly time. The early order should
-- take effect before release, the late one during the engagement.
local function battery(view, m)
    if m.active then return end
    local arm = spec.range_trial
    local launch = view.time >= 65000
    if m.me ~= spec.attacker then
        if spec.tower_range and not m.paid then
            local id = ai.units{type="b_guard_tower_bronze"}[1]
            local stone = ai.stock().stone
            assert(ai.improve(id, 11) == "ok", "tower range refused")
            print(string.format("battle.defense id=%d stone=%d", id, stone - ai.stock().stone))
            m.paid = true
        end
        if launch and spec.tower_range then
            local towers = ai.units{type="b_guard_tower_bronze"}
            local range = ai.unit(towers[1]).range
            for _, id in ipairs(towers) do assert(ai.unit(id).range == range) end
            print(string.format("battle.towers n=%d range=%d", #towers, range))
        end
        return
    end
    if arm == "attack" and (not m.paid or launch) then
        local foot = ai.units{type="inf04_phalanx"}
        if not m.paid then
            local before = ai.stock()
            assert(ai.improve(foot[1], 1) == "ok", "Phalanx attack refused")
            local after = ai.stock()
            print(string.format("battle.blades id=%d food=%d iron=%d", foot[1],
                before.food - after.food, before.iron - after.iron))
            m.paid = true
        end
        if launch then
            local attack = ai.unit(foot[1]).attack
            for _, id in ipairs(foot) do assert(ai.unit(id).attack == attack) end
            print(string.format("battle.escort n=%d attack=%d", #foot, attack))
        end
    end
    if not launch and (arm ~= "ready" or m.paid) then return end
    local guns = ai.units{type="gun_siege04_catapult"}
    if not m.paid and (arm == "ready" or arm == "late") then
        local before = ai.stock()
        assert(ai.improve(guns[1], 11) == "ok", "catapult range refused")
        local after = ai.stock()
        print(string.format("battle.paid id=%d wood=%d gold=%d", guns[1],
            before.wood - after.wood, before.gold - after.gold))
        m.paid = true
    end
    if launch then
        local range = ai.unit(guns[1]).range
        for _, id in ipairs(guns) do assert(ai.unit(id).range == range) end
        print(string.format("battle.battery n=%d range=%d", #guns, range))
    end
end

-- Give the two targets exactly the same approach. At the first
-- endpoint one stops and the other crosses the tower's line of fire.
local function cross(view, m, policy)
    local u = ai.unit(m.ids[1])
    if not u or u.hp <= 0 then return end
    if not m.leg then
        ai.stance(m.ids, 1)
        m.leg = -2
    end
    local ax, ay = m.gx - m.dx*m.sign*3, m.gy - m.dy*m.sign*3
    local tx, ty = ax - m.dy*m.leg, ay + m.dx*m.leg
    if u.x == tx and u.y == ty then
        if not m.cross then
            m.cross = view.time
            print("battle.cross type=" .. u.type)
        end
        if policy == "tower_cross" then m.leg = -m.leg end
        tx, ty = ax - m.dy*m.leg, ay + m.dx*m.leg
    end
    if m.lastx ~= tx or m.lasty ~= ty then
        assert(ai.move(m.ids, tx, ty, {forced=true}) == "ok", "tower lane order refused")
        m.lastx, m.lasty = tx, ty
    end
    print(string.format("battle.motion x=%d y=%d hp=%d action=%s",u.x,u.y,u.hp,u.action))
end

function M.step(view, m)
    if not m.me then
        m.me = ai.me()
        deploy(m)
        return {}
    end
    if m.skip then return {} end
    if spec.guard_upgrades then
        if view.time < 300000 then
            if m.me ~= spec.attacker and not m.ids then enlist(m) end
            return {}
        end
        if m.late then
            for _, u in ipairs(m.late) do
                assert(ai.test_spawn(u.kind, u.x, u.y, spec.attacker), "failed to deploy " .. u.kind)
            end
            m.late = nil
        end
        if view.time < 301000 then return {} end
    end
    if not m.ids then enlist(m) end
    A.on_events(view, m, ai.events())
    if spec.range_trial then battery(view, m) end
    if spec.gun_levels then counterbattery(view, m) end
    if view.time < (spec.gun_levels and 140000 or spec.range_trial and 65000 or spec.guard_upgrades and 303000 or 3000) then
        return {}
    end
    arrive(view, m)
    local policy = spec.orders[m.me]
    if not m.active then
        if spec.guard_upgrades and m.me ~= spec.attacker then
            local first = ai.unit(m.line[1])
            for _, id in ipairs(m.line) do
                local u = ai.unit(id)
                assert(u.attack == first.attack and u.hp_max == first.hp_max
                    and u.speed == first.speed and u.hp == u.hp_max, "inconsistent guard upgrades")
            end
            print(string.format("classic_lua test.equipment hp=%d max=%d attack=%d speed=%d n=%d",
                first.hp, first.hp_max, first.attack, first.speed, #m.line))
        end
        print("battle.go policy=" .. policy)
        m.active = true
    end
    if spec.repair and m.crew then mend(view, m) end
    if policy == "tower_stop" or policy == "tower_cross" then
        cross(view, m, policy)
    elseif #m.ids > 0 then
        group(view, m, policy)
    end
    if not m.pulse or view.time >= m.pulse then
        local alive = {}
        for _, id in ipairs(m.all) do
            local u = ai.unit(id)
            if u and u.hp > 0 then
                alive[#alive+1] = string.format("%d:%d:%d:%d", id,u.hp,u.x,u.y)
            end
        end
        -- The host limits each print to 400 bytes. Include the number of
        -- survivors so a lost or truncated line invalidates the observation.
        for i = 1, math.max(1, #alive), 10 do
            print(string.format("battle.live total=%d units=%s", #alive,
                table.concat(alive, ",", i, math.min(i+9, #alive))))
        end
        m.pulse = view.time + 5000
    end
    return {}
end

function M.micro() return {} end
return M
