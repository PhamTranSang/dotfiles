-- The colorscheme; lua/theme.lua gives it the colors of the theme from the app Settings.
return {
  "Mofiqul/vscode.nvim",
  lazy = false, -- the colorscheme must load at startup
  priority = 1000, -- and before every other plugin
  config = function()
    require("theme").load()
    require("theme").watch()
  end,
}
