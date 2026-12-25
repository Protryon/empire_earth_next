-- Experimental orders for the battle harness only. Assign the same
-- mounted detachment in the direct and late flank arms. Early orders
-- can see only the approach and might never encounter a siege weapon.
local R = require("classic_lua.resource")
local W = {}
local mounted = {[14]=true, [15]=true, [19]=true, [41]=true}

local function contacts(x, y)
    local guns, sx, sy, n = {}, 0, 0, 0
    for _, id in ipairs(ai.seen{enemy=true, armed=true, near={x,y,22}}) do
        local u = R.unit(id)
        if u and not u.inside and u.category ~= "building" and ai.reach(x,y,u.x,u.y) then
            local k = R.class_of(u.type).ai_kind
            if (k == 0x10 or k == 0x14) and (u.range or 0) >= 300 then
                guns[#guns+1] = u
            end
            sx, sy, n = sx+u.x, sy+u.y, n+1
        end
    end
    return guns, n >= 3 and {x=sx//n,y=sy//n} or nil
end

local function closest(guns, x, y, rider)
    local best, score
    for _, gun in ipairs(guns) do
        local d = R.d2(x, y, gun.x, gun.y)
        if (not score or d < score or (d == score and gun.id < best.id))
                and (not rider or (ai.can_hurt(rider.type, gun.type) and ai.reach(x,y,gun.x,gun.y))) then
            best, score = gun, d
        end
    end
    return best
end

local function launch(now, m, aim, policy)
    local dx, dy = aim.x-m.hx, aim.y-m.hy
    local len = math.max(1, math.sqrt(dx*dx+dy*dy))
    local list = {}
    for _, id in ipairs(m.ids) do
        local u = R.unit(id)
        if u and not u.inside and (u.speed or 0) > 0 and mounted[R.class_of(u.type).family]
                and (not aim.id or ai.can_hurt(u.type, aim.type)) and ai.reach(u.x,u.y,aim.x,aim.y) then
            list[#list+1] = {id=id, side=dx*(u.y-m.hy)-dy*(u.x-m.hx)}
        end
    end
    -- Prefer the outside files. The center stays with the towers.
    table.sort(list, function(a,b)
        if math.abs(a.side) ~= math.abs(b.side) then return math.abs(a.side) > math.abs(b.side) end
        return a.id < b.id
    end)
    m.wing = {}
    local lead = list[1] and list[1].side or 0
    local n = math.min(6, #list)
    if policy == "both" and n > 1 then
        -- Preserve selection. Sort just the detachment by signed offset
        -- and send at most half (rounded up) to either side.
        local sorted = {}
        for i = 1,n do sorted[i] = list[i] end
        table.sort(sorted, function(a,b)
            if a.side ~= b.side then return a.side < b.side end
            return a.id < b.id
        end)
        for i, f in ipairs(sorted) do f.assigned = i <= n//2 and -1 or 1 end
    end
    for i = 1, n do
        local f = list[i]
        local u = R.unit(f.id)
        local single = policy == "flank" or policy == "wing"
        local side = f.assigned or ((single and lead or f.side) >= 0 and 1 or -1)
        local x, y, advance, offset = aim.x, aim.y, 0, 6*side
        if not aim.id then
            -- Stage on the first visible advance. Compare a central
            -- reserve with holding the same riders off to either side.
            x, y, advance, offset = m.hx, m.hy, 3, 7*side
            if policy == "reserve" then advance, offset = -1, 0 end
        end
        x, y = x+math.floor(0.5+(dx*advance-dy*offset)/len), y+math.floor(0.5+(dy*advance+dx*offset)/len)
        local move = policy ~= "focus" and len >= 5 and ai.reach(u.x,u.y,x,y)
            and ai.reach(x,y,aim.x,aim.y) and ai.move({u.id},x,y,{forced=true}) == "ok"
        m.wing[i] = {id=f.id, x=x, y=y, moving=move, deadline=now+14000}
        print(string.format("battle.rider id=%d target=%d side=%d", f.id, aim.id or 0, move and offset ~= 0 and side or 0))
    end
end

function W.step(view, m, policy, busy)
    local guns, enemy = contacts(m.hx, m.hy)
    if not m.wing then
        if policy == "reserve" or policy == "wing" or policy == "split" or policy == "both" then
            if not enemy then return end
            launch(view.time, m, enemy, policy)
            m.waiting = view.time+20000
        else
            local gun = closest(guns, m.hx, m.hy)
            if not gun then return end
            launch(view.time, m, gun, policy)
        end
    end
    if m.waiting and (#guns > 0 or view.time >= m.waiting) then
        for _, f in ipairs(m.wing) do f.moving = false end
        m.waiting = nil
    end
    for _, f in ipairs(m.wing) do
        local u = R.unit(f.id)
        if u and not u.inside then
            local gun = closest(guns, u.x, u.y, u)
            if m.waiting or (f.moving and view.time < f.deadline and R.d2(u.x,u.y,f.x,f.y) > 4
                    and (not gun or R.d2(u.x,u.y,gun.x,gun.y) > 4)) then
                busy[f.id] = true
            else
                f.moving = false
                if gun then
                    if u.action == "attack" and u.target == gun.id or ai.attack({u.id}, gun.id) == "ok" then
                        busy[f.id] = true
                    end
                end
            end
        end
    end
end

return W
