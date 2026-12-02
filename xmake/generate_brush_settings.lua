-- The order of entries in brushsettings.json defines the public enum values.
-- Keep the generated metadata compatible with the Autotools generator in generate.py.
import("core.base.json")

-- Retain the source references that translators see beside the extracted strings.
local function definitions(filename)
    local source = io.readfile(filename)
    local line, offset = 1, 1
    local annotated = source:gsub('"([%w_]+)"(%s*:%s*)()', function (key, separator, pos)
        if key == "displayed_name" or key == "tooltip" then
            local _, newlines = source:sub(offset, pos - 1):gsub("\n", "")
            line, offset = line + newlines, pos
            return string.format('"%s_line":%d,"%s"%s', key, line, key, separator)
        end
    end)
    return json.decode(annotated)
end

local function c_string(value)
    local escapes = {['"'] = '\\"', ['\\'] = '\\\\', ['\n'] = '\\n', ['\r'] = '\\r', ['\t'] = '\\t'}
    return '"' .. value:gsub('[%c"\\]', function (c)
        return escapes[c] or string.format("\\%03o", c:byte())
    end) .. '"'
end

local function translated(item, field, kind)
    local comment = "Brush " .. kind
    local addendum = item.tcomment_name
    if field == "tooltip" then
        comment = 'Tooltip for the "' .. item.displayed_name .. '" brush ' .. kind
        addendum = item.tcomment_tooltip
    end
    if addendum and addendum ~= json.null then
        comment = comment .. " - " .. addendum
    end
    return string.format("/* %s */ /*: ../brushsettings.json:%d */ N_(%s)",
        comment:gsub("%*/", "* /"), item[field .. "_line"], c_string(item[field]))
end

local function lower(value)
    return value == json.null and "-FLT_MAX" or tostring(value)
end

local function upper(value)
    return value == json.null and "FLT_MAX" or tostring(value)
end

local function input_fields(item)
    local minimum, maximum = item.hard_minimum, item.hard_maximum
    assert(item.soft_minimum < item.soft_maximum and item.soft_minimum <= item.normal
        and item.normal <= item.soft_maximum, "invalid input range: " .. item.id)
    assert((minimum == json.null or minimum <= item.soft_minimum)
        and (maximum == json.null or maximum >= item.soft_maximum), "invalid hard limits: " .. item.id)
    return {c_string(item.id), lower(minimum), tostring(item.soft_minimum), tostring(item.normal),
        tostring(item.soft_maximum), upper(maximum), translated(item, "displayed_name", "input"),
        translated(item, "tooltip", "input")}
end

local function setting_fields(item)
    assert(type(item.default) == "number" and type(item.constant) == "boolean",
        "invalid setting: " .. item.internal_name)
    -- generate.py validates a setting's range only when both bounds are nonzero.
    local minimum, maximum = item.minimum, item.maximum
    if minimum ~= json.null and maximum ~= json.null and minimum ~= 0 and maximum ~= 0 then
        assert(minimum <= item.default and item.default <= maximum and minimum < maximum,
            "invalid setting range: " .. item.internal_name)
    end
    return {c_string(item.internal_name), translated(item, "displayed_name", "setting"),
        item.constant and "TRUE" or "FALSE", lower(item.minimum), tostring(item.default),
        upper(item.maximum), translated(item, "tooltip", "setting")}
end

local function enum(kind, items, key)
    local prefix = "MYPAINT_BRUSH_" .. kind:upper()
    local lines = {"typedef enum {"}
    for _, item in ipairs(items) do
        local name = key and item[key] or item
        table.insert(lines, "    " .. prefix .. "_" .. name:upper() .. ",")
    end
    table.insert(lines, "    " .. prefix .. "S_COUNT")
    table.insert(lines, "} MyPaintBrush" .. kind .. ";\n")
    return table.concat(lines, "\n")
end

local function info_array(declaration, items, fields)
    local lines = {"static " .. declaration .. "[] = {"}
    for _, item in ipairs(items) do
        table.insert(lines, "    {" .. table.concat(fields(item), ", ") .. "},")
    end
    table.insert(lines, "};\n")
    return table.concat(lines, "\n")
end

local function write_header(filename, contents)
    local guard = path.filename(filename):upper():gsub("[^%w]", "_")
    local header = string.format("// Generated from brushsettings.json.\n\n#ifndef %s\n#define %s\n%s\n#endif\n",
        guard, guard, contents)
    if not os.isfile(filename) or io.readfile(filename) ~= header then
        io.writefile(filename, header)
    end
end

function main(input, public, private)
    local data = definitions(input)
    local enums = {enum("Input", data.inputs, "id"), enum("Setting", data.settings, "internal_name"),
        enum("State", data.states)}
    local arrays = {info_array("MyPaintBrushSettingInfo settings_info_array", data.settings, setting_fields),
        info_array("MyPaintBrushInputInfo inputs_info_array", data.inputs, input_fields)}
    write_header(public, table.concat(enums, "\n"))
    write_header(private, table.concat(arrays, "\n"))
end
