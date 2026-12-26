-- Stop and reissue the same gather order on the normal economy timer.
-- Leave every other worker on the map out of this comparison.
local function controller(kind, mode)
    local M = {}
    function M.step(view, mem)
        local now = view.time
        if now < 15000 or view.town_x < 0 or mem.done then return {} end
        if kind ~= "wood" and not mem.scouts then
            mem.scouts = ai.units{category = "citizen"}
            table.remove(mem.scouts, 1)
            for _, id in ipairs(mem.scouts) do ai.explore({id}) end
            return {}
        end
        if kind ~= "wood" and now < 300000 then return {} end
        if not mem.id then
            local ids = ai.units{category = "citizen"}
            local target = ai.resources{kind = kind, near = {view.town_x,view.town_y,60}, limit = 1}[1]
            if not target or #ids == 0 then
                print(string.format("cycle.missing at=%d kind=%s",now,kind))
                mem.done = true
                if mem.scouts then ai.stop(mem.scouts) end
                return {}
            end
            local worker, resource = ai.unit(ids[1]), ai.unit(target)
            if not worker or not resource then return {} end
            mem.id, mem.target, mem.start, mem.amount = worker.id, target, now, view.stock[kind]
            if mem.scouts then ai.stop(mem.scouts) end
            local ok, _, n = ai.gather({mem.id}, mem.target)
            print(string.format("cycle.start at=%d id=%d from=%d,%d target=%d to=%d,%d kind=%s stock=%d ok=%s n=%s",
                now,mem.id,worker.x,worker.y,mem.target,resource.x,resource.y,kind,mem.amount,ok,tostring(n)))
            mem.check,mem.orders,mem.last = now+10000,0,mem.amount
        end
        local amount = view.stock[kind]
        if amount ~= mem.last then
            print(string.format("cycle.load at=%d id=%d total=%d",now,mem.id,amount-mem.amount))
            mem.last = amount
        end
        if now >= mem.start + 600000 then
            print(string.format("cycle.end at=%d id=%d total=%d orders=%d",now,mem.id,amount-mem.amount,mem.orders))
            mem.done = true
        elseif now >= mem.check then
            mem.check = now+10000
            local u = ai.unit(mem.id)
            if u and u.action == "gather" and not u.waiting and u.target == mem.target then
                if mode == "both" then assert(ai.stop({mem.id}) == "ok") end
                if mode ~= "keep" then assert(ai.gather({mem.id}, mem.target) == "ok") end
                mem.orders = mem.orders + 1
                print(string.format("cycle.active at=%d id=%d x=%d y=%d",now,mem.id,u.x,u.y))
            end
        end
        return {}
    end
    return M
end
return controller
