-- Neovim, in pieces. Each module under lua/kirei/ does one thing and can be
-- dropped by deleting its line here; servers live in lsp/, one per file.

-- Lua modules, compiled and cached: a faster start.
vim.loader.enable()

require("kirei.options")    -- how the editor behaves and looks
require("kirei.keymaps")    -- keys that need no plugin
require("kirei.autocmds")   -- yank flash, last position
require("kirei.pack")       -- the plugins, through vim.pack, pinned in the lock
require("kirei.theme")      -- rose-pine, coloured by kirei when it's there
require("kirei.statusline") -- one line, no plugin
require("kirei.treesitter") -- highlighting and folds; parsers fetched as needed
require("kirei.project")    -- the working directory follows the project
require("kirei.pick")       -- files, grep, buffers, help: mini.pick
require("kirei.git")        -- changed lines in the gutter: mini.diff
require("kirei.lsp")        -- servers from lsp/, completion, diagnostics
require("kirei.tree")       -- the project as a sidebar: nvim-tree
require("kirei.start")      -- an ensō and recent projects, when started bare
require("kirei.clue")       -- what can follow <Space>, g, z, [ ], when you pause
