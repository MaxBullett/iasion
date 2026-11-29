<script setup lang="ts">
// Any path the router does not know. The server serves the app for every path
// outside /api (ADR-0043, decision 12), so this page is the 404 of the app.
import { RouterLink } from 'vue-router'
</script>

<template>
  <main class="page">
    <h1>Page not found</h1>
    <p>There is no page at this address.</p>
    <p><RouterLink to="/">Back to the start</RouterLink></p>
  </main>
</template>

<style scoped>
.page {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  max-inline-size: 40rem;
  margin-inline: auto;
  padding: var(--space-7);
}

@media (width < 35rem) {
  .page {
    padding: var(--space-5) var(--space-4);
  }
}
</style>
