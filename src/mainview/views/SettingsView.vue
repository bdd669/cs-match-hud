<script setup lang="ts">
import { Info, Monitor, PanelsTopLeft, ScrollText, Settings, SlidersHorizontal } from 'lucide-vue-next';
import { computed, nextTick, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import AboutSettingsSection from '../components/settings/AboutSettingsSection.vue';
import ChangelogSettingsSection from '../components/settings/ChangelogSettingsSection.vue';
import SettingsLanguageMenu from '../components/settings/SettingsLanguageMenu.vue';
import GeneralSettingsSection from '../components/settings/GeneralSettingsSection.vue';
import HudDisplaySettingsSection from '../components/settings/HudDisplaySettingsSection.vue';
import HudLayoutCenter from '../components/counter-strafing/HudLayoutCenter.vue';
import { localize as l } from '../i18n';
import type { GameDisplayMode } from '../composables/useHudEnvironmentState';
import type { useGameBarWidget } from '../composables/useGameBarWidget';

type SettingsTab = 'displayMode' | 'general' | 'hudLayout' | 'changelog' | 'about';

const props = defineProps<{
  requestedTab?: SettingsTab;
  navigationRequestId?: number;
  widget: ReturnType<typeof useGameBarWidget>;
  gameDisplayMode: GameDisplayMode | null;
}>();

const emit = defineEmits<{ changeDisplayMode: [mode: GameDisplayMode] }>();

const { t } = useI18n();
const activeTab = ref<SettingsTab>('displayMode');
const animateTabChange = ref(false);

const navItems = computed(() => [
  { id: 'displayMode' as const, label: t('settings.displayMode'), desc: t('settings.displayModeDesc'), icon: Monitor },
  { id: 'general' as const, label: t('settings.general'), desc: t('settings.generalDesc'), icon: SlidersHorizontal },
  { id: 'hudLayout' as const, label: l('HUD 布局', 'HUD Layout'), desc: l('安排桌面悬浮窗和小组件窗口内的模块位置与大小', 'Arrange overlay windows and modules inside the Widget'), icon: PanelsTopLeft },
  { id: 'changelog' as const, label: t('settings.changelog'), desc: t('settings.changelogDesc'), icon: ScrollText },
  { id: 'about' as const, label: t('settings.about'), desc: t('settings.aboutDesc'), icon: Info },
]);

watch(
  () => [props.requestedTab, props.navigationRequestId] as const,
  ([tab]) => {
    if (!tab) return;
    animateTabChange.value = false;
    activeTab.value = tab;
    void nextTick(() => {
      animateTabChange.value = true;
    });
  },
  { immediate: true },
);

function selectTab(id: SettingsTab) {
  animateTabChange.value = true;
  activeTab.value = id;
}

const activeMeta = computed(() => navItems.value.find((item) => item.id === activeTab.value)!);
const headerTitle = computed(() => {
  if (activeTab.value !== 'hudLayout') return activeMeta.value.label;
  return props.gameDisplayMode === 'exclusiveFullscreen'
    ? l('小组件布局', 'Widget layout')
    : l('桌面 HUD 布局', 'Desktop HUD layout');
});
const headerDesc = computed(() => {
  if (activeTab.value !== 'hudLayout') return activeMeta.value.desc;
  return props.gameDisplayMode === 'exclusiveFullscreen'
    ? activeMeta.value.desc
    : l(
        '调整各模块独立悬浮窗的位置、大小、锁定，以及开始记录后是否显示。当前显示方式为窗口化。',
        'Arrange each overlay’s position, size, lock, and whether it appears when recording starts. Current display mode is windowed.',
      );
});
</script>

<template>
  <div class="flex h-full min-h-0 bg-base">
    <aside class="flex w-55 shrink-0 flex-col border-r border-border bg-surface" :aria-label="t('settings.nav')">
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
          @click="selectTab(item.id)"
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
        <h2 class="text-balance text-[18px] font-semibold text-fg">{{ headerTitle }}</h2>
        <p class="mt-1 text-pretty text-[13px] text-fg-muted">{{ headerDesc }}</p>
      </header>

      <div
        class="settings-content mx-auto w-full px-6 py-6"
        :class="{
          'settings-content--wide': activeTab === 'hudLayout',
          'settings-content--animate-width': animateTabChange,
        }"
      >
        <Transition :name="animateTabChange ? 'settings-tab' : undefined" mode="out-in">
          <HudDisplaySettingsSection
            v-if="activeTab === 'displayMode'"
            key="display-mode"
            :mode="gameDisplayMode"
            :widget="widget"
            @change-mode="emit('changeDisplayMode', $event)"
          />
          <GeneralSettingsSection v-else-if="activeTab === 'general'" key="general" />
          <HudLayoutCenter v-else-if="activeTab === 'hudLayout'" key="hud-layout" />
          <ChangelogSettingsSection v-else-if="activeTab === 'changelog'" key="changelog" />
          <AboutSettingsSection v-else key="about" />
        </Transition>
      </div>
    </div>
  </div>
</template>
