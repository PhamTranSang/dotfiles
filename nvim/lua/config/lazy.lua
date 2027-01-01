-- Bootstrap lazy.nvim (https://lazy.folke.io/installation)
local lazypath = vim.fn.stdpath("data") .. "/lazy/lazy.nvim"
if not (vim.uv or vim.loop).fs_stat(lazypath) then
  local lazyrepo = "https://github.com/folke/lazy.nvim.git"
  local out = vim.fn.system({ "git", "clone", "--filter=blob:none", "--branch=stable", lazyrepo, lazypath })
  if vim.v.shell_error ~= 0 then
    vim.api.nvim_echo({
      { "Failed to clone lazy.nvim:\n", "ErrorMsg" },
      { out, "WarningMsg" },
      { "\nPress any key to exit..." },
    }, true, {})
    vim.fn.getchar()
    os.exit(1)
  end
end
vim.opt.rtp:prepend(lazypath)

-- mapleader / maplocalleader are set in init.lua, before this file is loaded

require("lazy").setup({
  spec = {
    -- import every plugin spec file in lua/plugins/
    { import = "plugins" },
  },
  -- colorscheme used while installing plugins
  install = { colorscheme = { "habamax" } },
  -- keep checking for plugin updates, but do not pop up a message on startup
  -- (see them in :Lazy instead)
  checker = { enabled = true, notify = false },
})
