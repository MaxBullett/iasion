<script setup lang="ts">
// What the household counts in (S-017), with a pencil that changes it in a dialog while no
// amount counts. Nothing can be saved until another currency is chosen. When someone else
// changed it meanwhile, the dialog says who, when and to what, and goes on from there; when
// someone recorded an amount, it can no longer change and only "Close" is left (as in
// ADR-0075, decisions 8 to 10).
import { computed, nextTick, ref } from 'vue'
import type { ApiClient, Currency, FactVersion } from '../api/client'
import UiActions from '../ui/UiActions.vue'
import UiButton from '../ui/UiButton.vue'
import UiCombobox from '../ui/UiCombobox.vue'
import UiDialog from '../ui/UiDialog.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import UiIconButton from '../ui/UiIconButton.vue'
import UiPencilIcon from '../ui/UiPencilIcon.vue'
import { changedText } from './conflict'
import {
  changeCurrency,
  currencyOptions,
  currencyText,
  loadCurrencies,
  type HouseholdState,
} from './currency'
import { usePartyDirectory } from './directory'

const props = defineProps<{
  client: ApiClient
  household: HouseholdState
  /** Whether no amount counts, as far as the page knows. */
  changeable: boolean
}>()

const emit = defineEmits<{
  /** The household as it is now, changed here or by someone else. */
  household: [household: HouseholdState]
  /** Someone recorded an amount meanwhile. */
  inUse: []
}>()

const directory = usePartyDirectory()
const dialog = ref<InstanceType<typeof UiDialog> | null>(null)
const line = ref<HTMLElement | null>(null)
/** The version the form was filled with, which a change replaces. */
const replaced = ref<HouseholdState>(props.household)
const chosen = ref<string | null>(null)
const currencies = ref<Currency[] | null>(null)
const failure = ref<string | null>(null)
/** The version recorded meanwhile, until the form uses it. */
const newer = ref<{ household: HouseholdState; version: FactVersion } | null>(null)
/** Why it can no longer change; then only that is said. */
const inUse = ref<string | null>(null)
const busy = ref(false)

/** Until the list is there, the one the household has. */
const options = computed(() => currencyOptions(currencies.value ?? [replaced.value.currency]))
const changed = computed(
  () => chosen.value !== null && chosen.value !== replaced.value.currency.code,
)
const conflict = computed(() => {
  if (!newer.value) return null
  const { household, version } = newer.value
  const who = changedText(version, 'changed the currency', directory.members.value ?? [], household)
  return `${who} It is now ${currencyText(household.currency.code)}.`
})

function fill(household: HouseholdState) {
  replaced.value = household
  chosen.value = household.currency.code
  failure.value = null
  newer.value = null
}

function show(from: HTMLElement) {
  inUse.value = null
  fill(props.household)
  void dialog.value?.show(from)
  if (currencies.value === null) void load()
}

async function load() {
  const result = await loadCurrencies(props.client)
  if (result.kind === 'loaded') currencies.value = result.currencies
  else failure.value = failureText(result)
}

function failureText(result: { kind: 'refused'; title: string } | { kind: 'unreachable' }) {
  return result.kind === 'refused' ? result.title : 'The server cannot be reached.'
}

async function useCurrent() {
  if (!newer.value) return
  fill(newer.value.household)
  // The button pressed is gone; the form starts again from its field.
  await nextTick()
  document.getElementById('change-currency-currency')?.focus()
}

async function submit() {
  if (busy.value || newer.value || !changed.value || chosen.value === null) return
  busy.value = true
  failure.value = null
  const result = await changeCurrency(props.client, replaced.value, chosen.value)
  busy.value = false
  switch (result.kind) {
    case 'changed':
      emit('household', result.household)
      // The pencil names the new currency before it gets focus back.
      await nextTick()
      dialog.value?.close()
      break
    case 'not-current':
      newer.value = { household: result.household, version: result.version }
      emit('household', result.household)
      break
    case 'in-use':
      inUse.value = result.message
      emit('inUse')
      break
    case 'refused':
    case 'unreachable':
      failure.value = failureText(result)
      break
  }
}

/** The pencil is gone with the possibility to change it, so focus goes to its line. */
function closed() {
  if (inUse.value) line.value?.focus()
}
</script>

<template>
  <div ref="line" class="line" tabindex="-1">
    <p>Currency: {{ currencyText(household.currency.code) }}</p>
    <UiIconButton
      v-if="changeable"
      class="pencil"
      :label="`Change currency from ${currencyText(household.currency.code)}`"
      tooltip="Change"
      @press="show"
    >
      <UiPencilIcon />
    </UiIconButton>
    <UiDialog
      id="change-currency-dialog"
      ref="dialog"
      class="dialog"
      title="Change currency"
      @close="closed"
    >
      <template #default="{ titleId }">
        <div v-if="inUse" class="form">
          <UiErrorBox>{{ inUse }}</UiErrorBox>
          <UiActions>
            <UiButton size="lg" @click="dialog?.close()">Close</UiButton>
          </UiActions>
        </div>
        <form v-else class="form" :aria-labelledby="titleId" novalidate @submit.prevent="submit">
          <p class="lead">You can change it until the first amount is recorded.</p>
          <UiCombobox
            id="change-currency-currency"
            v-model="chosen"
            label="Currency"
            :options="options"
          />
          <UiErrorBox v-if="conflict">
            {{ conflict }}
            <template #action>
              <UiButton @click="useCurrent">Use current version</UiButton>
            </template>
          </UiErrorBox>
          <UiErrorBox v-else-if="failure">{{ failure }}</UiErrorBox>
          <UiActions>
            <UiButton size="lg" @click="dialog?.close()">Cancel</UiButton>
            <UiButton
              variant="primary"
              size="lg"
              type="submit"
              :disabled="!changed || newer !== null"
              :busy="busy"
            >
              Change currency
            </UiButton>
          </UiActions>
        </form>
      </template>
    </UiDialog>
  </div>
</template>

<style scoped>
/* The dialog is shorter than the list of currencies, which reaches past its edge. In a
   window too low for that, the dialog scrolls as any other. */
@media (height >= 36rem) {
  .dialog {
    overflow: visible;
  }
}

.line {
  display: flex;
  align-items: center;
  gap: var(--space-1);
}

/* As tall as a line of text, so nothing moves when the pencil comes or goes (ADR-0062). */
.pencil {
  margin-block: calc((var(--body-size) * var(--body-line) - var(--control-lg)) / 2);
}

.form {
  display: flex;
  flex-direction: column;
  /* Each control keeps a line for its message; that line does the rest (ADR-0062,
     ADR-0063). */
  gap: var(--space-3);
}

.lead {
  color: var(--ink-2);
}
</style>
