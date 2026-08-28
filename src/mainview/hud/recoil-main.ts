import { createApp } from 'vue';
import RecoilTraceHudApp from './RecoilTraceHudApp.vue';
import { installHudGuards } from './hud-guards';
import '../index.css';
import './hud.css';

installHudGuards();
createApp(RecoilTraceHudApp).mount('#app');
