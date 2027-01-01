import { computed } from 'vue'
import type { GlobalThemeOverrides } from 'naive-ui'
import { colors } from './appearance'

// Preserve the original provider overrides exactly for classic light and dark.
export const themeOverrides = computed<GlobalThemeOverrides>(() => {
  const c = colors.value
  const primary = c.custom ? c.primary : '#FF7A00'
  const foreground = c.custom ? c.onPrimary : '#FFF'
  const hover = c.custom ? (c.dark ? c.hot : c.primary) : '#FFB152'
  const desktop = import.meta.env.MODE !== 'android'
  return {
    common: {
      primaryColor: primary,
      primaryColorHover: hover,
      primaryColorPressed: c.custom ? c.primary : '#D96200',
      primaryColorSuppl: hover,
      borderRadius: '4px',
      borderRadiusSmall: '3px',
      heightMedium: '32px',
      ...(c.custom && {
        bodyColor: c.page,
        cardColor: c.panel,
        modalColor: c.panel,
        popoverColor: c.panel,
        tableColor: c.page,
        tableHeaderColor: c.panel,
        inputColor: c.page,
        actionColor: c.panel,
        hoverColor: c.hover,
        pressedColor: c.tint,
        borderColor: c.edge,
        dividerColor: c.line,
        textColor1: c.ink,
        textColor2: c.ink,
        textColor3: c.muted,
        placeholderColor: c.muted,
      }),
    },
    Button: {
      paddingSmall: '0 8px',
      paddingMedium: '0 12px',
      ...(c.custom && {
        textColorPrimary: foreground,
        textColorHoverPrimary: foreground,
        textColorPressedPrimary: foreground,
        textColorFocusPrimary: foreground,
      }),
    },
    ...((desktop || c.custom) && {
      Radio: { buttonColorActive: primary, buttonTextColorActive: foreground },
      Dropdown: {
        ...(desktop && { borderRadius: '5px', padding: '6px 2px', optionHeightMedium: '28px' }),
        optionColorHover: primary,
        optionTextColorHover: foreground,
      },
    }),
  }
})
