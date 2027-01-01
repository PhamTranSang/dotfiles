-- Code formatting, run by hand with <leader>cf (not on save, on purpose:
-- in repos without a style config a formatter can rewrite a whole file).
-- Formatter binaries come from your system (rustfmt, gofmt) or from Mason.
-- Install the Mason ones once with:
--   :MasonInstall stylua goimports prettier shfmt
return {
  "stevearc/conform.nvim",
  keys = {
    {
      "<leader>cf",
      function()
        require("conform").format({ async = true })
      end,
      mode = { "n", "v" }, -- in Visual mode only the selection is formatted
      desc = "Format file / selection",
    },
  },
  opts = {
    formatters_by_ft = {
      lua = { "stylua" },
      go = { "goimports" }, -- also formats like gofmt
      rust = { "rustfmt" },
      sh = { "shfmt" },
      bash = { "shfmt" },
      -- web + data files: Prettier respects the project's own .prettierrc if it has one
      javascript = { "prettier" },
      javascriptreact = { "prettier" },
      typescript = { "prettier" },
      typescriptreact = { "prettier" },
      vue = { "prettier" },
      html = { "prettier" },
      htmlangular = { "prettier" },
      css = { "prettier" },
      scss = { "prettier" },
      json = { "prettier" },
      jsonc = { "prettier" },
      yaml = { "prettier" },
      markdown = { "prettier" },
    },
    -- no formatter configured for a filetype: let the language server format instead
    default_format_opts = { lsp_format = "fallback" },
  },
}
