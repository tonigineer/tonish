-- Neovim's colour scheme "tonish", which tonish writes from its colour scheme
-- at every change of it, in the side it shows, and which every running Neovim
-- that shows it loads again at once. Pick it with :colorscheme tonish. Set
-- colours of your own in an autocommand on ColorScheme for the pattern
-- "tonish", as tonish writes over this file. The windows, menus and messages
-- take the scheme's surfaces and accents, and the code its terminal colours,
-- as base16 schemes do, so that a scheme's own colours for code show.

-- Set before `highlight clear`, which unsets g:colors_name: with the name
-- still set, a change of 'background' would load the scheme again from
-- inside itself.
vim.o.background = "{{mode}}"
vim.cmd.highlight("clear")
if vim.fn.exists("syntax_on") == 1 then
    vim.cmd.syntax("reset")
end
vim.g.colors_name = "tonish"

local c = {
    surface                   = "{{colors.surface.default.hex}}",
    on_surface                = "{{colors.on_surface.default.hex}}",
    on_surface_variant        = "{{colors.on_surface_variant.default.hex}}",
    surface_container_lowest  = "{{colors.surface_container_lowest.default.hex}}",
    surface_container_low     = "{{colors.surface_container_low.default.hex}}",
    surface_container         = "{{colors.surface_container.default.hex}}",
    surface_container_high    = "{{colors.surface_container_high.default.hex}}",
    surface_container_highest = "{{colors.surface_container_highest.default.hex}}",
    outline                   = "{{colors.outline.default.hex}}",
    outline_variant           = "{{colors.outline_variant.default.hex}}",
    primary                   = "{{colors.primary.default.hex}}",
    on_primary                = "{{colors.on_primary.default.hex}}",
    primary_container         = "{{colors.primary_container.default.hex}}",
    on_primary_container      = "{{colors.on_primary_container.default.hex}}",
    secondary                 = "{{colors.secondary.default.hex}}",
    secondary_container       = "{{colors.secondary_container.default.hex}}",
    on_secondary_container    = "{{colors.on_secondary_container.default.hex}}",
    tertiary                  = "{{colors.tertiary.default.hex}}",
    on_tertiary               = "{{colors.on_tertiary.default.hex}}",
    error                     = "{{colors.error.default.hex}}",
    foreground                = "{{colors.terminal_foreground.default.hex}}",
    black                     = "{{colors.terminal_normal_black.default.hex}}",
    red                       = "{{colors.terminal_normal_red.default.hex}}",
    green                     = "{{colors.terminal_normal_green.default.hex}}",
    yellow                    = "{{colors.terminal_normal_yellow.default.hex}}",
    blue                      = "{{colors.terminal_normal_blue.default.hex}}",
    magenta                   = "{{colors.terminal_normal_magenta.default.hex}}",
    cyan                      = "{{colors.terminal_normal_cyan.default.hex}}",
    white                     = "{{colors.terminal_normal_white.default.hex}}",
    bright_black              = "{{colors.terminal_bright_black.default.hex}}",
    bright_red                = "{{colors.terminal_bright_red.default.hex}}",
    bright_green              = "{{colors.terminal_bright_green.default.hex}}",
    bright_yellow             = "{{colors.terminal_bright_yellow.default.hex}}",
    bright_blue               = "{{colors.terminal_bright_blue.default.hex}}",
    bright_magenta            = "{{colors.terminal_bright_magenta.default.hex}}",
    bright_cyan               = "{{colors.terminal_bright_cyan.default.hex}}",
    bright_white              = "{{colors.terminal_bright_white.default.hex}}",
}

-- `colour` laid over the surface at `alpha`, for the diffs' backgrounds,
-- where the colour itself would hide the text on it.
local function over_surface(colour, alpha)
    local mixed = "#"
    for i = 2, 6, 2 do
        local top = tonumber(colour:sub(i, i + 1), 16)
        local under = tonumber(c.surface:sub(i, i + 1), 16)
        mixed = mixed .. string.format("%02x", math.floor(top * alpha + under * (1 - alpha) + 0.5))
    end
    return mixed
end

local groups = {
    Normal       = { fg = c.on_surface, bg = c.surface },
    NormalFloat  = { fg = c.on_surface, bg = c.surface_container },
    FloatBorder  = { fg = c.outline_variant, bg = c.surface_container },
    Pmenu        = { fg = c.on_surface, bg = c.surface_container },
    PmenuSel     = { fg = c.on_primary_container, bg = c.primary_container },
    WinSeparator = { fg = c.outline_variant },
    NonText      = { fg = c.outline_variant },
    CursorLine   = { bg = c.surface_container_low },
    CursorLineNr = { fg = c.primary, bold = true },
    LineNr       = { fg = c.outline },
    SignColumn   = {},
    Folded       = { fg = c.on_surface_variant, bg = c.surface_container_low },
    Visual       = { bg = c.surface_container_highest },
    Search       = { fg = c.on_secondary_container, bg = c.secondary_container },
    IncSearch    = { fg = c.on_primary, bg = c.primary },
    CurSearch    = { fg = c.on_primary, bg = c.primary },
    MatchParen   = { fg = c.primary, bold = true },
    StatusLine   = { fg = c.on_surface, bg = c.surface_container_high },
    StatusLineNC = { fg = c.on_surface_variant, bg = c.surface_container },
    TabLine      = { fg = c.on_surface_variant, bg = c.surface_container },
    TabLineSel   = { fg = c.on_surface, bg = c.surface, bold = true },
    TabLineFill  = { bg = c.surface_container },
    Directory    = { fg = c.primary },
    Title        = { fg = c.primary, bold = true },
    ErrorMsg     = { fg = c.error },
    WarningMsg   = { fg = c.tertiary },
    MoreMsg      = { fg = c.secondary },
    Question     = { fg = c.secondary },

    DiffAdd    = { bg = over_surface(c.green, 0.2) },
    DiffChange = { bg = over_surface(c.yellow, 0.15) },
    DiffDelete = { bg = over_surface(c.red, 0.2) },
    DiffText   = { bg = over_surface(c.yellow, 0.35) },
    Added      = { fg = c.green },
    Changed    = { fg = c.yellow },
    Removed    = { fg = c.red },

    DiagnosticError = { fg = c.error },
    DiagnosticWarn  = { fg = c.tertiary },
    DiagnosticInfo  = { fg = c.primary },
    DiagnosticHint  = { fg = c.secondary },

    Comment    = { fg = c.bright_black, italic = true },
    String     = { fg = c.green },
    Character  = { fg = c.green },
    Constant   = { fg = c.magenta },
    Number     = { fg = c.magenta },
    Boolean    = { fg = c.magenta },
    Identifier = { fg = c.foreground },
    Function   = { fg = c.blue },
    Statement  = { fg = c.red },
    Keyword    = { fg = c.red },
    Operator   = { fg = c.cyan },
    PreProc    = { fg = c.yellow },
    Type       = { fg = c.yellow },
    Special    = { fg = c.cyan },
    Delimiter  = { fg = c.foreground },
    Todo       = { fg = c.on_tertiary, bg = c.tertiary },
    Error      = { fg = c.error },

    -- Neovim 0.13 links the other Tree-sitter and LSP groups to the ones
    -- above, but gives this one, as it does Delimiter, a grey of its own.
    ["@variable"] = { fg = c.foreground },
}

for name, spec in pairs(groups) do
    vim.api.nvim_set_hl(0, name, spec)
end

for i, colour in ipairs({
    c.black, c.red, c.green, c.yellow, c.blue, c.magenta, c.cyan, c.white,
    c.bright_black, c.bright_red, c.bright_green, c.bright_yellow,
    c.bright_blue, c.bright_magenta, c.bright_cyan, c.bright_white,
}) do
    vim.g["terminal_color_" .. (i - 1)] = colour
end
