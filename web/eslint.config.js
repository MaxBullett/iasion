// Lint for web/ (ADR-0043, decision 4). Prettier formats; ESLint does not.
import pluginVue from 'eslint-plugin-vue'
import pluginVueA11y from 'eslint-plugin-vuejs-accessibility'
import prettier from 'eslint-config-prettier/flat'
import { withVueTs, vueTsConfigs } from '@vue/eslint-config-typescript'

export default withVueTs(
  { ignores: ['dist/', 'src/api/generated/', 'playwright-report/', 'test-results/'] },
  pluginVue.configs['flat/recommended'],
  pluginVueA11y.configs['flat/recommended'],
  vueTsConfigs.recommended,
  {
    rules: {
      // `for` alone ties a label to its field: a button inside the label would become part
      // of the field's name (UiField, UiDateField).
      'vuejs-accessibility/label-has-for': ['error', { required: { some: ['nesting', 'id'] } }],
    },
  },
  prettier,
)
