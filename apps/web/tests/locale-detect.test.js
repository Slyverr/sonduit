import { describe, expect, test } from 'bun:test';
import { pickLocale } from '../src/lib/i18n/detect.js';

const SUPPORTED = ['en', 'ar', 'fr', 'es'];

describe('pickLocale', () => {
  test('exact and base-language matches', () => {
    expect(pickLocale(['fr'], SUPPORTED)).toBe('fr');
    expect(pickLocale(['fr-CA'], SUPPORTED)).toBe('fr');
    expect(pickLocale(['es_MX'], SUPPORTED)).toBe('es');
    expect(pickLocale(['AR-EG'], SUPPORTED)).toBe('ar');
  });

  test('walks the preference list in order and skips unsupported languages', () => {
    expect(pickLocale(['de-DE', 'es-ES', 'en'], SUPPORTED)).toBe('es');
    expect(pickLocale(['ja', 'de', 'fr'], SUPPORTED)).toBe('fr');
  });

  test('closest sibling when only a regional variant is shipped', () => {
    expect(pickLocale(['pt-PT'], ['en', 'pt-BR'])).toBe('pt-BR');
    expect(pickLocale(['pt-BR'], ['en', 'pt-BR'])).toBe('pt-BR');
  });

  test('falls back when nothing matches or input is empty', () => {
    expect(pickLocale(['ja', 'de'], SUPPORTED)).toBe('en');
    expect(pickLocale([], SUPPORTED, 'fr')).toBe('fr');
    expect(pickLocale(undefined, SUPPORTED)).toBe('en');
    expect(pickLocale('es-AR', SUPPORTED)).toBe('es');
  });
});
