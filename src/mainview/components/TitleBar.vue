<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import { ArrowLeft, Minus, Settings, Square, X } from 'lucide-vue-next';
import { computed } from 'vue';
import { closeWindow, minimizeWindow, toggleMaximizeWindow } from '../native';
import appIcon from '@app-icon';
import UpdateBadge from './UpdateBadge.vue';
import HudStatusIsland from './hud-environment/HudStatusIsland.vue';
import type { HudEnvironmentIslandState } from '../composables/useHudEnvironment';

defineProps<{
  view: 'home' | 'settings' | 'hud';
  version: string;
  hasUpdate: boolean;
  islandState: HudEnvironmentIslandState | null;
}>();

const emit = defineEmits<{
  goHome: [];
  openSettings: [];
  openUpdateDialog: [];
  openHudDisplaySettings: [];
}>();

const { t } = useI18n();
const appName = computed(() => t('common.appName'));
</script>

<template>
  <header
    class="relative flex h-12 shrink-0 items-center border-b border-border bg-surface"
    data-tauri-drag-region
  >
    <div class="mr-auto flex min-w-0 flex-1 items-center gap-3 px-4" data-tauri-drag-region>
      <div class="flex min-w-0 items-center gap-2.5" data-tauri-drag-region>
        <img
          :src="appIcon"
          alt=""
          class="h-6 w-6 shrink-0 rounded-md object-cover outline outline-1 -outline-offset-1 outline-black/10"
          aria-hidden="true"
        />
        <p class="truncate text-[13px] font-semibold text-fg">{{ appName }}</p>
        <span class="shrink-0 text-[11px] tabular-nums text-fg-muted">{{ version }}</span>
      </div>

      <UpdateBadge
        v-if="hasUpdate"
        compact
        class="no-drag"
        @click="emit('openUpdateDialog')"
      />
    </div>

    <HudStatusIsland
      :state="islandState"
      @open-settings="emit('openHudDisplaySettings')"
    />

    <div class="no-drag ml-auto flex h-full items-stretch">
      <button
        v-if="view === 'home'"
        type="button"
        class="flex min-w-11 cursor-pointer items-center justify-center gap-1.5 px-3 text-[12px] text-fg-muted transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
        :title="t('common.settings')"
        :aria-label="t('common.settings')"
        @click="emit('openSettings')"
      >
        <Settings class="h-4 w-4" aria-hidden="true" />
        <span>{{ t('common.settings') }}</span>
      </button>

      <button
        v-else
        type="button"
        class="flex min-w-11 cursor-pointer items-center justify-center gap-1.5 px-3 text-[12px] text-fg-muted transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
        :title="t('common.previous')"
        :aria-label="t('common.previous')"
        @click="emit('goHome')"
      >
        <ArrowLeft class="h-4 w-4" aria-hidden="true" />
        <span>{{ t('common.back') }}</span>
      </button>

      <div class="mx-1 w-px self-stretch bg-border" aria-hidden="true" />

      <button
        type="button"
        class="flex w-11 cursor-pointer items-center justify-center text-fg-muted transition-[background-color,color] duration-150 hover:bg-elevated hover:text-fg"
        :aria-label="t('common.minimize')"
        @click="minimizeWindow"
      >
        <Minus class="h-4 w-4" aria-hidden="true" />
      </button>
      <button
        type="button"
        class="flex w-11 cursor-pointer items-center justify-center text-fg-muted transition-[background-color,color] duration-150 hover:bg-elevated hover:text-fg"
        :aria-label="t('common.maximize')"
        @click="toggleMaximizeWindow"
      >
        <Square class="h-3.5 w-3.5" aria-hidden="true" />
      </button>
      <button
        type="button"
        class="flex w-11 cursor-pointer items-center justify-center text-fg-muted transition-[background-color,color] duration-150 hover:bg-danger/8 hover:text-danger"
        :aria-label="t('common.close')"
        @click="closeWindow"
      >
        <X class="h-4 w-4" aria-hidden="true" />
      </button>
    </div>
  </header>
</template>
