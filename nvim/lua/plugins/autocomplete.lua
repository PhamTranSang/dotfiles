-- Autocomplete popup while typing (sources: LSP, file paths, snippets, words in the buffer).
-- Pinned to the 1.* release line: it downloads a prebuilt fuzzy-matcher binary
-- for release tags (needs curl + git); V2 is still changing, so we avoid the main branch.
return {
  "saghen/blink.cmp",
  version = "1.*",
  event = "InsertEnter", -- only needed once you start typing
  dependencies = { "rafamadriz/friendly-snippets" }, -- ready-made snippets for many languages
  ---@module 'blink.cmp'
  ---@type blink.cmp.Config
  opts = {
    -- 'super-tab' = VSCode style:
    --   <Tab> accept the suggestion / jump to the next snippet field, <S-Tab> go back
    --   <C-Space> open the menu (or the docs if already open)
    --   <C-n> / <C-p> or <Down> / <Up> select next / previous
    --   <C-e> hide the menu
    keymap = { preset = "super-tab" },
    appearance = {
      nerd_font_variant = "mono", -- JetBrainsMono Nerd Font *Mono* is installed
    },
    -- docs popup only when asked for (<C-Space> while the menu is open)
    completion = { documentation = { auto_show = false } },
    sources = {
      default = { "lsp", "path", "snippets", "buffer" },
    },
    -- Rust fuzzy matcher (typo resistant); warns and falls back to Lua if the binary is missing
    fuzzy = { implementation = "prefer_rust_with_warning" },
  },
  opts_extend = { "sources.default" },
}
