<script setup lang="ts">
// Voiding an account's starting point (S-008, ADR-0075, decisions 4 and 5): asks once, in
// the version shown. The account then has none, and a new one can be recorded. A flow
// recorded meanwhile needs it, so the backend refuses and the dialog says so.
import { computed, ref } from 'vue'
import type { ApiClient } from '../api/client'
import { conflictText } from '../household/conflict'
import { usePartyDirectory } from '../household/directory'
import UiVoidDialog from '../ui/UiVoidDialog.vue'
import {
  openingBalanceText,
  startingPointInText,
  voidOpeningBalance,
  type AccountRow,
} from './accounts'

const props = defineProps<{ client: ApiClient; today: string; timeZone: string }>()

const emit = defineEmits<{
  voided: [account: AccountRow]
  /** It was corrected meanwhile: this is the account now. */
  current: [account: AccountRow]
  /** It was voided meanwhile, and the dialog that said so is closed. */
  gone: [account: AccountRow]
}>()

const directory = usePartyDirectory()
const dialog = ref<InstanceType<typeof UiVoidDialog> | null>(null)
const shown = ref<AccountRow | null>(null)
const failure = ref<string | null>(null)
const gone = ref(false)
const busy = ref(false)

const fact = computed(() =>
  shown.value ? `${shown.value.name}: ${openingBalanceText(shown.value) ?? ''}` : '',
)

/** Opens the dialog for `account`; `from` gets focus back. */
function show(account: AccountRow, from: HTMLElement) {
  shown.value = account
  failure.value = null
  gone.value = false
  void dialog.value?.show(from)
}

async function confirm() {
  const recorded = shown.value?.openingBalance
  if (busy.value || !recorded) return
  busy.value = true
  const result = await voidOpeningBalance(props.client, recorded)
  busy.value = false
  switch (result.kind) {
    case 'voided':
      dialog.value?.close()
      emit('voided', result.account)
      break
    case 'not-current':
      shown.value = result.account
      failure.value = conflictText(
        result.version,
        directory.members.value ?? [],
        { timeZone: props.timeZone, today: props.today },
        startingPointInText(result.account),
      )
      emit('current', result.account)
      break
    case 'void':
      gone.value = true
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
    id="void-starting-point-dialog"
    ref="dialog"
    title="Void this starting point?"
    :fact="fact"
    consequence="The account is no longer tracked until you record a new one. This cannot be reversed."
    act="Void starting point"
    :failure="failure"
    :gone="gone ? 'This starting point was voided meanwhile.' : null"
    :busy="busy"
    @confirm="confirm"
    @close="closed"
  />
</template>
