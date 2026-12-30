import Discover from './screens/Discover.vue'
import Favorite from './screens/FavoriteScreen.vue'
import Local from './screens/TasksScreen.vue'
import Ai from './screens/AiScreen.vue'
import Settings from './screens/SettingsScreen.vue'
import type { MobileScreen } from './useNavStack'
export const SHELL_SCREEN_COMPONENTS = {discover:Discover,favorite:Favorite,ai:Ai,local:Local,settings:Settings}
export const SHELL_SCREENS = ['discover','favorite','ai','local','settings'] as const
export type ShellScreen = typeof SHELL_SCREENS[number]
export function isShellScreen(s:MobileScreen): s is ShellScreen { return SHELL_SCREENS.some(k=>k===s) }
