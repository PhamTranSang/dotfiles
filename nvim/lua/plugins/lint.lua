-- Extra linters for what the language servers do not cover.
--   Dockerfile -> hadolint (:MasonInstall hadolint)
-- Bash: bash-language-server already runs shellcheck by itself when the
-- `shellcheck` binary exists (:MasonInstall shellcheck), so nothing is listed here.
--
-- Security (from nvim-lint's README): some linters, e.g. eslint, run an executable
-- found inside the current project (./node_modules/.bin). Only add such linters if
-- you trust every repo you open, because they run with your user permissions.
return {
  "mfussenegger/nvim-lint",
  event = { "BufReadPost", "BufWritePost", "BufNewFile" },
  config = function()
    local lint = require("lint")
    lint.linters_by_ft = {
      dockerfile = { "hadolint" },
    }
    vim.api.nvim_create_autocmd({ "BufReadPost", "BufWritePost" }, {
      callback = function()
        -- runs the linters listed above for the current filetype
        lint.try_lint()
      end,
    })
    -- this plugin loads lazily during the first BufReadPost, which has already
    -- fired by the time the autocmd above exists, so lint the current buffer once now
    -- (scheduled so the filetype of the buffer has been detected by then)
    vim.schedule(function()
      lint.try_lint()
    end)
  end,
}
