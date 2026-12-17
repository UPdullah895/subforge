<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted } from "vue";

interface ContextMenuItem {
  id: string;
  label: string;
  disabled?: boolean;
  danger?: boolean;
  separator?: boolean;
}

const props = defineProps<{
  x: number;
  y: number;
  items: ContextMenuItem[];
}>();
const emit = defineEmits<{ (e: "select", id: string): void; (e: "close"): void }>();

const style = computed(() => {
  const width = 220;
  const height = Math.min(360, props.items.length * 34 + 12);
  return {
    left: `${Math.max(8, Math.min(props.x, window.innerWidth - width - 8))}px`,
    top: `${Math.max(8, Math.min(props.y, window.innerHeight - height - 8))}px`,
  };
});

let leaveTimer: ReturnType<typeof setTimeout> | null = null;

function onKey(event: KeyboardEvent): void {
  if (event.key === "Escape") emit("close");
}

function onWindowLeave(): void {
  if (leaveTimer) clearTimeout(leaveTimer);
  leaveTimer = setTimeout(() => emit("close"), 3000);
}

function onWindowEnter(): void {
  if (leaveTimer) {
    clearTimeout(leaveTimer);
    leaveTimer = null;
  }
}

function select(item: ContextMenuItem): void {
  if (item.disabled) return;
  emit("select", item.id);
  emit("close");
}

onMounted(() => {
  window.addEventListener("keydown", onKey);
  document.addEventListener("mouseleave", onWindowLeave);
  document.addEventListener("mouseenter", onWindowEnter);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKey);
  document.removeEventListener("mouseleave", onWindowLeave);
  document.removeEventListener("mouseenter", onWindowEnter);
  if (leaveTimer) clearTimeout(leaveTimer);
});
</script>

<template>
  <div class="fixed inset-0 z-[140]" @click.self="emit('close')" @contextmenu.prevent.stop="emit('close')">
    <div
      class="absolute min-w-52 overflow-hidden rounded-lg border border-border bg-bg-secondary p-1 text-xs text-text-primary shadow-2xl"
      :style="style"
      role="menu"
      @click.stop
      @contextmenu.prevent.stop
    >
      <template v-for="item in items" :key="item.id">
        <div v-if="item.separator" class="my-1 h-px bg-border" />
        <button
          v-else
          class="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-start transition-colors hover:bg-bg-hover disabled:opacity-40"
          :class="{ 'text-error': item.danger }"
          :disabled="item.disabled"
          role="menuitem"
          @click="select(item)"
        >
          {{ item.label }}
        </button>
      </template>
    </div>
  </div>
</template>
