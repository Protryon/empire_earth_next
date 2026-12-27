-- Test-only mine raid on the battle runner's cleared Plains map.
-- The ordinary Classic militia sees only its own units and visible threats.
local R = require("classic_lua.resource")
local policy, spec
local M = {}
function M.configure(settings)
    spec, policy = settings, require(settings.policy)
    return M
end
function M.init()
    ai.reflex{militia=false, danger=false}
end

local function pos(i, j)
    return spec.x + spec.facing * i, spec.y + spec.facing * j
end

local function spawn(name, seat, i, j)
    local x, y = pos(i, j)
    assert(ai.test_spawn(name, x, y, seat), name)
end

local function stage(m, now)
    if m.me ~= 1 then return end
    if not m.ready then
        m.ready = true
        -- A cleared map can allocate neutral unit zero. Zero is also
        -- the absent-target sentinel. Keep it outside the encounter.
        spawn("res_stone_mine", 0, 0, 24)
        spawn("res_gold_mine", 0, 0, 0)
        spawn("b_settlement", spec.owner, 3, 0)
        if spec.tower and spec.tower ~= 0 then
            spawn("b_guard_tower_bronze", spec.owner, spec.tower, spec.tower_y or 5)
        end
        for i = 1, 6 do spawn("citizen", spec.owner, (i-1)%3-1, (i-1)//3*4-2) end
    end
    if not m.attack and now >= 18000 then
        m.attack = true
        for i = 1, spec.initial or 0 do
            spawn(spec.guard, spec.owner, 7, i-1-spec.initial//2)
        end
        for i = 1, spec.count do
            local rank = i-1-spec.count//2
            if spec.count > 6 then
                spawn(spec.raider, 3-spec.owner, -5-(i-1)//5, (i-1)%5-2)
            elseif spec.approach and spec.approach ~= 0 then
                spawn(spec.raider, 3-spec.owner, rank, 6*spec.approach)
            else
                spawn(spec.raider, 3-spec.owner, -5, rank)
            end
        end
    end
    if spec.help > 0 and not m.relief and now >= 18000 + spec.delay then
        m.relief = true
        if (spec.initial or 0) > 0 then
            for i = 1, spec.help - spec.initial do
                spawn(spec.guard, spec.owner, 11+(i-1)//5, (i-1)%5-2)
            end
        else
            for i = 1, spec.help do spawn(spec.guard, spec.owner, 7, i-1-spec.help//2) end
        end
    end
end

-- A small guard responds through Classic's normal worker defense.
-- Once the rest of the guard arrives, send the group to the mine.
local function respond(m, ids, now)
    local group = require("lib.groups")
    if not m.post then
        m.post = {}
        group.init(m.post)
        m.known = {}
    end
    local joined = {}
    for _, id in ipairs(ids) do
        if not m.known[id] then
            local u = assert(ai.unit(id))
            print(string.format("mine.soldier id=%d type=%s x=%d y=%d hp=%d", id, u.type, u.x, u.y, u.hp))
            m.known[id] = true
            joined[#joined+1] = id
            -- The first row spawns seven tiles from the mine and all
            -- reinforcements spawn 11 or more tiles behind it.
            if (u.x-spec.x)*spec.facing >= 10 then m.counter = true end
        end
    end
    if #joined > 0 then
        ai.take(joined)
        ai.stance(joined, 0)
    end
    if not m.counter then return end
    local g = m.guard and m.post.groups[m.guard]
    if not g then
        g = group.create(m.post, {role="army", task="defend", x=spec.x, y=spec.y, radius=10,
            target=3-m.me, home_x=m.town_x, home_y=m.town_y})
        g.mission, g.phase, g.state = 1, "task", "moving"
        group.add(m.post, g, ids)
        m.guard = g.id
    elseif #joined > 0 then
        group.add(m.post, g, joined)
    end
    group.committed = {}
    local fighting = m.militia and m.militia.fight or {}
    for _, id in ipairs(ids) do
        if now < (fighting[id] or 0) then group.committed[id] = true end
    end
    group.step({time=now,town_x=m.town_x,town_y=m.town_y,enemies={}}, m.post, 0, true)
end

local function direct(m, ids, defend, now)
    if #ids == 0 then return end
    if not m.engaged then
        local n = defend and spec.help or spec.count
        assert(#ids == n, "incomplete force")
        for _, id in ipairs(ids) do
            local u = assert(ai.unit(id))
            print(string.format("mine.soldier id=%d type=%s x=%d y=%d hp=%d", id, u.type, u.x, u.y, u.hp))
        end
        ai.take(ids)
        ai.stance(ids, 0)
        if not defend then m.raiders = ids end
        m.engaged = true
    end
    if not defend and spec.formations == 1 then
        local group = require("lib.groups")
        if not m.raid then
            m.raid = {}
            group.init(m.raid)
            local g = group.create(m.raid, {role="army", task="attack", x=spec.x, y=spec.y,
                radius=10, target=spec.owner, home_x=spec.x-10*spec.facing, home_y=spec.y})
            g.mission, g.phase, g.state = 2, "task", "moving"
            group.add(m.raid, g, ids)
        end
        group.committed = {}
        group.step({time=now,town_x=spec.x-10*spec.facing,town_y=spec.y,enemies={}}, m.raid, 0, true)
        return
    end
    -- Keep pursuing the same target until it dies or disappears.
    -- Direct orders focus on citizens. The engine can still acquire
    -- other targets when the crew gets away.
    local targets = ai.seen{enemy=true, category=defend and "soldier" or "citizen"}
    for _, id in ipairs(ids) do
        local u, d, target = ai.unit(id)
        if u and (u.action ~= "attack" or not u.target or not ai.unit(u.target)) then
            for _, tid in ipairs(targets) do
                local t = ai.unit(tid)
                if t then
                    local dist = R.d2(u.x, u.y, t.x, t.y)
                    if not d or dist < d then target, d = tid, dist end
                end
            end
            if target then
                ai.attack({id}, target)
            elseif u.action == "idle" and not defend then
                ai.move({id}, spec.x, spec.y)
            end
        end
    end
end

-- Observe the attacker's actual goal. Consecutive hits miss the
-- time spent chasing a worker who manages to stay out of reach.
local function focus(m, now)
    if not m.raiders or now < (m.next_sample or 0) then return end
    local targets = {}
    for _, id in ipairs(m.raiders) do
        local u = ai.unit(id)
        if u and u.hp > 0 then
            local target = u.action == "attack" and u.target or 0
            targets[#targets+1] = string.format("%d:%d", id, target)
        end
    end
    print("mine.focus targets=" .. table.concat(targets, ","))
    m.next_sample = now + 450
end

local function crew(view, m, soldiers)
    local ids = ai.units{category="citizen"}
    if not m.site then
        local mines = ai.resources{kind="gold"}
        if #ids == 0 then return end
        assert(#ids == 6 and #mines == 1 and mines[1] ~= 0, "incomplete mine crew")
        m.site = mines[1]
        local stores = ai.units{type="b_settlement", built=true}
        assert(#stores == 1, "expected one drop site")
        local store = assert(ai.unit(stores[1]))
        local x, y = pos(3, 0)
        assert(store.x == x and store.y == y, "drop site moved")
        ai.take(ids)
        local site = assert(ai.unit(m.site))
        print(string.format("mine.start mine=%d x=%d y=%d amount=%d store=%d",
            m.site, site.x, site.y, site.amount, store.id))
        if spec.tower and spec.tower ~= 0 then
            local towers = ai.units{type="b_guard_tower_bronze", built=true}
            assert(#towers == 1, "expected one guard tower")
            local tower = ai.unit(towers[1])
            print(string.format("mine.tower id=%d x=%d y=%d range=%d attack=%d",
                tower.id, tower.x, tower.y, tower.range, tower.attack))
        end
        for _, id in ipairs(ids) do
            local u = assert(ai.unit(id))
            print(string.format("mine.miner id=%d x=%d y=%d hp=%d", id, u.x, u.y, u.hp))
            assert(R.send_to_gather(m, id, site))
        end
        m.check = 10000
    end
    local site = assert(ai.unit(m.site))
    local pit, hp, far, near = {}, 0, 0, 0
    local working = 0
    for _, id in ipairs(ids) do
        local u = ai.unit(id)
        local d = R.d2(u.x, u.y, site.x, site.y)
        if u.target == m.site and u.action == "gather" then
            working = working + 1
            if d <= 2 and not u.waiting then pit[#pit+1] = id end
        end
        hp = hp + u.hp
        far = math.max(far, d)
        -- One job in the fixture. Recover idle workers on the normal ten-second clock.
        if view.time >= m.check and u.action == "idle" then
            assert(R.send_to_gather(m, id, site))
        end
    end
    if view.time >= m.check then m.check = m.check + 10000 end
    for _, id in ipairs(soldiers) do
        local u = ai.unit(id)
        if R.d2(u.x, u.y, site.x, site.y) <= 16 then near = near+1 end
    end
    print(string.format("mine.sample alive=%d hp=%d jobs=%d amount=%d far=%d near=%d guards=%d pit=%s",
        #ids, hp, working, site.amount, far, near, #soldiers, table.concat(pit, ",")))
end

local function events(m, now)
    R.begin_step{time=now}
    local hits = ai.events()
    for _, e in ipairs(hits) do
        if e.kind == "attacked" then
            local u = ai.unit(e.unit)
            if u and u.category == "citizen" then
                print(string.format("mine.hit worker=%d attacker=%d stance=%s action=%s from=%s,%s to=%s,%s target=%s",
                    u.id, e.attacker or -1, tostring(u.stance), u.action, u.x, u.y,
                    tostring(u.tx), tostring(u.ty), tostring(u.target)))
            end
        end
    end
    policy.on_events(m, hits, now)
end

function M.step(view, m)
    if not m.me then
        m.me = ai.me()
        print("mine.case token=" .. spec.token .. " policy=" .. spec.policy)
        m.town_x, m.town_y = pos(14, 0)
        m.t = {personality={militia=true, militia_towers=spec.tower and spec.tower ~= 0},
               behavior={mining_limit=6}}
        m.cp = {era=view.era}
        R.state(m)
    end
    stage(m, view.time)
    if m.me == spec.owner then
        local troops = ai.units{category="soldier"}
        events(m, view.time)
        policy.flee({time=view.time, town_x=m.town_x, town_y=m.town_y}, m)
        crew(view, m, troops)
        if (spec.initial or 0) > 0 then
            if #troops > 0 then respond(m, troops, view.time) end
        else
            direct(m, troops, true)
        end
    else
        ai.events()
        direct(m, ai.units{category="soldier"}, false, view.time)
        focus(m, view.time)
    end
    return {}
end

function M.micro(view, m)
    if m.me == spec.owner then events(m, ai.time()) else focus(m, ai.time()) end
end
return M
