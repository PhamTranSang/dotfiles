-- Tab bar listing the open buffers (like VS Code editor tabs).
-- Requires termguicolors (set in options.lua).
return {
  "akinsho/bufferline.nvim",
  version = "*",
  dependencies = { "nvim-tree/nvim-web-devicons" },
  event = "VeryLazy",
  keys = {
    -- from the explorer or a terminal, utils.cycle_buffer first jumps to the editor window
    {
      "<S-l>",
      function()
        require("utils").cycle_buffer("next")
      end,
      desc = "Next buffer",
    },
    {
      "<S-h>",
      function()
        require("utils").cycle_buffer("prev")
      end,
      desc = "Previous buffer",
    },
  },
  opts = {
    options = {
      -- same close logic as <leader>sd (keeps the window, asks to save)
      close_command = function(bufnr)
        require("utils").close_buffer(bufnr)
      end,
      right_mouse_command = function(bufnr)
        require("utils").close_buffer(bufnr)
      end,
      indicator = { style = "none" }, -- no "▎" marker before the active tab
      separator_style = { " ", " " }, -- blank instead of a separator line between tabs
      -- do not list terminals (they are a split at the bottom, not an editor tab), nor the
      -- empty "[No Name]" buffer nvim starts with (until you type in it); do list the
      -- empty ones made on purpose by <leader>T (utils.new_tab)
      custom_filter = function(bufnr)
        if vim.bo[bufnr].buftype == "terminal" then
          return false
        end
        local empty = vim.api.nvim_buf_get_name(bufnr) == "" and vim.bo[bufnr].buftype == ""
        return not empty or vim.bo[bufnr].modified or vim.b[bufnr].keep_tab == true
      end,
      tab_size = 0, -- tab width fits its content: icon + name stay on the left
      diagnostics = "nvim_lsp",
      -- shift the tabs to the right of the nvim-tree sidebar
      offsets = {
        { filetype = "NvimTree", text = "Explorer", text_align = "left" },
      },
    },
  },
  config = function(_, opts)
    require("bufferline").setup(opts)

    -- With indicator style "none" the selected tab still draws one empty cell using the
    -- BufferLineIndicatorSelected group, whose background is unset: paint it like the editor.
    -- Also make every "visible" tab (the editor tab while the explorer has focus) look
    -- exactly like the "selected" one, so the tab does not change color when focus moves.
    local function style_tabs()
      local bg = vim.api.nvim_get_hl(0, { name = "Normal" }).bg
      vim.api.nvim_set_hl(0, "BufferLineIndicatorSelected", { fg = bg, bg = bg })
      for _, name in ipairs(vim.fn.getcompletion("BufferLine", "highlight")) do
        local selected = name:gsub("Visible$", "Selected")
        if selected ~= name and vim.fn.hlexists(selected) == 1 then
          vim.api.nvim_set_hl(0, name, { link = selected })
        end
      end
    end
    style_tabs()
    -- bufferline rebuilds its groups on ColorScheme and creates icon groups lazily,
    -- so apply again after those
    vim.api.nvim_create_autocmd({ "ColorScheme", "BufEnter", "WinEnter" }, {
      callback = function()
        vim.schedule(style_tabs)
      end,
    })
  end,
}
