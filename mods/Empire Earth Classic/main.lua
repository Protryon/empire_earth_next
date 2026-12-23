-- The original Empire Earth's content: what The Art of Conquest added is left out, and what it changed is changed
-- back (docs/CLASSIC_MOD.md). Made by tools/eedata/classic.py: do not edit.
--
-- A thing goes by its name. "@..." is the id that a thing without a name of its own has in data/db.

none = -1   -- in a field that names a thing: nothing

-- Things that are not there.
function leave_out(kind, names)
    for _, name in ipairs(names) do kind(name):remove() end
end

-- The same change to several things.
function each(kind, change, names)
    for _, name in ipairs(names) do kind(name)(change) end
end

-- Other names for a thing whose table keeps two.
function rename(thing, names)
    for field, name in pairs(names) do thing[field] = name end
end

-- Effects that an event no longer has.
function runs_no_longer(name, effects)
    for _, effect in ipairs(effects) do event(name).effects:remove(effect) end
end

-- What a set of units no longer holds. The other entries keep their places.
function holds_no_longer(name, field, things)
    local list, empty = unit_set(name)[field], field == "mFamilies" and "No Family" or none
    for _, thing in ipairs(things) do list[list:find(thing)] = empty end
end

-- What a unit or a building trains, builds and researches: its mAttributes, a list of a fixed length of which the first
-- mNumAttributes count. The rest are empty.
function offers(units, technologies)
    for _, name in ipairs(units) do
        local list = unit(name).mAttributes
        for i = 1, #list do list[i] = technologies[i] or none end
        unit(name).mNumAttributes = #technologies
    end
end

-- What it no longer does. The other entries move up.
function offers_no_longer(units, technologies)
    for _, name in ipairs(units) do
        local list, count = unit(name).mAttributes, unit(name).mNumAttributes
        for _, technology in ipairs(technologies) do
            for i = list:find(technology), count - 1 do list[i] = list[i + 1] end
            list[count] = none
            count = count - 1
        end
        unit(name).mNumAttributes = count
    end
end

ee.include("events.lua")
ee.include("technologies.lua")
ee.include("units.lua")
ee.include("looks.lua")
ee.include("left_out.lua")
ee.include("civilizations.lua")
ee.include("names.lua")
