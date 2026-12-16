import type { GuiStyle, ThemeMode } from '../types';

export interface GuiStyleToken {
  id: GuiStyle;
  seedColor: string;
  primaryLight: string;
  primaryDark: string;
  primaryContainerLight: string;
  primaryContainerDark: string;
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
    primaryDark: '#93C5FD',
    primaryContainerLight: '#DBEAFE',
    primaryContainerDark: '#1E3A5F',
    cardRadiusPx: 10,
    controlRadiusPx: 8,
    glowA: 'rgba(37, 99, 235, 0.16)',
    glowB: 'rgba(14, 165, 233, 0.12)',
  },
  emerald: {
    id: 'emerald',
    seedColor: '#059669',
    primaryLight: '#047857',
    primaryDark: '#6EE7B7',
    primaryContainerLight: '#D1FAE5',
    primaryContainerDark: '#064E3B',
    cardRadiusPx: 16,
    controlRadiusPx: 12.8,
    glowA: 'rgba(5, 150, 105, 0.17)',
    glowB: 'rgba(20, 184, 166, 0.13)',
  },
  amberStudio: {
    id: 'amberStudio',
    seedColor: '#D97706',
    primaryLight: '#B45309',
    primaryDark: '#FCD34D',
    primaryContainerLight: '#FEF3C7',
    primaryContainerDark: '#78350F',
    cardRadiusPx: 12,
    controlRadiusPx: 9.6,
    glowA: 'rgba(217, 119, 6, 0.16)',
    glowB: 'rgba(245, 158, 11, 0.11)',
  },
  auroraViolet: {
    id: 'auroraViolet',
    seedColor: '#7C3AED',
    primaryLight: '#6D28D9',
    primaryDark: '#C4B5FD',
    primaryContainerLight: '#EDE9FE',
    primaryContainerDark: '#4C1D95',
    cardRadiusPx: 14,
    controlRadiusPx: 11.2,
    glowA: 'rgba(124, 58, 237, 0.17)',
    glowB: 'rgba(236, 72, 153, 0.11)',
  },
  monochrome: {
    id: 'monochrome',
    seedColor: '#475569',
    primaryLight: '#334155',
    primaryDark: '#CBD5E1',
    primaryContainerLight: '#E2E8F0',
    primaryContainerDark: '#1E293B',
    cardRadiusPx: 6,
    controlRadiusPx: 4.8,
    glowA: 'rgba(100, 116, 139, 0.14)',
    glowB: 'rgba(148, 163, 184, 0.09)',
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
