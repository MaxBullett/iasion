<script setup lang="ts">
// The start screen: who is signed in, first setup while no household exists (S-001),
// and afterwards the household's members.
import { onMounted, ref } from 'vue'
import { createApiClient } from '../api/client'
import MembersSection from '../members/MembersSection.vue'
import SetupForm from '../setup/SetupForm.vue'
import { revisionLabel } from './revision'
import { loadSession, type SessionState } from './session'

const client = createApiClient()
const state = ref<SessionState>({ kind: 'loading' })

async function load() {
  state.value = await loadSession(client)
}

onMounted(load)
</script>

<template>
  <main>
    <h1>Iasion</h1>
    <p v-if="state.kind === 'loading'" role="status">Loading…</p>
    <template v-else-if="state.kind === 'signed-in'">
      <template v-if="state.member && state.household">
        <p>Signed in as {{ state.member.name }} ({{ state.email }})</p>
        <p>Time zone: {{ state.household.timeZone }}</p>
        <MembersSection :client="client" />
      </template>
      <template v-else>
        <p>Signed in as {{ state.email }}</p>
        <SetupForm :client="client" @done="load" @reload="load" />
      </template>
      <footer>
        <dl>
          <dt>Schema version</dt>
          <dd>{{ state.schemaVersion ?? 'none' }}</dd>
        </dl>
        <p>Version {{ revisionLabel(state.revision) }}</p>
      </footer>
    </template>
    <p v-else-if="state.kind === 'refused'" role="alert">{{ state.title }}</p>
    <p v-else role="alert">The server cannot be reached.</p>
  </main>
</template>

<style scoped>
main {
  max-width: 40rem;
  margin: 0 auto;
  padding: 1rem;
  font-family: system-ui, sans-serif;
}
</style>
