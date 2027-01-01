local map = vim.keymap.set
local utils = require("utils")

-- ============================================================
-- Multiple modes (Normal + Insert + Visual)
-- ============================================================

-- save from any mode, then return to normal mode
-- (":silent" hides the "file written" message, which with cmdheight=0 would replace
-- the statusline for a moment and look like flicker)
map({ "n", "i", "v" }, "<C-s>", "<cmd>silent w<CR><Esc>", { desc = "Save file" })

-- ============================================================
-- Normal mode
-- ============================================================

-- general
map("n", "<Esc>", "<cmd>nohlsearch<CR>", { desc = "Clear search highlight" })
map("n", "<leader>w", "<cmd>silent w<CR>", { desc = "Save file" })
map("n", "<leader>q", "<cmd>q<CR>", { desc = "Quit" })

-- reload nvim config from any buffer (plugins still need a restart)
map("n", "<leader>r", utils.reload_config, { desc = "Reload nvim config" })

-- search in the current file (same as typing "/"; n / N jump to the next / previous match)
map("n", "<A-f>", "/", { desc = "Search in file" })

-- keep the cursor centered after jumping
map("n", "<C-d>", "<C-d>zz", { desc = "Scroll down (centered)" })
map("n", "<C-u>", "<C-u>zz", { desc = "Scroll up (centered)" })
map("n", "n", "nzz", { desc = "Next match (centered)" })
map("n", "N", "Nzz", { desc = "Previous match (centered)" })

-- replace the word under the cursor in the whole file, confirming each match
-- (\< \> = whole word only; <C-r><C-w> inserts the word; <Left>s put cursor before the flags)
map("n", "<leader>S", [[:%s/\<<C-r><C-w>\>//gc<Left><Left><Left>]], { desc = "Replace word under cursor" })

-- move the current line up/down
map("n", "<A-j>", "<cmd>m .+1<CR>==", { desc = "Move line down" })
map("n", "<A-k>", "<cmd>m .-2<CR>==", { desc = "Move line up" })

-- open a terminal in a horizontal split at the bottom, ready to type
map("n", "<leader>t", utils.open_terminal, { desc = "Open terminal" })

-- open a new empty tab
map("n", "<leader>T", utils.new_tab, { desc = "New tab (empty buffer)" })

-- create / manage splits and buffers
map("n", "<A-v>", "<cmd>vsplit<CR>", { desc = "Split vertically" })
map("n", "<A-h>", "<cmd>split<CR>", { desc = "Split horizontally" })
map("n", "<A-x>", utils.close_split, { desc = "Close split (window)" })
map("n", "<A-d>", utils.close_buffer, { desc = "Close buffer (file)" })
map("n", "<A-=>", "<C-w>=", { desc = "Equalize split sizes" })

-- resize splits
map("n", "<C-Up>", "<cmd>resize +2<CR>", { desc = "Increase split height" })
map("n", "<C-Down>", "<cmd>resize -2<CR>", { desc = "Decrease split height" })
map("n", "<C-Left>", "<cmd>vertical resize -2<CR>", { desc = "Decrease split width" })
map("n", "<C-Right>", "<cmd>vertical resize +2<CR>", { desc = "Increase split width" })

-- move between splits
map("n", "<C-h>", "<C-w>h", { desc = "Go to left split" })
map("n", "<C-j>", "<C-w>j", { desc = "Go to lower split" })
map("n", "<C-k>", "<C-w>k", { desc = "Go to upper split" })
map("n", "<C-l>", "<C-w>l", { desc = "Go to right split" })

-- comment
map("n", "<C-/>", "gcc", { remap = true, desc = "Toggle comment line" })
map("n", "<C-_>", "gcc", { remap = true, desc = "Toggle comment line (Terminal)" })

-- duplicate
map("n", "<S-A-Down>", ":t.<CR>", { desc = "Duplicate line down" })

-- Select line/text in line
map("n", "<S-Down>", "Vj", { desc = "Select line down" })
map("n", "<S-Up>", "Vk", { desc = "Select line up" })
map("n", "<S-Left>", "vh", { desc = "Select char left" })
map("n", "<S-Right>", "vl", { desc = "Select char right" })
map("n", "<C-S-Left>", "vb", { desc = "Select word left" })
map("n", "<C-S-Right>", "ve", { desc = "Select word right" })
map("n", "<S-Home>", "v^", { desc = "Select to start of line" })
map("n", "<S-End>", "v$", { desc = "Select to end of line" })
-- map("n", "<C-h>", "b", { desc = "Move word left" })
-- map("n", "<C-l>", "w", { desc = "Move word right" })

--
map("n", "<A-S-d>", '"_dd', { desc = "Delete line without yank" })

-- ============================================================
-- Insert mode
-- ============================================================

-- comment
map("i", "<C-/>", "<Esc>gccA", { remap = true, desc = "Toggle comment in insert mode" })
map("i", "<C-_>", "<Esc>gccA", { remap = true, desc = "Toggle comment in insert mode (Terminal) " })

-- duplicate
map("i", "<S-A-Down>", "<Esc>:t.<CR>gi", { desc = "Duplicate line down" })

-- Select line/text in line
map("i", "<S-Down>", "<Esc>Vj", { desc = "Select line down" })
map("i", "<S-Up>", "<Esc>Vk", { desc = "Select line up" })
map("i", "<S-Left>", "<Esc>vh", { desc = "Select char left" })
map("i", "<S-Right>", "<Esc>vl", { desc = "Select char right" })
map("i", "<C-S-Left>", "<Esc>vb", { desc = "Select word left" })
map("i", "<C-S-Right>", "<Esc>ve", { desc = "Select word right" })
map("i", "<S-Home>", "<Esc>v^", { desc = "Select to start of line" })
map("i", "<S-End>", "<Esc>v$", { desc = "Select to end of line" })
-- map("i", "<C-h>", "<C-o>b", { desc = "Move word left in insert mode" })
-- map("i", "<C-l>", "<C-o>w", { desc = "Move word right in insert mode" })

--
map("i", "<A-S-d>", '<Esc>"_ddi', { desc = "Delete line in insert mode" })

-- ============================================================
-- Visual mode
-- ============================================================

-- indent and keep the selection (default drops it after each indent)
map("v", "<", "<gv", { desc = "Indent left (keep selection)" })
map("v", ">", ">gv", { desc = "Indent right (keep selection)" })

-- paste over the selection without overwriting the unnamed register
-- ("_d deletes into the black hole register, then P pastes before the cursor)
map("v", "p", [["_dP]], { desc = "Paste without losing the copied text" })

-- move the selected lines up/down and re-indent
map("v", "<A-j>", ":m '>+1<CR>gv=gv", { desc = "Move selection down" })
map("v", "<A-k>", ":m '<-2<CR>gv=gv", { desc = "Move selection up" })

-- comment
map("v", "<C-/>", "gc", { remap = true, desc = "Toggle Comment Selection" })
map("v", "<C-_>", "gc", { remap = true, desc = "Toggle Comment Selection (Terminal)" })

-- ============================================================
-- Command-line mode
-- ============================================================
-- (nothing yet)

-- ============================================================
-- Terminal mode
-- ============================================================

-- leave terminal mode (plain <Esc> is passed to the shell/programs)
map("t", "<Esc><Esc>", "<C-\\><C-n>", { desc = "Terminal: back to normal mode" })
