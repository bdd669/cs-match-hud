<script setup lang="ts">
import HudDisplaySettingsControls from './HudDisplaySettingsControls.vue';
import type { useCounterStrafing } from '../../composables/useCounterStrafing';

const props = defineProps<{
  cs: ReturnType<typeof useCounterStrafing>;
}>();

const busy = props.cs.busy;
</script>

<template>
  <HudDisplaySettingsControls :cs="cs" :disabled="busy" />
</template>
