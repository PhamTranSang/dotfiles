-- Syntax highlighting based on real parsers instead of regexes.
-- This is the rewritten `main` branch of nvim-treesitter: it only installs
-- parsers/queries; highlighting itself is started below via Neovim's built-in API.
-- Requires: tree-sitter-cli (pacman), a C compiler, tar, curl.
return {
  "nvim-treesitter/nvim-treesitter",
  lazy = false, -- this plugin does not support lazy-loading
  build = ":TSUpdate", -- keep parsers in sync with the plugin version
  config = function()
    -- no-op for parsers that are already installed; runs asynchronously
    require("nvim-treesitter").install({
      -- backend
      "rust", "go", "gomod", "gosum", "java",
      -- web
      "html", "css", "scss", "javascript", "typescript", "tsx", "vue", "angular",
      -- config / data (also covers docker compose, GitHub Actions, liquibase)
      "yaml", "xml", "json", "toml", "dockerfile", "bash",
      -- neovim + docs
      "lua", "vim", "vimdoc", "query", "markdown", "markdown_inline",
    })

    -- turn on highlighting for every filetype that has a parser;
    -- pcall keeps filetypes without a parser quiet
    vim.api.nvim_create_autocmd("FileType", {
      callback = function()
        pcall(vim.treesitter.start)
      end,
    })
  end,
}
