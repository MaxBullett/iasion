<script setup lang="ts">
// The members, and adding one (S-001). The list is the household's party directory, so
// that a member added from a picker elsewhere (S-003) shows here too.
import { onMounted } from 'vue'
import type { ApiClient } from '../api/client'
import { usePartyDirectory } from '../household/directory'
import UiErrorBox from '../ui/UiErrorBox.vue'
import MemberForm from './MemberForm.vue'

defineProps<{ client: ApiClient }>()

const directory = usePartyDirectory()
const { members, membersError } = directory

onMounted(directory.load)
</script>

<template>
  <section class="members" aria-labelledby="members-heading">
    <h2 id="members-heading">Members</h2>
    <UiErrorBox v-if="membersError">{{ membersError }}</UiErrorBox>
    <ul v-else aria-labelledby="members-heading">
      <li v-for="member in members ?? []" :key="member.id">{{ member.name }}</li>
    </ul>
    <MemberForm
      id="add-member"
      class="form"
      :client="client"
      labelledby="add-member-heading"
      submit-label="Add member"
      @added="directory.memberAdded"
    >
      <h3 id="add-member-heading">Add a member</h3>
    </MemberForm>
  </section>
</template>

<style scoped>
.members {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.form {
  max-inline-size: 22.5rem;
  margin-block-start: var(--space-4);
}
</style>
