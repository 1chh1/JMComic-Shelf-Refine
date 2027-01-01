import { computed, shallowRef } from 'vue'

export const palettes = {
  light: ['#ffffff', '#f7f7f8', '#f47724', '#b74a06', false],
  dark: ['#16171b', '#1c1d21', '#ff8b3d', '#ffa35c', true],
  ocean: ['#101827', '#182438', '#64acff', '#86c2ff', true],
  onyx: ['#090909', '#171717', '#ff7926', '#ffa264', true],
  sakura: ['#fff7fa', '#ffffff', '#e85a91', '#aa275d', false],
  midnight: ['#120f16', '#211a26', '#ff78ae', '#ff9cc4', true],
  mist: ['#f3fbfa', '#ffffff', '#109a91', '#006c64', false],
  violet: ['#171323', '#251d36', '#b18afa', '#c6abff', true],
} as const
export type Theme = keyof typeof palettes
export const themes = Object.keys(palettes) as Theme[]
export const effects = ['classic', 'modern', 'glass'] as const
type Effect = (typeof effects)[number]
interface Appearance {
  theme: Theme
  light: Theme
  dark: Theme
  effect: Effect
  motion: boolean
}
const defaults: Appearance = { theme: 'light', light: 'light', dark: 'dark', effect: 'classic', motion: true }
const mobile = import.meta.env.MODE === 'android'
export const appearanceKey = mobile ? 'mobile.appearance.v1' : 'view:desktopAppearance.v1'
export const legacyKey = mobile ? 'mobile.night' : 'view:desktopDarkMode'

function select(base: Appearance, theme: Theme): Appearance {
  return { ...base, theme, [palettes[theme][4] ? 'dark' : 'light']: theme }
}

function read(): Appearance {
  try {
    const raw = localStorage.getItem(appearanceKey)
    const legacy = localStorage.getItem(legacyKey)
    if (raw === null && legacy === null && localStorage.length === 0) {
      return { ...defaults, effect: 'modern' }
    }
    const fallback = select(defaults, legacy === '1' ? 'dark' : 'light')
    if (raw === null) return fallback
    try {
      const saved = JSON.parse(raw)
      if (!themes.includes(saved?.theme)) return fallback
      return select(
        {
          ...defaults,
          light: themes.includes(saved.light) && !palettes[saved.light as Theme][4] ? saved.light : 'light',
          dark: themes.includes(saved.dark) && palettes[saved.dark as Theme][4] ? saved.dark : 'dark',
          effect: effects.includes(saved.effect) ? saved.effect : 'classic',
          motion: typeof saved.motion === 'boolean' ? saved.motion : true,
        },
        saved.theme,
      )
    } catch {
      return fallback
    }
  } catch {
    return { ...defaults }
  }
}

const current = shallowRef(read())
export const appearance = computed(() => current.value)
export const isDark = computed(() => palettes[current.value.theme][4])
function save(value: Appearance) {
  current.value = value
  try {
    localStorage.setItem(appearanceKey, JSON.stringify(value))
  } catch {
    /* session only */
  }
}
// Remember a fresh install before unrelated view preferences appear. Never rewrite invalid or legacy data on read.
try {
  if (localStorage.length === 0) save(current.value)
} catch {
  /* storage disabled */
}

export function reloadAppearance() {
  current.value = read()
}
export function setTheme(theme: Theme) {
  save(select(current.value, theme))
}
export function setDarkMode(enabled: boolean) {
  setTheme(enabled ? current.value.dark : current.value.light)
}
export function setEffect(effect: Effect) {
  save({ ...current.value, effect })
}
export function setMotion(motion: boolean) {
  save({ ...current.value, motion })
}
export function resetAppearance() {
  save({ ...defaults })
}

// Resolve concrete colors once per theme. Naive UI also parses these values in JS.
export const colors = computed(() => {
  const { theme } = current.value
  const [page, panel, accent, hot, dark] = palettes[theme]
  const ink = dark ? '#f2f2f6' : '#252631'
  const muted = dark ? '#babac9' : '#656575'
  const mix = (color: string, amount: number) => {
    const channels = [1, 3, 5].map((i) => {
      const channel = (hex: string) => parseInt(hex.slice(i, i + 2), 16)
      return Math.round(channel(color) * amount + channel(panel) * (1 - amount))
    })
    return 'rgb(' + channels.join(',') + ')'
  }
  const line = mix(ink, 0.16),
    tint = mix(accent, 0.17),
    hover = mix(ink, 0.08)

  const custom = theme !== 'light' && theme !== 'dark'
  return {
    custom,
    page,
    panel,
    accent,
    hot,
    dark,
    ink,
    muted,
    line,
    tint,
    hover,
    edge: mix(ink, 0.22),
    primary: dark ? accent : hot,
    onPrimary: dark ? '#15151b' : '#ffffff',
    danger: dark ? '#ff939b' : '#b32638',
    warning: dark ? '#ffca77' : '#904400',
    owner: dark ? '#ffac60' : '#a84b06',
    other: dark ? '#79bfff' : '#175d9e',
    multi: dark ? '#cea3ff' : '#7136a3',
  }
})

export function applyAppearance() {
  const { theme, effect, motion } = current.value
  const root = document.documentElement
  root.dataset.shelfTheme = theme
  root.dataset.shelfEffect = effect
  root.toggleAttribute('data-floating', effect !== 'classic')
  root.dataset.shelfMotion = motion ? 'on' : 'off'
  const {
    custom,
    page,
    panel,
    accent,
    hot,
    ink,
    muted,
    line,
    tint,
    hover,
    edge,
    primary,
    onPrimary,
    danger,
    warning,
    owner,
    other,
    multi,
  } = colors.value
  root.toggleAttribute('data-custom-palette', custom)
  const tokens: Record<string, string> = mobile
    ? {
        'm-page': page,
        'm-panel': panel,
        'm-ink': ink,
        'm-muted': muted,
        'm-line': line,
        'm-tint': tint,
        'm-accent': hot,
      }
    : {
        'shell-canvas': page,
        'shell-side': panel,
        'shell-ink': ink,
        'shell-dim': muted,
        'shell-line': line,
        'shell-edge': edge,
        'shell-hover': hover,
        'shell-accent': accent,
        'shell-hot': hot,
        'shell-tint': tint,
        'shelf-surface': page,
        'shelf-raised': panel,
        'shelf-hover': hover,
        'shelf-border': line,
        'shelf-text': ink,
        'shelf-muted': muted,
      }
  Object.assign(tokens, {
    'ui-primary': primary,
    'ui-on-primary': onPrimary,
    'ui-danger': danger,
    'ui-warning': warning,
    'ui-owner': owner,
    'ui-other': other,
    'ui-multi': multi,
    'ui-tint': tint,
    'ui-hot': hot,
    'ui-accent': accent,
  })
  for (const [name, value] of Object.entries(tokens)) {
    if (!custom) root.style.removeProperty('--' + name)
    else root.style.setProperty('--' + name, value)
  }
  root.style.setProperty('--appearance-accent', accent)
  root.style.setProperty('--appearance-hot', hot)
}
