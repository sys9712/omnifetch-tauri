import type { GuiStyle, ThemeMode } from '../types';

/**
 * 單一介面視覺風格（GuiStyle）的色彩與幾何權杖定義：
 * 每套風格皆擁有獨立的主色漸層終點、背景微調色調與雙向光暈，避免切換風格時畫面單調雷同。
 */
export interface GuiStyleToken {
  id: GuiStyle;
  seedColor: string;
  primaryLight: string;
  primaryEndLight: string;
  primaryDark: string;
  primaryEndDark: string;
  primaryContainerLight: string;
  primaryContainerDark: string;
  bgLight: string;
  bgDark: string;
  surfaceLight: string;
  surfaceDark: string;
  surfaceSolidLight: string;
  surfaceSolidDark: string;
  borderLight: string;
  borderDark: string;
  cardRadiusPx: number;
  controlRadiusPx: number;
  glowA: string;
  glowB: string;
}

export const GUI_STYLE_TOKENS: Record<GuiStyle, GuiStyleToken> = {
  proBlue: {
    id: 'proBlue',
    seedColor: '#2563EB',
    primaryLight: '#1D4ED8',
    primaryEndLight: '#0284C7',
    primaryDark: '#60A5FA',
    primaryEndDark: '#38BDF8',
    primaryContainerLight: '#DBEAFE',
    primaryContainerDark: '#172E54',
    bgLight: '#EEF4FD',
    bgDark: '#071124',
    surfaceLight: 'rgba(255, 255, 255, 0.84)',
    surfaceDark: 'rgba(13, 25, 48, 0.78)',
    surfaceSolidLight: '#FFFFFF',
    surfaceSolidDark: '#0D1930',
    borderLight: 'rgba(37, 99, 235, 0.18)',
    borderDark: 'rgba(96, 165, 250, 0.24)',
    cardRadiusPx: 12,
    controlRadiusPx: 8,
    glowA: 'rgba(37, 99, 235, 0.34)',
    glowB: 'rgba(14, 165, 233, 0.24)',
  },
  emerald: {
    id: 'emerald',
    seedColor: '#059669',
    primaryLight: '#047857',
    primaryEndLight: '#0D9488',
    primaryDark: '#34D399',
    primaryEndDark: '#2DD4BF',
    primaryContainerLight: '#D1FAE5',
    primaryContainerDark: '#064E3B',
    bgLight: '#ECF9F3',
    bgDark: '#051A15',
    surfaceLight: 'rgba(255, 255, 255, 0.84)',
    surfaceDark: 'rgba(9, 34, 28, 0.80)',
    surfaceSolidLight: '#FFFFFF',
    surfaceSolidDark: '#09221C',
    borderLight: 'rgba(5, 150, 105, 0.20)',
    borderDark: 'rgba(52, 211, 153, 0.24)',
    cardRadiusPx: 16,
    controlRadiusPx: 12,
    glowA: 'rgba(16, 185, 129, 0.34)',
    glowB: 'rgba(20, 184, 166, 0.25)',
  },
  amberStudio: {
    id: 'amberStudio',
    seedColor: '#D97706',
    primaryLight: '#B45309',
    primaryEndLight: '#EA580C',
    primaryDark: '#FBBF24',
    primaryEndDark: '#FB923C',
    primaryContainerLight: '#FEF3C7',
    primaryContainerDark: '#5C2B0B',
    bgLight: '#FDF5EB',
    bgDark: '#1A1008',
    surfaceLight: 'rgba(255, 252, 247, 0.86)',
    surfaceDark: 'rgba(36, 22, 12, 0.80)',
    surfaceSolidLight: '#FFFCF7',
    surfaceSolidDark: '#24160C',
    borderLight: 'rgba(217, 119, 6, 0.22)',
    borderDark: 'rgba(251, 191, 36, 0.24)',
    cardRadiusPx: 12,
    controlRadiusPx: 9,
    glowA: 'rgba(245, 158, 11, 0.32)',
    glowB: 'rgba(244, 63, 94, 0.20)',
  },
  auroraViolet: {
    id: 'auroraViolet',
    seedColor: '#7C3AED',
    primaryLight: '#6D28D9',
    primaryEndLight: '#C026D3',
    primaryDark: '#A78BFA',
    primaryEndDark: '#F472B6',
    primaryContainerLight: '#EDE9FE',
    primaryContainerDark: '#3B176E',
    bgLight: '#F4EEFD',
    bgDark: '#130A24',
    surfaceLight: 'rgba(255, 255, 255, 0.84)',
    surfaceDark: 'rgba(27, 16, 48, 0.80)',
    surfaceSolidLight: '#FFFFFF',
    surfaceSolidDark: '#1B1030',
    borderLight: 'rgba(124, 58, 237, 0.20)',
    borderDark: 'rgba(167, 139, 250, 0.26)',
    cardRadiusPx: 14,
    controlRadiusPx: 11,
    glowA: 'rgba(139, 92, 246, 0.36)',
    glowB: 'rgba(236, 72, 153, 0.25)',
  },
  monochrome: {
    id: 'monochrome',
    seedColor: '#475569',
    primaryLight: '#1E293B',
    primaryEndLight: '#475569',
    primaryDark: '#E2E8F0',
    primaryEndDark: '#94A3B8',
    primaryContainerLight: '#E2E8F0',
    primaryContainerDark: '#1E293B',
    bgLight: '#F1F3F6',
    bgDark: '#0B0C10',
    surfaceLight: 'rgba(255, 255, 255, 0.88)',
    surfaceDark: 'rgba(22, 24, 30, 0.84)',
    surfaceSolidLight: '#FFFFFF',
    surfaceSolidDark: '#16181E',
    borderLight: 'rgba(100, 116, 139, 0.24)',
    borderDark: 'rgba(148, 163, 184, 0.22)',
    cardRadiusPx: 6,
    controlRadiusPx: 5,
    glowA: 'rgba(148, 163, 184, 0.20)',
    glowB: 'rgba(100, 116, 139, 0.14)',
  },
  // 玫瑰緋：高質感深緋紅與粉玫漸層，搭配柔和玫粉底色與暖光暈，完成 3×2 風格矩陣
  roseCrimson: {
    id: 'roseCrimson',
    seedColor: '#E11D48',
    primaryLight: '#BE123C',
    primaryEndLight: '#EC4899',
    primaryDark: '#FB7185',
    primaryEndDark: '#F472B6',
    primaryContainerLight: '#FFE4E6',
    primaryContainerDark: '#5B122A',
    bgLight: '#FDF2F6',
    bgDark: '#1D0B14',
    surfaceLight: 'rgba(255, 250, 252, 0.86)',
    surfaceDark: 'rgba(38, 15, 27, 0.82)',
    surfaceSolidLight: '#FFFAFC',
    surfaceSolidDark: '#260F1B',
    borderLight: 'rgba(225, 29, 72, 0.20)',
    borderDark: 'rgba(251, 113, 133, 0.26)',
    cardRadiusPx: 14,
    controlRadiusPx: 10,
    glowA: 'rgba(225, 29, 72, 0.34)',
    glowB: 'rgba(236, 72, 153, 0.24)',
  },
};

export function resolveIsDark(mode: ThemeMode): boolean {
  if (mode === 'dark') return true;
  if (mode === 'light') return false;
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    return window.matchMedia('(prefers-color-scheme: dark)').matches;
  }
  return false;
}
