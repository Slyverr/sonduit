// Catches what the build lets through, such as a name that was never imported.
import svelte from 'eslint-plugin-svelte';
import globals from 'globals';

export default [
  ...svelte.configs['flat/base'],
  {
    files: ['src/**/*.{js,svelte}', 'tests/**/*.js'],
    languageOptions: {
      globals: {
        ...globals.browser,
        Bun: 'readonly',
        // Set by vite.config.js.
        __APP_VERSION__: 'readonly',
        __REPOSITORY_URL__: 'readonly',
        __FUNDING_URLS__: 'readonly',
      },
    },
    rules: {
      'no-undef': 'error',
      'no-unused-vars': 'error',
    },
  },
];
