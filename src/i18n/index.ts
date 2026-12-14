import i18n from 'i18next';
import { initReactI18next } from 'react-i18next';
import en from './en.json';
import vi from './vi.json';

export const SUPPORTED_LANGUAGES = ['en', 'vi'] as const;
export type SupportedLanguage = (typeof SUPPORTED_LANGUAGES)[number];

export function initI18n(initialLanguage: SupportedLanguage = 'en') {
    if (!i18n.isInitialized) {
        void i18n.use(initReactI18next).init({
            resources: {
                en: { translation: en },
                vi: { translation: vi },
            },
            lng: initialLanguage,
            fallbackLng: 'en',
            interpolation: {
                escapeValue: false,
            },
        });
    } else if (i18n.language !== initialLanguage) {
        void i18n.changeLanguage(initialLanguage);
    }
    return i18n;
}

export function setI18nLanguage(language: SupportedLanguage): Promise<unknown> {
    return i18n.changeLanguage(language);
}

export default i18n;
