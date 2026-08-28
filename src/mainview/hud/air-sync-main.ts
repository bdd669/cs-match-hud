import { createApp } from 'vue';
import AirStrafeSyncHudApp from './AirStrafeSyncHudApp.vue';
import { installHudGuards } from './hud-guards';
import '../index.css';
import './hud.css';

installHudGuards();
createApp(AirStrafeSyncHudApp).mount('#app');
