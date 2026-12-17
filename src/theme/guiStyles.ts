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
    bgLight: '#F3F7FD',
    bgDark: '#060D1A',
    cardRadiusPx: 12,
    controlRadiusPx: 8,
    glowA: 'rgba(37, 99, 235, 0.24)',
    glowB: 'rgba(14, 165, 233, 0.18)',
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
    bgLight: '#F1FAF6',
    bgDark: '#051310',
    cardRadiusPx: 16,
    controlRadiusPx: 12,
    glowA: 'rgba(16, 185, 129, 0.25)',
    glowB: 'rgba(20, 184, 166, 0.19)',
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
    bgLight: '#FDF8F2',
    bgDark: '#120C07',
    cardRadiusPx: 12,
    controlRadiusPx: 9,
    glowA: 'rgba(245, 158, 11, 0.24)',
    glowB: 'rgba(244, 63, 94, 0.15)',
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
    bgLight: '#F7F4FE',
    bgDark: '#0D0819',
    cardRadiusPx: 14,
    controlRadiusPx: 11,
    glowA: 'rgba(139, 92, 246, 0.26)',
    glowB: 'rgba(236, 72, 153, 0.18)',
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
    bgLight: '#F5F6F8',
    bgDark: '#090A0D',
    cardRadiusPx: 6,
    controlRadiusPx: 5,
    glowA: 'rgba(148, 163, 184, 0.18)',
    glowB: 'rgba(100, 116, 139, 0.12)',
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
