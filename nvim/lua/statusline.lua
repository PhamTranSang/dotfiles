-- Minimal hand-written statusline (no plugin).
-- Layout:  MODE | file [+] ........ filetype | line:col  percent
local M = {}

local mode_names = {
  n = "NORMAL",
  i = "INSERT",
  v = "VISUAL",
  V = "V-LINE",
  ["\22"] = "V-BLOCK", -- \22 is Ctrl-v
  c = "COMMAND",
  R = "REPLACE",
  t = "TERMINAL",
}

-- called by the statusline on every redraw
function M.mode()
  local m = vim.fn.mode()
  return mode_names[m] or m
end

-- %f file path, %m modified flag, %r read-only flag, %= left/right divider,
-- %y filetype, %l line, %c column, %p percent through the file
vim.o.statusline = "%{v:lua.require'statusline'.mode()} │ %f %m%r%=%y │ %l:%c  %p%%"

-- The explorer's bar is empty. Its window also draws the one cell in the column between
-- the explorer and the editor; that cell is painted like the editor's bar, so the editor's
-- bar starts one cell earlier (nvim-tree maps its window to the NvimTreeStatusLine* groups).
local function paint_explorer_bar()
  -- inactive windows use the same colors as the active one, so the bar does not
  -- change color when focus moves (e.g. to the explorer)
  vim.api.nvim_set_hl(0, "StatusLineNC", { link = "StatusLine" })
  -- own group for the empty explorer bar, so it can be hidden separately
  vim.api.nvim_set_hl(0, "ExplorerBarBlank", { link = "NvimTreeNormal" })
  vim.api.nvim_set_hl(0, "NvimTreeStatuslineNC", { link = "StatusLine" })
  vim.api.nvim_set_hl(0, "NvimTreeStatusLine", { link = "StatusLine" })
end
paint_explorer_bar()
vim.api.nvim_create_autocmd("ColorScheme", { callback = paint_explorer_bar })

-- Terminal windows: no "term://..." path or flags, only the mode and the position.
local terminal_bar = "%{v:lua.require'statusline'.mode()}%= │ %l:%c  %p%%"

local function set_special_bars(buf)
  local bar
  if vim.bo[buf].filetype == "NvimTree" then
    bar = "%#ExplorerBarBlank#%=" -- empty, same color as the explorer itself
  elseif vim.bo[buf].buftype == "terminal" then
    bar = terminal_bar
  else
    return
  end
  for _, win in ipairs(vim.fn.win_findbuf(buf)) do
    vim.wo[win].statusline = bar -- window-local
  end
end

-- FileType is needed too: at startup the explorer's filetype is set after BufWinEnter,
-- and its window may only exist a moment later (hence the schedule).
vim.api.nvim_create_autocmd({ "BufWinEnter", "TermOpen", "FileType" }, {
  callback = function(args)
    set_special_bars(args.buf)
    vim.schedule(function()
      if vim.api.nvim_buf_is_valid(args.buf) then
        set_special_bars(args.buf)
      end
    end)
  end,
})

return M
