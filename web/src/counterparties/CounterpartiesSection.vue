<script setup lang="ts">
// The counterparties, and registering one (S-002). The list is the household's party
// directory, so that a counterparty registered from a picker elsewhere (S-003) shows
// here too.
import { onMounted } from 'vue'
import type { ApiClient } from '../api/client'
import { usePartyDirectory } from '../household/directory'
import UiErrorBox from '../ui/UiErrorBox.vue'
import CounterpartyForm from './CounterpartyForm.vue'
import { kindLabel } from './counterparties'

defineProps<{ client: ApiClient }>()

const directory = usePartyDirectory()
const { counterparties, counterpartiesError } = directory

onMounted(directory.load)
</script>

<template>
  <section class="counterparties" aria-labelledby="counterparties-heading">
    <h2 id="counterparties-heading">Counterparties</h2>
    <UiErrorBox v-if="counterpartiesError">{{ counterpartiesError }}</UiErrorBox>
    <template v-else-if="counterparties">
      <p v-if="counterparties.length === 0" class="empty">No counterparties yet.</p>
      <ul v-else class="list" aria-labelledby="counterparties-heading">
        <li v-for="counterparty in counterparties" :key="counterparty.id" class="item">
          <span class="name">{{ counterparty.name }}</span>
          <span class="kind">{{ kindLabel(counterparty.kind) }}</span>
        </li>
      </ul>
    </template>
    <CounterpartyForm
      id="register-counterparty"
      class="form"
      :client="client"
      labelledby="register-counterparty-heading"
      @registered="directory.counterpartyRegistered"
    >
      <h3 id="register-counterparty-heading">Register a counterparty</h3>
    </CounterpartyForm>
  </section>
</template>

<style scoped>
.counterparties {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.empty {
  color: var(--ink-2);
}

.list {
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.item {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-1) var(--space-3);
}

.kind {
  color: var(--ink-2);
  font-size: var(--label-size);
  line-height: var(--label-line);
  font-weight: var(--label-weight);
}

.form {
  margin-block-start: var(--space-4);
}
</style>
