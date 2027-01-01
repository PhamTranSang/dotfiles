-- Helper functions used by keymaps.lua and plugin specs.
local M = {}

-- Reload the nvim config from any buffer (plugins still need a restart).
function M.reload_config()
  for name in pairs(package.loaded) do
    -- drop cached config modules so require() re-reads them from disk
    local is_config = name == "options" or name == "keymaps" or name == "statusline" or name == "utils"
    if is_config or name:match("^plugins%.") then
      package.loaded[name] = nil
    end
  end
  dofile(vim.env.MYVIMRC)
  vim.notify("Config reloaded")
end

-- When the explorer has focus, move to an editor window (a new split or buffer made
-- from the explorer would land in the explorer's own column).
local function focus_editor_window()
  if vim.bo.filetype ~= "NvimTree" then
    return
  end
  for _, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
    local ft = vim.bo[vim.api.nvim_win_get_buf(win)].filetype
    if vim.api.nvim_win_get_config(win).relative == "" and ft ~= "NvimTree" then
      vim.api.nvim_set_current_win(win)
      return
    end
  end
end

-- Switch to the next/previous tab ("next" or "prev"). From the explorer or a terminal
-- (neither is a tab) first jump to an editor window, otherwise there is nothing to cycle from.
function M.cycle_buffer(direction)
  if vim.bo.filetype == "NvimTree" or vim.bo.buftype == "terminal" then
    for _, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
      local buf = vim.api.nvim_win_get_buf(win)
      local is_editor = vim.api.nvim_win_get_config(win).relative == ""
        and vim.bo[buf].filetype ~= "NvimTree"
        and vim.bo[buf].buftype ~= "terminal"
      if is_editor then
        vim.api.nvim_set_current_win(win)
        break
      end
    end
  end
  vim.cmd(direction == "next" and "BufferLineCycleNext" or "BufferLineCyclePrev")
end

-- Open a terminal in a horizontal split under the editor window (not under the explorer),
-- ready to type.
function M.open_terminal()
  focus_editor_window()
  -- :terminal treats everything after it (including "|") as the shell command,
  -- so each command must be run separately
  vim.cmd("belowright split") -- belowright = new window below, in this window's column only
  vim.cmd("terminal")
  vim.cmd("startinsert")
end

-- New empty tab: an empty buffer in the editor window, so the explorer stays open.
-- (:tabnew would make a whole new tab page, which has no explorer.)
function M.new_tab()
  focus_editor_window()
  vim.cmd.enew()
  vim.b.keep_tab = true -- bufferline hides empty unnamed buffers, except this one
end

-- Close the current split, but never the last editor window: that would leave
-- only the file explorer on screen.
function M.close_split()
  if vim.bo.filetype ~= "NvimTree" then
    local editors = 0
    for _, win in ipairs(vim.api.nvim_tabpage_list_wins(0)) do
      local is_float = vim.api.nvim_win_get_config(win).relative ~= ""
      local ft = vim.bo[vim.api.nvim_win_get_buf(win)].filetype
      if not is_float and ft ~= "NvimTree" then
        editors = editors + 1
      end
    end
    if editors <= 1 then
      return
    end
  end
  vim.cmd("close")
end

-- Close a buffer without closing the windows that show it.
-- Plain :bdelete also closes those windows, which can leave only the file explorer.
function M.close_buffer(buf)
  buf = buf or vim.api.nvim_get_current_buf()

  -- the explorer is not a file: closing "its buffer" would swap a file into its window
  if vim.bo[buf].filetype == "NvimTree" then
    require("nvim-tree.api").tree.close()
    return
  end

  -- windows currently showing this buffer
  local wins = vim.fn.win_findbuf(buf)

  -- the buffer to show instead: the alternate one, else any other listed buffer
  local other
  local alt = vim.fn.bufnr("#")
  if alt > 0 and alt ~= buf and vim.bo[alt].buflisted then
    other = alt
  else
    for _, b in ipairs(vim.fn.getbufinfo({ buflisted = 1 })) do
      if b.bufnr ~= buf then
        other = b.bufnr
        break
      end
    end
  end

  for _, win in ipairs(wins) do
    vim.api.nvim_win_call(win, function()
      if other then
        vim.cmd.buffer(other)
      else
        vim.cmd.enew() -- last buffer: keep the window with an empty one
      end
    end)
  end

  vim.cmd("confirm bdelete " .. buf)

  -- user answered Cancel: put the buffer back where it was
  if vim.api.nvim_buf_is_valid(buf) and vim.bo[buf].buflisted then
    for _, win in ipairs(wins) do
      if vim.api.nvim_win_is_valid(win) then
        vim.api.nvim_win_set_buf(win, buf)
      end
    end
  end
end

return M
