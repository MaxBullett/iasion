<script setup lang="ts">
// Correcting an account's starting point (S-008, ADR-0075, decision 3): the "Correct
// starting point" dialog, with the fields it was recorded with, filled with the current
// version. As when correcting a flow, there is nothing to save until a value differs, a
// newer version is shown and used before anything can be saved, and one voided meanwhile
// leaves only "Close" (decisions 8 to 10).
import { computed, nextTick, reactive, ref, watch } from 'vue'
import type { ApiClient, FactVersion } from '../api/client'
import { conflictText } from '../household/conflict'
import { usePartyDirectory } from '../household/directory'
import UiButton from '../ui/UiButton.vue'
import UiDialog from '../ui/UiDialog.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import {
  correctOpeningBalance,
  enteredStartingPoint,
  startingPointChanged,
  startingPointInText,
  startTracking,
  type AccountRow,
  type StartingPointField,
  type StartTrackingEntry,
} from './accounts'
import StartTracking from './StartTracking.vue'

const props = defineProps<{ client: ApiClient; today: string; timeZone: string }>()

const emit = defineEmits<{
  corrected: [account: AccountRow]
  /** It was corrected meanwhile: this is the account now. */
  current: [account: AccountRow]
  /** It was voided meanwhile, and the dialog that said so is closed. */
  gone: [account: AccountRow]
}>()

type Field = 'startTracking' | StartingPointField

const directory = usePartyDirectory()
const dialog = ref<InstanceType<typeof UiDialog> | null>(null)
/** The account with the version the form was filled with. */
const replaced = ref<AccountRow | null>(null)
const entry = reactive<StartTrackingEntry>({ answer: 'from-day', firstDay: '', balance: '' })
const message = ref<{ field: Field | null; text: string } | null>(null)
const newer = ref<{ account: AccountRow; version: FactVersion } | null>(null)
const gone = ref(false)
const busy = ref(false)

const changed = computed(
  () =>
    !!replaced.value?.openingBalance &&
    startingPointChanged(replaced.value.openingBalance, entry, props.today),
)

const conflict = computed(() =>
  newer.value
    ? conflictText(
        newer.value.version,
        directory.members.value ?? [],
        { timeZone: props.timeZone, today: props.today },
        startingPointInText(newer.value.account),
      )
    : null,
)

function fill(account: AccountRow) {
  if (!account.openingBalance) return
  replaced.value = account
  Object.assign(entry, enteredStartingPoint(account.openingBalance))
  message.value = null
  newer.value = null
}

/** Opens the dialog for `account`; `from` gets focus back. */
function show(account: AccountRow, from: HTMLElement) {
  gone.value = false
  fill(account)
  void dialog.value?.show(from)
}

async function useCurrent() {
  if (!newer.value) return
  fill(newer.value.account)
  // The button pressed is gone; the form starts again from its first field.
  await nextTick()
  document.getElementById('correct-starting-point-first-day')?.focus()
}

async function submit() {
  const recorded = replaced.value?.openingBalance
  if (busy.value || newer.value || !changed.value || !recorded) return
  const form = startTracking(entry, props.today)
  if (form === null || form === 'later') return
  if ('kind' in form) {
    message.value = { field: form.field, text: form.message }
    return
  }
  busy.value = true
  const result = await correctOpeningBalance(props.client, recorded, form)
  busy.value = false
  switch (result.kind) {
    case 'corrected':
      emit('corrected', result.account)
      dialog.value?.close()
      break
    case 'unchanged':
      dialog.value?.close()
      break
    case 'not-current':
      newer.value = { account: result.account, version: result.version }
      emit('current', result.account)
      break
    case 'void':
      gone.value = true
      break
    case 'invalid':
      message.value = { field: result.field, text: result.message }
      break
    case 'refused':
      message.value = { field: null, text: result.title }
      break
    case 'unreachable':
      message.value = { field: null, text: 'The server cannot be reached.' }
      break
  }
}

function closed() {
  if (gone.value && replaced.value) emit('gone', replaced.value)
}

// Changing what was entered clears what was said about it: it may no longer hold.
watch(entry, () => {
  message.value = null
})

defineExpose({ show })
</script>

<template>
  <UiDialog
    id="correct-starting-point-dialog"
    ref="dialog"
    title="Correct starting point"
    @close="closed"
  >
    <template #default="{ titleId }">
      <template v-if="gone">
        <UiErrorBox>This starting point was voided meanwhile.</UiErrorBox>
        <div class="actions">
          <UiButton size="lg" @click="dialog?.close()">Close</UiButton>
        </div>
      </template>
      <form v-else class="form" :aria-labelledby="titleId" novalidate @submit.prevent="submit">
        <p class="account">{{ replaced?.name }}</p>
        <StartTracking
          id="correct-starting-point"
          v-model:answer="entry.answer"
          v-model:first-day="entry.firstDay"
          v-model:balance="entry.balance"
          :today="today"
          :message="message && message.field ? { field: message.field, text: message.text } : null"
        />
        <UiErrorBox v-if="conflict">
          {{ conflict }}
          <template #action>
            <UiButton @click="useCurrent">Use current version</UiButton>
          </template>
        </UiErrorBox>
        <UiErrorBox v-else-if="message && message.field === null">{{ message.text }}</UiErrorBox>
        <div class="actions">
          <UiButton
            variant="primary"
            size="lg"
            type="submit"
            :disabled="!changed || newer !== null"
            :busy="busy"
          >
            Save correction
          </UiButton>
          <UiButton size="lg" @click="dialog?.close()">Cancel</UiButton>
        </div>
      </form>
    </template>
  </UiDialog>
</template>

<style scoped>
.form {
  display: flex;
  flex-direction: column;
  /* Each control keeps a line for its message; that line does the rest (ADR-0062,
     ADR-0063). */
  gap: var(--space-3);
}

.account {
  font-weight: var(--body-strong-weight);
}

.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}
</style>
