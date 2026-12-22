-- The classes a script has looked up. ai.class answers with the player's improvements, so a record kept for the whole
-- game holds the values of the first look, and the script decides on those. What an improvement changes is therefore
-- kept in the memory: a loaded game reads the record the played one has, not a newer one.
local M = {}

local FIELDS = {"hp", "attack", "range", "sight", "speed", "reload", "flight_time"}
local RES = {"food", "wood", "stone", "gold", "iron"}
local sSaved = {}   -- memory.classes: reader -> class -> its values

-- before each turn (lib.verbs)
function M.bind(memory)
    memory.classes = memory.classes or {}
    sSaved = memory.classes
end

local function pack(c)
    local out = {}
    for _, f in ipairs(FIELDS) do out[#out + 1] = c[f] or "" end
    for _, r in ipairs(RES) do out[#out + 1] = c.cost ~= nil and c.cost[r] or "" end
    return table.concat(out, ",")
end

local function unpack_into(c, text)
    local v = {}
    for n in (text .. ","):gmatch("([^,]*),") do v[#v + 1] = math.tointeger(tonumber(n)) or false end
    for i, f in ipairs(FIELDS) do c[f] = v[i] or nil end
    if c.cost ~= nil then
        for i, r in ipairs(RES) do c.cost[r] = v[#FIELDS + i] or nil end
    end
end

-- a reader with its own records: class -> the record of its first look; `none` for an unknown class
function M.reader(name, none)
    local cache = {}
    return function(t)
        local c = cache[t]
        if c == nil then
            c = ai.class(t)
            if c == nil then
                c = none
            else
                local saved = sSaved[name] or {}
                sSaved[name] = saved
                if saved[t] ~= nil then
                    unpack_into(c, saved[t])
                else
                    saved[t] = pack(c)
                end
            end
            cache[t] = c
        end
        return c
    end
end

return M
