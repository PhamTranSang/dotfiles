-- Colors of the editor. The app Settings writes the theme into ~/.config/sway/colors.lua,
-- and an open nvim follows a change at once.
-- Graphite is plain VS Code Dark+; the other themes give vscode.nvim another palette.
local M = {}

local dir = vim.fs.joinpath(vim.fs.dirname(vim.fn.stdpath("config")), "sway")
local file = "colors.lua"

local function read()
  local ok, colors = pcall(dofile, vim.fs.joinpath(dir, file))
  return ok and type(colors) == "table" and colors or { id = "graphite" }
end

-- a color between two others; part 0 is the first one, 1 the second
local function mix(from, to, part)
  local result = "#"
  for at = 2, 6, 2 do
    local a = tonumber(from:sub(at, at + 1), 16)
    local b = tonumber(to:sub(at, at + 1), 16)
    result = result .. ("%02x"):format(math.floor(a + (b - a) * part + 0.5))
  end
  return result
end

local function is_dark(color)
  local part = function(at)
    return tonumber(color:sub(at, at + 1), 16)
  end
  return 0.299 * part(2) + 0.587 * part(4) + 0.114 * part(6) < 128
end

-- The names are those in vscode.nvim's lua/vscode/colors.lua: "d_" dark, "l_" light.
local function overrides(c)
  local bg, fg = c.editor, c.editor_text
  local orange = mix(c.danger, c.warning, 0.5)
  local tint = function(color, part)
    return mix(color, bg, part)
  end
  local roles = {
    { bg, "d_black_10 l_white_30" },
    { fg, "d_gray_160 d_gray_170 d_white_10 l_black_10 l_gray_10" },
    { mix(c.raised, bg, 0.3), "d_black_30 l_gray_120" }, -- line of the cursor, status line (light)
    {
      c.raised,
      "d_black_20 d_black_40 d_gray_10 d_gray_20 l_gray_130 l_gray_140 l_white_10 l_white_20",
    },
    { c.hover, "d_gray_30 d_gray_40 d_gray_50 l_gray_110" },
    {
      c.chosen,
      "d_gray_60 d_gray_80 d_blue_20 d_blue_30 d_blue_40 "
        .. "l_gray_70 l_gray_80 l_gray_90 l_gray_100 l_blue_120 l_blue_130 l_blue_140",
    },
    {
      c.terminal[9],
      "d_gray_70 d_gray_90 d_gray_100 d_gray_110 d_gray_120 d_green_30 "
        .. "l_gray_30 l_gray_40 l_gray_50 l_gray_60 l_green_20",
    },
    { c.quiet, "d_gray_130 d_gray_140 d_gray_150 l_gray_20" },
    { c.danger, "d_red_30 d_red_40 d_red_50 l_red_30 l_red_40 l_red_50" },
    {
      orange,
      "d_orange_20 d_orange_30 d_yellow_10 d_green_70 " -- numbers, special signs
        .. "l_orange_10 l_orange_20 l_red_10 l_green_50",
    },
    {
      c.warning,
      "d_yellow_20 d_yellow_40 d_green_50 " -- types
        .. "l_yellow_10 l_yellow_30 l_yellow_40 l_green_40",
    },
    { c.green, "d_orange_10 d_green_40 d_green_60 l_red_20 l_green_10 l_green_30" }, -- strings
    {
      c.blue,
      "d_yellow_30 d_blue_70 d_blue_80 d_blue_90 " -- functions
        .. "l_yellow_20 l_blue_40 l_blue_50 l_blue_60 l_blue_80 l_blue_90 l_blue_100 l_blue_110",
    },
    {
      c.purple,
      "d_blue_50 d_blue_60 d_purple_10 d_pink_10 " -- keywords
        .. "l_blue_10 l_blue_30 l_purple_10 l_purple_20",
    },
    { c.teal, "d_blue_100 d_blue_110 l_blue_20 l_blue_70" }, -- parameters, properties
  }
  local result = {
    d_red_10 = tint(c.danger, 0.8),
    d_red_20 = tint(c.danger, 0.65),
    l_red_60 = tint(c.danger, 0.65),
    l_red_70 = tint(c.danger, 0.8),
    d_brown_10 = tint(c.warning, 0.65), -- search
    d_brown_20 = tint(c.warning, 0.8),
    l_orange_30 = tint(c.warning, 0.65),
    l_yellow_50 = tint(c.warning, 0.8),
    d_green_10 = tint(c.green, 0.85),
    d_green_20 = tint(c.green, 0.75),
    l_green_60 = tint(c.green, 0.75),
    l_green_70 = tint(c.green, 0.85),
    d_blue_10 = tint(c.blue, 0.85), -- folds
    l_blue_150 = tint(c.blue, 0.85),
  }
  for _, role in ipairs(roles) do
    local color, names = role[1], role[2]
    for name in names:gmatch("%S+") do
      result[name] = color
    end
  end
  return result
end

function M.load()
  local colors = read()
  local plain = colors.id == "graphite"
  local dim = not plain and { fg = colors.terminal[9] } or nil
  require("vscode").setup({
    color_overrides = plain and {} or overrides(colors),
    -- in the light style, line numbers look like numbers in code, and the chosen entry
    -- of a menu like the others
    group_overrides = dim and {
      LineNr = dim,
      FoldColumn = dim,
      PmenuSel = { fg = colors.editor_text, bg = colors.chosen },
    } or {},
  })
  vim.o.background = (plain or is_dark(colors.editor)) and "dark" or "light"
  vim.cmd.colorscheme("vscode")
  if not plain then
    for index, color in ipairs(colors.terminal) do
      vim.g["terminal_color_" .. index - 1] = color
    end
  end
end

-- Watch the directory: Settings replaces the file instead of writing into it.
function M.watch()
  local event = vim.uv.new_fs_event()
  if event then
    event:start(dir, {}, function(err, name)
      if not err and name == file then
        vim.schedule(M.load)
      end
    end)
  end
end

return M
