<script setup lang="ts">
import { Info, Monitor, ScrollText, Settings, SlidersHorizontal } from 'lucide-vue-next';
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import AboutSettingsSection from '../components/settings/AboutSettingsSection.vue';
import ChangelogSettingsSection from '../components/settings/ChangelogSettingsSection.vue';
import SettingsLanguageMenu from '../components/settings/SettingsLanguageMenu.vue';
import GeneralSettingsSection from '../components/settings/GeneralSettingsSection.vue';
import HudDisplaySettingsSection from '../components/settings/HudDisplaySettingsSection.vue';
import type { GameDisplayMode } from '../composables/useHudEnvironmentState';
import type { useGameBarWidget } from '../composables/useGameBarWidget';

type SettingsTab = 'displayMode' | 'general' | 'changelog' | 'about';

const props = defineProps<{
  requestedTab?: SettingsTab;
  navigationRequestId?: number;
  widget: ReturnType<typeof useGameBarWidget>;
  gameDisplayMode: GameDisplayMode | null;
}>();

const emit = defineEmits<{ changeDisplayMode: [mode: GameDisplayMode] }>();

const { t } = useI18n();
const activeTab = ref<SettingsTab>('displayMode');

const navItems = computed(() => [
  { id: 'displayMode' as const, label: t('settings.displayMode'), desc: t('settings.displayModeDesc'), icon: Monitor },
  { id: 'general' as const, label: t('settings.general'), desc: t('settings.generalDesc'), icon: SlidersHorizontal },
  { id: 'changelog' as const, label: t('settings.changelog'), desc: t('settings.changelogDesc'), icon: ScrollText },
  { id: 'about' as const, label: t('settings.about'), desc: t('settings.aboutDesc'), icon: Info },
]);

watch(
  () => [props.requestedTab, props.navigationRequestId] as const,
  ([tab]) => { if (tab) activeTab.value = tab; },
  { immediate: true },
);

const activeMeta = computed(() => navItems.value.find((item) => item.id === activeTab.value)!);
</script>

<template>
  <div class="flex h-full min-h-0 bg-base">
    <aside class="flex w-[220px] shrink-0 flex-col border-r border-border bg-surface" :aria-label="t('settings.nav')">
      <div class="border-b border-border px-4 py-4">
        <div class="flex items-center gap-2.5">
          <div class="flex h-8 w-8 items-center justify-center rounded-lg bg-accent/10 text-accent">
            <Settings class="h-4 w-4" aria-hidden="true" />
          </div>
          <h1 class="text-[14px] font-semibold text-fg">{{ t('settings.title') }}</h1>
        </div>
      </div>

      <nav class="flex-1 space-y-1 overflow-y-auto p-3">
        <button
          v-for="item in navItems"
          :key="item.id"
          type="button"
          class="relative flex min-h-11 w-full cursor-pointer items-center gap-2.5 rounded-lg px-2.5 text-left outline-none transition-[background-color,color,scale] duration-150 active:scale-[0.96]"
          :class="activeTab === item.id ? 'bg-accent/10 text-accent' : 'text-fg-secondary hover:bg-elevated hover:text-fg'"
          :aria-current="activeTab === item.id ? 'page' : undefined"
          @click="activeTab = item.id"
        >
          <component :is="item.icon" class="h-4 w-4 shrink-0" aria-hidden="true" />
          <span class="text-[13px] font-medium">{{ item.label }}</span>
        </button>
      </nav>

      <div class="shrink-0 border-t border-border-subtle p-3">
        <SettingsLanguageMenu />
      </div>
    </aside>

    <div class="min-h-0 min-w-0 flex-1 overflow-y-auto">
      <header class="sticky top-0 z-10 border-b border-border bg-base/90 px-6 py-5 backdrop-blur-sm">
        <h2 class="text-balance text-[18px] font-semibold text-fg">{{ activeMeta.label }}</h2>
        <p class="mt-1 text-pretty text-[13px] text-fg-muted">{{ activeMeta.desc }}</p>
      </header>

      <div class="mx-auto w-full max-w-3xl px-6 py-6">
        <Transition name="settings-tab" mode="out-in">
          <HudDisplaySettingsSection
            v-if="activeTab === 'displayMode'"
            key="display-mode"
            :mode="gameDisplayMode"
            :widget="widget"
            @change-mode="emit('changeDisplayMode', $event)"
          />
          <GeneralSettingsSection v-else-if="activeTab === 'general'" key="general" />
          <ChangelogSettingsSection v-else-if="activeTab === 'changelog'" key="changelog" />
          <AboutSettingsSection v-else key="about" />
        </Transition>
      </div>
    </div>
  </div>
</template>
