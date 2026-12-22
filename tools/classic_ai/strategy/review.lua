-- Benchmark only. Inserted in the acting seat's army.lua by review.py.
-- The first eligible decision after a verified checkpoint is the whole trial.
-- The module is loaded afresh for each branch. No network or hidden roster.
local requested = "classic"
local reviewed = false

-- Nearby workers and stragglers are different from a remembered town.
-- Sample visible land units, skipping positions covered by known towers.
local function exposed(view, player)
    local ids = ai.seen{player = player, near = {view.town_x, view.town_y, 1000}, limit = 128}
    local cols = ai.get(ids, {"category", "x", "y"})
    local tried = 0
    for i = 1, #ids do
        local k, x, y = cols.category[i], cols.x[i], cols.y[i]
        if x and (k == "citizen" or k == "soldier" or k == "priest" or k == "hero") then
            local covered = false
            for _, b in ipairs(ai.memory{player = player, buildings = true, near = {x, y, 24}}) do
                local c = ai.class(b.type)
                if c and (c.attack or 0) > 0 and d2(b.x, b.y, x, y) <= ((c.range or 0) // 100 + 2)^2 then
                    covered = true
                    break
                end
            end
            if not covered and ai.reach(view.town_x, view.town_y, x, y) then
                return x, y, k == "citizen"
            end
            tried = tried + 1
            if tried >= 12 then break end
        end
    end
end

local function review(view, a, e, x, y, ids, ready)
    -- Observe one real launch decision, after the ordinary cooldown, target
    -- and era checks. The reserve must leave enough for a town assault.
    local keep = math.max(12, #ids // 4)
    local send = math.min(M.PUSH.max, #ids - keep)
    if reviewed or view.epoch < 3 or #view.enemies ~= 1 or send < M.PUSH.min then return false end
    reviewed = true
    local sx, sy, worker = exposed(view, e.player)
    local raid = G.role(a, "raid")
    -- Classic checks the full reserve before sending only its first few soldiers.
    -- Give the reviewer the strength that would actually leave home.
    local soldiers = ai.get(ids, {"hp", "attack"})
    local function force(n)
        local strength = 0
        for i = 1, n do
            strength = strength + (soldiers.hp[i] or 0) * (soldiers.attack[i] or 0)
        end
        return strength
    end
    local towers = {}
    if x then
        for _, m in ipairs(ai.memory{player = e.player, buildings = true, near = {x, y, M.PUSH.town_r}}) do
            towers[#towers + 1] = {type = m.type, hp = m.hp, building = true}
        end
    end
    -- cp.citizen_damaged can stay set throughout a distant fight. Look
    -- for recent attacks on workers, including those outside the home radius.
    local hurt = false
    for _, id in ipairs(ai.keys(a.hits)) do
        if view.time - a.hits[id].t <= 30000 then
            hurt = true
            break
        end
    end
    local actions = {"classic", "reserve"}
    if view.threat_strength == 0 and not hurt then
        actions[#actions + 1] = "press"
        if sx then actions[#actions + 1] = "sweep" end
    end

    local function distance(tx, ty)
        if not tx then return -1 end
        return math.floor(math.sqrt(d2(tx, ty, view.town_x, view.town_y)))
    end
    local stock = view.stock
    print(string.format("classic_lua review.state epoch=%d citizens=%d food=%d wood=%d gold=%d iron=%d stone=%d army=%d strength=%d ready=%d ready_strength=%d raid=%d threat=%d hurt=%d",
        view.epoch, view.citizens, stock.food, stock.wood, stock.gold, stock.iron, stock.stone, view.army_count,
        view.army_strength, #ids, ready, raid and #raid.units or 0, view.threat_strength, hurt and 1 or 0))
    print(string.format("classic_lua review.target enemy_epoch=%d seen_army=%d seen_strength=%d seen_workers=%d town_distance=%d town_defense=%d exposed_distance=%d exposed_worker=%d choices=%s",
        e.epoch, e.seen_army, e.seen_strength, e.citizens_seen, distance(x, y), foe_strength(towers, M.PUSH.tower_k),
        distance(sx, sy), worker and 1 or 0, table.concat(actions, ",")))
    print(string.format("classic_lua review.force press_count=%d press_strength=%d sweep_count=%d sweep_strength=%d",
        send, force(send), 10, force(10)))

    local choice = "classic"
    for _, opt in ipairs(actions) do
        if opt == requested then choice = opt end
    end
    if choice == "reserve" then
        a.next_push = math.max(a.next_push or 0, view.time + 180000)
        a.next_raid = math.max(a.next_raid or 0, view.time + 180000)
    elseif choice == "press" or choice == "sweep" then
        if choice == "sweep" then
            x, y, send = sx, sy, 10
        end
        local take = {}
        for i = 1, send do take[i] = ids[i] end
        local g = G.create(a, {task = "push", role = "push", target = e.player, x = x, y = y,
            home_x = view.town_x, home_y = view.town_y})
        G.add(a, g, take)
        g.route, g.route_avoid = true, RAID_ROUTE_AVOID
        g.cover_max = choice == "press" and 1 or 0
        -- Keep the selected destination for the approach instead of immediately
        -- replacing it with a remembered building near the departing soldiers.
        g.place_t = view.time + 90000
        local strength = force(send)
        g.push_n, g.push_sent, g.push_str = send, view.time, strength
        a.push_hold, a.push_judge_t = true, view.time
        print(string.format("classic_lua review.orders group=%d sent=%d strength=%d at=%d,%d", g.id, send, strength, x, y))
    end
    print(string.format("classic_lua review.result requested=%s applied=%s", requested, choice))
    return choice ~= "classic"
end
