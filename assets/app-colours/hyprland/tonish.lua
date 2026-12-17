-- Hyprland's colours in tonish's colour scheme, which tonish writes at every
-- change of it, and which Hyprland reads again at once. For your own config:
--   require("tonish").palette   every role of the scheme as bare hex, such
--                               as "98a0b3", by its name below;
--   require("tonish").mode      the side tonish shows, "light" or "dark";
--   require("tonish").apply_theme()
--                               the window borders', the groups', the
--                               background's and the shadow's colours.
-- tonish writes over this file, so take what you want from it rather than
-- change it.

local palette = {
    background                 = "{{colors.background.default.hex_stripped}}",
    error                      = "{{colors.error.default.hex_stripped}}",
    error_container            = "{{colors.error_container.default.hex_stripped}}",
    hover                      = "{{colors.hover.default.hex_stripped}}",
    inverse_on_surface         = "{{colors.inverse_on_surface.default.hex_stripped}}",
    inverse_primary            = "{{colors.inverse_primary.default.hex_stripped}}",
    inverse_surface            = "{{colors.inverse_surface.default.hex_stripped}}",
    on_background              = "{{colors.on_background.default.hex_stripped}}",
    on_error                   = "{{colors.on_error.default.hex_stripped}}",
    on_error_container         = "{{colors.on_error_container.default.hex_stripped}}",
    on_hover                   = "{{colors.on_hover.default.hex_stripped}}",
    on_primary                 = "{{colors.on_primary.default.hex_stripped}}",
    on_primary_container       = "{{colors.on_primary_container.default.hex_stripped}}",
    on_primary_fixed           = "{{colors.on_primary_fixed.default.hex_stripped}}",
    on_primary_fixed_variant   = "{{colors.on_primary_fixed_variant.default.hex_stripped}}",
    on_secondary               = "{{colors.on_secondary.default.hex_stripped}}",
    on_secondary_container     = "{{colors.on_secondary_container.default.hex_stripped}}",
    on_secondary_fixed         = "{{colors.on_secondary_fixed.default.hex_stripped}}",
    on_secondary_fixed_variant = "{{colors.on_secondary_fixed_variant.default.hex_stripped}}",
    on_success                 = "{{colors.on_success.default.hex_stripped}}",
    on_surface                 = "{{colors.on_surface.default.hex_stripped}}",
    on_surface_variant         = "{{colors.on_surface_variant.default.hex_stripped}}",
    on_tertiary                = "{{colors.on_tertiary.default.hex_stripped}}",
    on_tertiary_container      = "{{colors.on_tertiary_container.default.hex_stripped}}",
    on_tertiary_fixed          = "{{colors.on_tertiary_fixed.default.hex_stripped}}",
    on_tertiary_fixed_variant  = "{{colors.on_tertiary_fixed_variant.default.hex_stripped}}",
    on_warning                 = "{{colors.on_warning.default.hex_stripped}}",
    on_warning_container       = "{{colors.on_warning_container.default.hex_stripped}}",
    outline                    = "{{colors.outline.default.hex_stripped}}",
    outline_variant            = "{{colors.outline_variant.default.hex_stripped}}",
    primary                    = "{{colors.primary.default.hex_stripped}}",
    primary_container          = "{{colors.primary_container.default.hex_stripped}}",
    primary_fixed              = "{{colors.primary_fixed.default.hex_stripped}}",
    primary_fixed_dim          = "{{colors.primary_fixed_dim.default.hex_stripped}}",
    scrim                      = "{{colors.scrim.default.hex_stripped}}",
    secondary                  = "{{colors.secondary.default.hex_stripped}}",
    secondary_container        = "{{colors.secondary_container.default.hex_stripped}}",
    secondary_fixed            = "{{colors.secondary_fixed.default.hex_stripped}}",
    secondary_fixed_dim        = "{{colors.secondary_fixed_dim.default.hex_stripped}}",
    shadow                     = "{{colors.shadow.default.hex_stripped}}",
    source_color               = "{{colors.source_color.default.hex_stripped}}",
    success                    = "{{colors.success.default.hex_stripped}}",
    surface                    = "{{colors.surface.default.hex_stripped}}",
    surface_bright             = "{{colors.surface_bright.default.hex_stripped}}",
    surface_container          = "{{colors.surface_container.default.hex_stripped}}",
    surface_container_high     = "{{colors.surface_container_high.default.hex_stripped}}",
    surface_container_highest  = "{{colors.surface_container_highest.default.hex_stripped}}",
    surface_container_low      = "{{colors.surface_container_low.default.hex_stripped}}",
    surface_container_lowest   = "{{colors.surface_container_lowest.default.hex_stripped}}",
    surface_dim                = "{{colors.surface_dim.default.hex_stripped}}",
    surface_tint               = "{{colors.surface_tint.default.hex_stripped}}",
    surface_variant            = "{{colors.surface_variant.default.hex_stripped}}",
    terminal_background        = "{{colors.terminal_background.default.hex_stripped}}",
    terminal_bright_black      = "{{colors.terminal_bright_black.default.hex_stripped}}",
    terminal_bright_blue       = "{{colors.terminal_bright_blue.default.hex_stripped}}",
    terminal_bright_cyan       = "{{colors.terminal_bright_cyan.default.hex_stripped}}",
    terminal_bright_green      = "{{colors.terminal_bright_green.default.hex_stripped}}",
    terminal_bright_magenta    = "{{colors.terminal_bright_magenta.default.hex_stripped}}",
    terminal_bright_red        = "{{colors.terminal_bright_red.default.hex_stripped}}",
    terminal_bright_white      = "{{colors.terminal_bright_white.default.hex_stripped}}",
    terminal_bright_yellow     = "{{colors.terminal_bright_yellow.default.hex_stripped}}",
    terminal_cursor            = "{{colors.terminal_cursor.default.hex_stripped}}",
    terminal_cursor_text       = "{{colors.terminal_cursor_text.default.hex_stripped}}",
    terminal_foreground        = "{{colors.terminal_foreground.default.hex_stripped}}",
    terminal_normal_black      = "{{colors.terminal_normal_black.default.hex_stripped}}",
    terminal_normal_blue       = "{{colors.terminal_normal_blue.default.hex_stripped}}",
    terminal_normal_cyan       = "{{colors.terminal_normal_cyan.default.hex_stripped}}",
    terminal_normal_green      = "{{colors.terminal_normal_green.default.hex_stripped}}",
    terminal_normal_magenta    = "{{colors.terminal_normal_magenta.default.hex_stripped}}",
    terminal_normal_red        = "{{colors.terminal_normal_red.default.hex_stripped}}",
    terminal_normal_white      = "{{colors.terminal_normal_white.default.hex_stripped}}",
    terminal_normal_yellow     = "{{colors.terminal_normal_yellow.default.hex_stripped}}",
    terminal_selection_bg      = "{{colors.terminal_selection_bg.default.hex_stripped}}",
    terminal_selection_fg      = "{{colors.terminal_selection_fg.default.hex_stripped}}",
    tertiary                   = "{{colors.tertiary.default.hex_stripped}}",
    tertiary_container         = "{{colors.tertiary_container.default.hex_stripped}}",
    tertiary_fixed             = "{{colors.tertiary_fixed.default.hex_stripped}}",
    tertiary_fixed_dim         = "{{colors.tertiary_fixed_dim.default.hex_stripped}}",
    text_bright_black          = "{{colors.text_bright_black.default.hex_stripped}}",
    text_bright_blue           = "{{colors.text_bright_blue.default.hex_stripped}}",
    text_bright_cyan           = "{{colors.text_bright_cyan.default.hex_stripped}}",
    text_bright_green          = "{{colors.text_bright_green.default.hex_stripped}}",
    text_bright_magenta        = "{{colors.text_bright_magenta.default.hex_stripped}}",
    text_bright_red            = "{{colors.text_bright_red.default.hex_stripped}}",
    text_bright_white          = "{{colors.text_bright_white.default.hex_stripped}}",
    text_bright_yellow         = "{{colors.text_bright_yellow.default.hex_stripped}}",
    text_foreground            = "{{colors.text_foreground.default.hex_stripped}}",
    text_normal_black          = "{{colors.text_normal_black.default.hex_stripped}}",
    text_normal_blue           = "{{colors.text_normal_blue.default.hex_stripped}}",
    text_normal_cyan           = "{{colors.text_normal_cyan.default.hex_stripped}}",
    text_normal_green          = "{{colors.text_normal_green.default.hex_stripped}}",
    text_normal_magenta        = "{{colors.text_normal_magenta.default.hex_stripped}}",
    text_normal_red            = "{{colors.text_normal_red.default.hex_stripped}}",
    text_normal_white          = "{{colors.text_normal_white.default.hex_stripped}}",
    text_normal_yellow         = "{{colors.text_normal_yellow.default.hex_stripped}}",
    warning                    = "{{colors.warning.default.hex_stripped}}",
    warning_container          = "{{colors.warning_container.default.hex_stripped}}",
}

local function rgb(name)
    return "rgb(" .. palette[name] .. ")"
end

local function apply_theme()
    local quiet, locked = rgb("surface_container"), rgb("error_container")
    hl.config({
        general = {
            col = {
                active_border = rgb("primary"),
                inactive_border = quiet,
            },
        },
        group = {
            col = {
                border_active = rgb("tertiary"),
                border_inactive = quiet,
                border_locked_active = rgb("error"),
                border_locked_inactive = locked,
            },
            groupbar = {
                col = {
                    active = rgb("tertiary"),
                    inactive = quiet,
                    locked_active = rgb("error"),
                    locked_inactive = locked,
                },
                text_color = rgb("on_tertiary"),
                text_color_inactive = rgb("on_surface_variant"),
                text_color_locked_active = rgb("on_error"),
                text_color_locked_inactive = rgb("on_error_container"),
            },
        },
        misc = {
            background_color = rgb("surface"),
        },
        decoration = {
            shadow = {
                color = "rgba(" .. palette.shadow .. "ee)",
            },
        },
    })
end

return {
    palette = palette,
    mode = "{{mode}}",
    apply_theme = apply_theme,
}
