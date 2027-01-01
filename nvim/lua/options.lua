local o = vim.opt

o.number = true            -- Show line number
o.relativenumber = true    -- relative line numbers (handy for 5j, 3dd)
o.expandtab = true         -- insert spaces instead of tabs
o.shiftwidth = 2
o.tabstop = 2
o.smartindent = true
o.ignorecase = true        -- case-insensitive search...
o.smartcase = true         -- ...unless the query has an uppercase letter
o.termguicolors = true
o.signcolumn = "yes"       -- always show sign column so layout doesn't shift
o.clipboard = "unnamedplus" -- yank/paste use the system clipboard
o.confirm = true           -- ask to save instead of failing on unsaved changes (:q, :e)
o.undofile = true         -- keep undo history after closing a file
o.scrolloff = 8
o.updatetime = 250
o.splitright = true
-- no vertical line between split windows (e.g. explorer | editor)
vim.opt.fillchars:append({ vert = " " })

-- the mode is already in the statusline: hide "-- INSERT --" and the empty command row
-- (the command line only appears while typing ":")
vim.opt.showmode = false
vim.opt.cmdheight = 0

-- Show messages (e.g. after saving) in a floating window instead of the command row.
-- With cmdheight=0 the command row IS the statusline row, so every message made the
-- statusline flicker. ui2 is Neovim's experimental message UI (see :help ui2).
require("vim._core.ui2").enable({ msg = { targets = "msg" } })
