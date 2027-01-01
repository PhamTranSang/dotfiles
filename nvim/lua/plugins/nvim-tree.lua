-- File explorer in a left sidebar. Press g? inside the tree for its key help.
return {
  "nvim-tree/nvim-tree.lua",
  dependencies = { "nvim-tree/nvim-web-devicons" }, -- optional, file icons
  init = function()
    -- nvim-tree replaces netrw (Neovim's built-in explorer), so disable netrw
    -- at startup, before anything loads it
    vim.g.loaded_netrw = 1
    vim.g.loaded_netrwPlugin = 1

    -- Keep the explorer's window for the explorer: commands that would swap another buffer
    -- into it (:bnext, :buffer...) fail instead of leaving a file there, with line numbers
    -- and a broken layout.
    vim.api.nvim_create_autocmd("FileType", {
      pattern = "NvimTree",
      callback = function(args)
        vim.schedule(function()
          for _, win in ipairs(vim.fn.win_findbuf(args.buf)) do
            vim.wo[win].winfixbuf = true
          end
        end)
      end,
    })

    -- "nvim" with no file: open the explorer on the current directory
    vim.api.nvim_create_autocmd("VimEnter", {
      callback = function()
        if vim.fn.argc() == 0 then
          require("nvim-tree.api").tree.open()
        end
      end,
    })
  end,
  opts = {},
  keys = {
    { "<leader>e", "<cmd>NvimTreeToggle<CR>", desc = "Toggle file explorer" },
    { "<leader>E", "<cmd>NvimTreeFindFile<CR>", desc = "Reveal current file in explorer" },
  },
}
