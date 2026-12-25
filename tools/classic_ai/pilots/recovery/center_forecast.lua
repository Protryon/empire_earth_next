-- Observer inserted into the reference units.lua by center_forecast.py.
-- Revisit all tied, idle centers without changing which one trains.
local function exit_signals(memory, id)
    local u = ai.unit(id)
    if not u or u.player ~= memory.me or not u.built then return 4 end
    local half = (R.class_of(u.type).size or 0) // 2
    local x, y = u.x + half, u.y + half
    local recent = R.danger_at(memory, x, y)
    local visible = #ai.seen{enemy=true, armed=true, near={x,y,8}, limit=1} > 0
    return (recent and 1 or 0) + (visible and 2 or 0)
end

local function record_exits(memory, check, seconds)
    local values = {}
    for i, id in ipairs(check.centers) do
        values[i] = string.format("%d:%d", id, exit_signals(memory, id))
    end
    print(string.format("classic_lua labor.outlook check=%d count=%d after=%d sites=%s",
        check.id, check.count, seconds, table.concat(values, "/")))
end

local function watch_order(view, memory, um, q, units, count)
    if q.class ~= C.citizen or view.era < ERA.bronze or not M.hire_for_jobs(memory)
        or count < 1 or count >= #units or units[count+1].queue ~= 0 then return end
    -- units still holds the pre-order views. Commands invalidate the cache.
    local ids = {}
    for _, unit in ipairs(units) do
        if unit.queue ~= 0 then break end
        ids[#ids+1] = unit.id
    end
    um.exit_number = (um.exit_number or 0) + 1
    local check = {id=um.exit_number, centers=ids, time=view.time, count=count}
    record_exits(memory, check, 0)
    um.follow_exits = um.follow_exits or {}
    table.insert(um.follow_exits, check)
end

local function revisit_orders(view, memory, um)
    local queue = um.follow_exits
    if not queue then return end
    for i = #queue, 1, -1 do
        local check = queue[i]
        local elapsed = view.time - check.time
        if not check.observed and elapsed >= 26000 then
            record_exits(memory, check, 26)
            check.observed = true
        end
        if elapsed >= 60000 then
            record_exits(memory, check, 60)
            table.remove(queue, i)
        end
    end
end
