<script setup lang="ts">
// Voiding a recorded flow (S-008, ADR-0075, decision 5): asks once, in the version shown.
// A flow corrected meanwhile shows its current values and has to be voided again
// (decision 9).
import { computed, ref } from 'vue'
import type { ApiClient, FactVersion, Transaction } from '../api/client'
import { changedText, conflictText } from '../household/conflict'
import { usePartyDirectory } from '../household/directory'
import UiVoidDialog from '../ui/UiVoidDialog.vue'
import { flowText, voidFlow } from './flows'

const props = defineProps<{ client: ApiClient; today: string; timeZone: string }>()

const emit = defineEmits<{
  voided: [transaction: Transaction]
  /** The flow was corrected meanwhile: this is its current version. */
  current: [transaction: Transaction]
  /** The flow was voided meanwhile, and the dialog that said so is closed. */
  gone: [transaction: Transaction]
}>()

const directory = usePartyDirectory()
const dialog = ref<InstanceType<typeof UiVoidDialog> | null>(null)
const shown = ref<Transaction | null>(null)
const failure = ref<string | null>(null)
/** Who voided it meanwhile, and when. */
const gone = ref<FactVersion | null>(null)
const busy = ref(false)

const fact = computed(() => (shown.value ? flowText(shown.value) : ''))
const goneText = computed(() =>
  gone.value
    ? changedText(gone.value, 'voided this transaction', directory.members.value ?? [], {
        timeZone: props.timeZone,
        today: props.today,
      })
    : null,
)

/** Opens the dialog for `transaction`; `from` gets focus back. */
function show(transaction: Transaction, from: HTMLElement) {
  shown.value = transaction
  failure.value = null
  gone.value = null
  void dialog.value?.show(from)
}

async function confirm() {
  if (busy.value || !shown.value) return
  busy.value = true
  const result = await voidFlow(props.client, shown.value)
  busy.value = false
  switch (result.kind) {
    case 'voided':
      dialog.value?.close()
      emit('voided', shown.value)
      break
    case 'not-current':
      shown.value = result.current
      failure.value = conflictText(
        result.current.version,
        directory.members.value ?? [],
        { timeZone: props.timeZone, today: props.today },
        flowText(result.current),
      )
      emit('current', result.current)
      break
    case 'void':
      gone.value = result.voided
      break
    case 'refused':
      failure.value = result.title
      break
    case 'unreachable':
      failure.value = 'The server cannot be reached.'
      break
  }
}

function closed() {
  if (gone.value && shown.value) emit('gone', shown.value)
}

defineExpose({ show })
</script>

<template>
  <UiVoidDialog
    id="void-flow-dialog"
    ref="dialog"
    title="Void this transaction?"
    :fact="fact"
    consequence="It will no longer count in any figure. This cannot be reversed: to get it back, record it again."
    act="Void transaction"
    :failure="failure"
    :gone="goneText"
    :busy="busy"
    @confirm="confirm"
    @close="closed"
  />
</template>
