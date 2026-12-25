-- A raid on four working mines. Only the test attacker knows whether
-- it will stay, fall back locally or run to a distant tower.
local R = require("classic_lua.resource")
local M = {}
local spec, policy

function M.configure(settings)
    spec, policy = settings, require(settings.policy)
    return M
end

function M.init()
    ai.reflex{militia=false, danger=false}
end

local function pos(i, j)
    return spec.x + spec.facing*i, spec.y + spec.facing*j
end

local function spawn(name, player, i, j)
    local x, y = pos(i,j)
    assert(ai.test_spawn(name,x,y,player), name)
end

local function stage(m, now)
    if m.me ~= 1 then return end
    if not m.ready then
        m.ready = true
        spawn("res_stone_mine",0,0,24)
        for j = -6,6,4 do
            spawn("res_gold_mine",0,0,j)
            spawn("b_settlement",spec.owner,3,j)
            for i=-1,1 do
                spawn("citizen",spec.owner,i,j-1)
                spawn("citizen",spec.owner,i,j+1)
            end
        end
        spawn("b_guard_tower_paleo",3-spec.owner,-35,0)
    end
    if not m.spawned and now >= 18000 then
        m.spawned = true
        for i=1,spec.count do spawn(spec.raider,3-spec.owner,-4,i-1-spec.count//2) end
    end
end

local function command(m, now)
    local ids = ai.units{type=spec.raider}
    if #ids == 0 then return end
    if not m.sent then
        assert(#ids == spec.count, "missing raiders")
        ai.take(ids)
        ai.stance(ids,0)
        for _, id in ipairs(ids) do
            local u = assert(ai.unit(id))
            print(string.format("chase.raider id=%d type=%s x=%d y=%d",id,u.type,u.x,u.y))
        end
        m.sent = true
    end
    if spec.pull > 0 and now >= 27000 then
        if not m.left then
            local x,y = pos(-spec.pull,0)
            local code,_,n = ai.move(ids,x,y,{forced=true})
            assert(code == "ok" and n == #ids,"raider move failed")
            print(string.format("chase.pull n=%d x=%d y=%d",n,x,y))
            m.left = true
        end
        return
    end
    local targets = ai.seen{enemy=true,category="citizen"}
    for _,id in ipairs(ids) do
        local u = ai.unit(id)
        if u.action ~= "attack" or not u.target or not ai.unit(u.target) then
            local best, target
            for _,tid in ipairs(targets) do
                local worker = ai.unit(tid)
                if worker then
                    local d = R.d2(worker.x,worker.y,u.x,u.y)
                    if not best or d < best then best,target = d,tid end
                end
            end
            if target then ai.attack({id},target)
            else ai.move({id},spec.x,spec.y) end
        end
    end
end

local function harvest(m, now)
    local ids = ai.units{category="citizen"}
    if not m.sites then
        if #ids == 0 then return end
        m.sites, m.assignment, m.check = ai.resources{kind="gold"}, {}, 10000
        assert(#ids==24 and #m.sites==4, "missing workers or gold")
        ai.take(ids)
        for _, id in ipairs(ids) do
            local u, best, claim = ai.unit(id)
            for _, site in ipairs(m.sites) do
                local a = ai.unit(site)
                local d = R.d2(a.x,a.y,u.x,u.y)
                if not best or d < best then best,claim = d,site end
            end
            m.assignment[id] = claim
            print(string.format("chase.worker id=%d site=%d x=%d y=%d",id,claim,u.x,u.y))
            assert(R.send_to_gather(m,id,ai.unit(claim)))
        end
    end
    local jobs, fighting, far, amount = 0,0,0,0
    for _, site in ipairs(m.sites) do amount = amount + ai.unit(site).amount end
    for _, id in ipairs(ids) do
        local u, claim = ai.unit(id), m.assignment[id]
        if u.action == "gather" and u.target == claim then jobs = jobs + 1 end
        if u.action == "attack" then fighting = fighting + 1 end
        if R.d2(u.x,u.y,spec.x,spec.y)>15*15 then far=far+1 end
        if u.action == "idle" and now >= m.check then
            assert(R.send_to_gather(m,id,ai.unit(claim)))
        end
    end
    if now >= m.check then m.check=now+10000 end
    print(string.format("chase.sample alive=%d working=%d fighting=%d far=%d amount=%d",
        #ids,jobs,fighting,far,amount))
end

local function events(m,now)
    R.begin_step{time=now}
    policy.on_events(m,ai.events(),now)
end

function M.step(view,m)
    if not m.me then
        m.me = ai.me()
        m.town_x,m.town_y = pos(3,0)
        m.t = {personality={militia=true},behavior={mining_limit=6}}
        m.cp = {era=view.era,epoch=view.epoch}
        R.state(m)
        print("chase.case token=" .. spec.token .. " policy=" .. spec.policy)
    end
    stage(m,view.time)
    if m.me == spec.owner then
        events(m,view.time)
        policy.flee({time=view.time,town_x=m.town_x,town_y=m.town_y},m)
        harvest(m,view.time)
    else
        ai.events()
        command(m,view.time)
    end
    return {}
end

function M.micro(view,m)
    if m.me == spec.owner then events(m,ai.time()) end
end

return M
