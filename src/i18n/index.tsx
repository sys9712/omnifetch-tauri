import { createContext, useContext } from 'react';
import { en } from './en';
import { zhTW, type TranslationDict } from './zh-TW';

export function resolveLocale(localeCode: string | null): 'zh-TW' | 'en' {
  if (localeCode === 'en') return 'en';
  if (localeCode === 'zh_TW' || localeCode === 'zh-TW') return 'zh-TW';
  if (typeof navigator !== 'undefined') {
    const lang = navigator.language.toLowerCase();
    if (lang.startsWith('zh')) return 'zh-TW';
  }
  return 'en';
}

export function getDictionary(localeCode: string | null): TranslationDict {
  return resolveLocale(localeCode) === 'zh-TW' ? zhTW : en;
}

const I18nContext = createContext<TranslationDict>(zhTW);

export const I18nProvider = I18nContext.Provider;

export function useI18n(): TranslationDict {
  return useContext(I18nContext);
}
