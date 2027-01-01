-- Language servers (autocomplete source, diagnostics, go-to-definition, rename...).
--   mason.nvim            downloads the server binaries (needs npm/cargo/go from your shell)
--   nvim-lspconfig        ships the per-server configs (lsp/*.lua), picked up by vim.lsp.config
--   mason-lspconfig.nvim  installs the servers below and enables every Mason-installed server
-- Neovim's built-in keys once a server is attached:
--   K hover, grn rename, gra code action, grr references, gri implementation,
--   grt type definition, [d / ]d next/prev diagnostic, <C-s> (insert) signature help.
return {
  "mason-org/mason-lspconfig.nvim",
  dependencies = {
    { "mason-org/mason.nvim", opts = {} },
    "neovim/nvim-lspconfig",
  },
  opts = {
    -- names are nvim-lspconfig server names (see :help lspconfig-all)
    ensure_installed = {
      "lua_ls", -- Lua
      "gopls", -- Go
      "ts_ls", -- TypeScript / JavaScript
      "html",
      "cssls", -- CSS / SCSS
      "tailwindcss",
      "jsonls",
      "yamlls", -- also docker-compose, GitHub Actions, liquibase yaml
      "bashls",
      "dockerls", -- Dockerfile
      "docker_compose_language_service",
    },
    -- stylua also exists as an LSP, but conform runs it as a formatter already
    automatic_enable = { exclude = { "stylua" } },
  },
  config = function(_, opts)
    require("mason-lspconfig").setup(opts)

    -- rust-analyzer comes from rustup (same toolchain as your projects),
    -- so Mason does not install it; enable it by hand
    vim.lsp.enable("rust_analyzer")

    -- lua_ls: stop "undefined global 'vim'" warnings when editing this config
    vim.lsp.config("lua_ls", {
      settings = { Lua = { diagnostics = { globals = { "vim" } } } },
    })

    -- Neovim 0.11+ shows no inline diagnostics by default
    vim.diagnostic.config({ virtual_text = true, severity_sort = true })

    -- keys that only exist in buffers with an attached server
    vim.api.nvim_create_autocmd("LspAttach", {
      callback = function(ev)
        local function bmap(lhs, rhs, desc)
          vim.keymap.set("n", lhs, rhs, { buffer = ev.buf, desc = desc })
        end
        bmap("gd", vim.lsp.buf.definition, "Go to definition")
        bmap("<leader>d", vim.diagnostic.open_float, "Show diagnostics under cursor")
      end,
    })
  end,
}
