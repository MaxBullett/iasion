<script setup lang="ts">
// The confirmation of a void (docs/design/components.md, Dialog; ADR-0075, decisions 5,
// 9 and 10): asks, names the fact, says what follows and that it cannot be reversed.
// Focus starts on "Keep it", so pressing Enter twice voids nothing. `failure` says why
// it did not go through, such as the fact having changed meanwhile: `fact` is then the
// current one and the button asks again. Once `gone`, void already, only "Close" is left.
import { ref } from 'vue'
import UiActions from './UiActions.vue'
import UiButton from './UiButton.vue'
import UiDialog from './UiDialog.vue'
import UiErrorBox from './UiErrorBox.vue'

defineProps<{
  id: string
  title: string
  /** The fact as a sentence names it. */
  fact: string
  /** What follows from voiding it. */
  consequence: string
  /** The button that voids: "Void transaction". */
  act: string
  failure: string | null
  /** What to say when the fact is void already. */
  gone: string | null
  busy: boolean
}>()

defineEmits<{ confirm: []; close: [] }>()

const dialog = ref<InstanceType<typeof UiDialog> | null>(null)

defineExpose({
  show: (from: HTMLElement) => dialog.value?.show(from),
  close: () => dialog.value?.close(),
})
</script>

<template>
  <UiDialog :id="id" ref="dialog" :title="title" @close="$emit('close')">
    <div v-if="gone" class="body">
      <UiErrorBox>{{ gone }}</UiErrorBox>
      <UiActions>
        <UiButton size="lg" @click="dialog?.close()">Close</UiButton>
      </UiActions>
    </div>
    <div v-else class="body">
      <p class="fact">{{ fact }}</p>
      <p>{{ consequence }}</p>
      <UiErrorBox v-if="failure">{{ failure }}</UiErrorBox>
      <UiActions>
        <!-- Where focus goes as the dialog opens, not as the page loads. -->
        <!-- eslint-disable-next-line vuejs-accessibility/no-autofocus -->
        <UiButton size="lg" autofocus @click="dialog?.close()">Keep it</UiButton>
        <UiButton variant="primary" size="lg" :busy="busy" @click="$emit('confirm')">
          {{ act }}
        </UiButton>
      </UiActions>
    </div>
  </UiDialog>
</template>

<style scoped>
.body {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.fact {
  font-weight: var(--body-strong-weight);
  overflow-wrap: anywhere;
}
</style>
