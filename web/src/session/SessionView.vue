<script setup lang="ts">
// The start screen: who is signed in, first setup while no household exists (S-001),
// the household's currency, which can change while no amount counts (S-017),
// and afterwards the household's members (S-001), counterparties (S-002) and accounts
// with their starting points (S-003, S-004), and recording a flow on them (S-005). The
// sections share one party directory; the flow form takes the accounts as listed, and a
// flow that changed has them read again (S-008).
import { computed, onMounted, ref } from 'vue'
import type { AccountRow } from '../accounts/accounts'
import AccountsSection from '../accounts/AccountsSection.vue'
import { createApiClient } from '../api/client'
import CounterpartiesSection from '../counterparties/CounterpartiesSection.vue'
import FlowSection from '../flows/FlowSection.vue'
import type { HouseholdState } from '../household/currency'
import { createPartyDirectory, providePartyDirectory } from '../household/directory'
import HouseholdCurrency from '../household/HouseholdCurrency.vue'
import MembersSection from '../members/MembersSection.vue'
import SetupForm from '../setup/SetupForm.vue'
import UiErrorBox from '../ui/UiErrorBox.vue'
import { revisionLabel } from './revision'
import { loadSession, type SessionState } from './session'

const client = createApiClient()
providePartyDirectory(createPartyDirectory(client))
const state = ref<SessionState>({ kind: 'loading' })
const accounts = ref<AccountRow[] | null>(null)
const accountsSection = ref<InstanceType<typeof AccountsSection> | null>(null)

/**
 * Whether no amount counts, as far as the page knows: every flow is on an account with a
 * starting point. Not before the accounts are listed.
 */
const currencyChangeable = computed(
  () => accounts.value?.every((account) => account.openingBalance === null) ?? false,
)

function householdChanged(household: HouseholdState) {
  if (state.value.kind === 'signed-in') state.value.household = household
}

async function load() {
  state.value = await loadSession(client)
}

onMounted(load)
</script>

<template>
  <main class="page">
    <h1>Iasion</h1>
    <p v-if="state.kind === 'loading'" role="status">Loading…</p>
    <template v-else-if="state.kind === 'signed-in'">
      <template v-if="state.member && state.household">
        <div>
          <p>Signed in as {{ state.member.name }} ({{ state.email }})</p>
          <p>Time zone: {{ state.household.timeZone }}</p>
          <HouseholdCurrency
            :client="client"
            :household="state.household"
            :changeable="currencyChangeable"
            @household="householdChanged"
            @in-use="accountsSection?.reload()"
          />
        </div>
        <MembersSection :client="client" />
        <CounterpartiesSection :client="client" />
        <AccountsSection
          ref="accountsSection"
          :client="client"
          :today="state.household.today"
          :time-zone="state.household.timeZone"
          :currency="state.household.currency"
          @accounts="accounts = $event"
        />
        <FlowSection
          :client="client"
          :today="state.household.today"
          :accounts="accounts"
          :member="state.member.id"
          :time-zone="state.household.timeZone"
          :currency="state.household.currency"
          @changed="accountsSection?.reload()"
        />
      </template>
      <template v-else>
        <p>Signed in as {{ state.email }}</p>
        <SetupForm :client="client" @done="load" @reload="load" />
      </template>
      <footer class="footer">
        <dl class="term">
          <dt>Schema version</dt>
          <dd>{{ state.schemaVersion ?? 'none' }}</dd>
        </dl>
        <p>Version {{ revisionLabel(state.revision) }}</p>
      </footer>
    </template>
    <UiErrorBox v-else-if="state.kind === 'refused'">{{ state.title }}</UiErrorBox>
    <UiErrorBox v-else>The server cannot be reached.</UiErrorBox>
  </main>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: var(--space-6);
  max-inline-size: 40rem;
  margin-inline: auto;
  padding: var(--space-7);
}

.footer {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-2) var(--space-5);
}

.term {
  display: flex;
  align-items: baseline;
  gap: var(--space-2);
}

@media (width < 35rem) {
  .page {
    gap: var(--space-5);
    padding: var(--space-5) var(--space-4);
  }
}
</style>
