import React, { createContext, useContext } from 'react';
import type { Language } from '../../shared/types';
import { translations, type Translations } from './translations';

interface LanguageContextValue {
  language: Language;
  t: Translations;
  setLanguage: (lang: Language) => void;
}

const LanguageContext = createContext<LanguageContextValue>({
  language: 'en',
  t: translations.en,
  setLanguage: () => undefined,
});

interface Props {
  language: Language;
  setLanguage: (lang: Language) => void;
  children: React.ReactNode;
}

export function LanguageProvider({ language, setLanguage, children }: Props) {
  return (
    <LanguageContext.Provider value={{ language, t: translations[language], setLanguage }}>
      {children}
    </LanguageContext.Provider>
  );
}

export function useT(): Translations {
  return useContext(LanguageContext).t;
}

export function useLanguage() {
  const { language, setLanguage } = useContext(LanguageContext);
  return { language, setLanguage };
}
