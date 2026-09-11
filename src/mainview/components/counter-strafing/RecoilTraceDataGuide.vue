<script setup lang="ts">
import SettingsCard from '../settings/SettingsCard.vue';
import { AlertCircle, ChartSpline, CircleHelp, Info, MousePointer2, Target } from 'lucide-vue-next';
import { computed } from 'vue';
import { localize as l } from '../../i18n';

const chartLegend = computed(() => [
  {
    color: 'bg-sky-400',
    label: l('实时轨迹', 'Live path'),
    desc: l('完整保留开火键按下到松开期间的原始鼠标位移，包括最后的甩动；松开后轨迹冻结。坐标是 Raw Input 计数，不是弹着点。', 'The full raw mouse path from fire press to release, including the final flick; the path freezes on release. Coordinates are Raw Input counts, not bullet impacts.'),
  },
]);
</script>

<template>
  <div class="space-y-5">
    <section class="overflow-hidden rounded-lg border border-accent/20 bg-linear-to-br from-sky-500/8 via-surface to-surface px-5 py-5">
      <div class="flex items-start gap-3">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-sky-500/12 text-sky-600">
          <CircleHelp class="h-5 w-5" aria-hidden="true" />
        </div>
        <div class="min-w-0">
          <h3 class="text-[15px] font-semibold text-fg">{{ l('功能概述', 'Overview') }}</h3>
          <p class="mt-1.5 text-[13px] leading-relaxed text-fg-secondary">
            {{ l('压枪轨迹记录开火键按下到松开期间的原始鼠标路径，帮助复盘输入方向与位移。图表只显示当前或上次轨迹，逐次记录可在统计列表中查看。', 'Recoil trace records the raw mouse path from fire press to release to review input direction and displacement. The chart shows the current or latest path; individual records remain in the statistics list.') }}
          </p>
          <p class="mt-2 text-[12px] leading-relaxed text-fg-muted">
            {{ l('采集复用全局唯一 Raw Input 监听。可选的 CS2 数据联动使用官方 GSI 过滤无效场景并确认射击，断连时回退到仅输入模式；两种模式都保留完整尾部。', 'Capture uses the shared Raw Input listener. Optional official CS2 GSI filters invalid contexts and confirms shots, falling back to input-only mode when disconnected. Both modes retain the full tail.') }}
          </p>
        </div>
      </div>
    </section>

    <SettingsCard
      :title="l('轨迹图怎么看', 'How to read the chart')"
      :description="l('当前轨迹与上次轨迹共用同一固定比例尺', 'Current and latest paths share one fixed raw-count scale')"
      :icon="ChartSpline"
    >
      <div class="space-y-4">
        <p class="text-[13px] leading-relaxed text-fg-secondary">
            {{ l('按下开火键开始一段输入，松开时立即冻结，保留至下次开火。比例尺、颜色和粗细在主程序、桌面 HUD 和 Widget 中同步生效。', 'Press fire to start a segment; releasing freezes the path until the next press. Scale, color, and thickness apply consistently in the app, desktop HUD, and Widget.') }}
        </p>
        <p class="text-[12px] leading-relaxed text-fg-muted">
          {{ l('松键后的短暂等待只用于接收延迟的 GSI 射击确认，不再累计鼠标位移，也不会裁掉最后的甩动。持续按住开火键达到 10 秒时，该段输入会被丢弃。', 'The brief wait after release only receives delayed GSI shot confirmation. It adds no mouse movement and does not trim the final flick. A segment held for 10 seconds is discarded.') }}
        </p>
        <div class="grid gap-2 sm:grid-cols-2">
          <div
            v-for="item in chartLegend"
            :key="item.label"
            class="flex gap-3 rounded-lg border border-border-subtle bg-elevated/40 px-3.5 py-3"
          >
            <span class="mt-1 h-8 w-2 shrink-0 rounded-full" :class="item.color" aria-hidden="true" />
            <div class="min-w-0">
              <p class="text-[12px] font-semibold text-fg">{{ item.label }}</p>
              <p class="mt-0.5 text-[11px] leading-relaxed text-fg-muted">{{ item.desc }}</p>
            </div>
          </div>
        </div>
      </div>
    </SettingsCard>

    <SettingsCard
      :title="l('统计指标', 'Metrics')"
      :description="l('只统计完整且未损坏的开火输入段', 'Only complete, undamaged fire segments are counted')"
      :icon="MousePointer2"
    >
      <ul class="space-y-2 text-[12px] leading-relaxed text-fg-secondary">
        <li>
          {{ l('会话样本：本次记录中完成「按下并松开开火键」且通过射击确认的有效段数。干火或损坏段不会进入历史。', 'Session samples: Valid press-and-release segments that passed shot confirmation. Dry-fire or damaged segments are excluded from history.') }}
        </li>
        <li>
          {{ l('纵向输入：会话中各次完整有效输入段纵向位移绝对值的均值，单位 raw。它反映鼠标输入幅度，不表示实际弹着点距离。', 'Vertical input: Mean absolute vertical displacement of complete valid segments in the session, in raw counts. It describes mouse-input magnitude, not impact distance.') }}
        </li>
      </ul>
      <div class="flex gap-2.5 rounded-lg border border-border-subtle bg-elevated/30 px-3.5 py-3">
        <Info class="mt-0.5 h-4 w-4 shrink-0 text-fg-muted" aria-hidden="true" />
        <p class="text-[11px] leading-relaxed text-fg-muted">
          {{ l('轨迹统计与急停、空中同步率相互独立。清空本页统计不会影响其他模块。', 'Trace statistics are independent of counter-strafe and air sync. Clearing this page does not affect other modules.') }}
        </p>
      </div>
    </SettingsCard>

    <SettingsCard :title="l('使用建议', 'Recommended workflow')" :description="l('推荐练习与复盘方式', 'How to practice and review')" :icon="Target">
      <ul class="space-y-3 text-[12px] leading-relaxed text-fg-secondary">
        <li class="flex gap-2.5">
          <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-sky-500" aria-hidden="true" />
          <span>{{ l('先在开火绑定里确认触发键，再开始记录。一次完整压枪应对应一次按下到松开。', 'Confirm the fire binding first, then start recording. One complete pull should be one press-to-release segment.') }}</span>
        </li>
        <li class="flex gap-2.5">
          <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-sky-500" aria-hidden="true" />
          <span>{{ l('结合轨迹方向、拐点与逐次位移复盘鼠标输入。游戏中的实际弹着点仍需在练习中观察。', 'Review input direction, turns, and each recorded displacement. Observe actual bullet impacts separately during practice.') }}</span>
        </li>
        <li class="flex gap-2.5">
          <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-sky-500" aria-hidden="true" />
          <span>{{ l('比例尺只改变显示大小，不改变记录或统计。调大 raw / px 会让同样的位移在图上看起来更短。', 'Scale only changes display size, not records or statistics. A larger raw / px value makes the same movement look shorter.') }}</span>
        </li>
      </ul>
    </SettingsCard>

    <div class="flex gap-2.5 rounded-lg border border-warning/25 bg-warning/5 px-4 py-3.5" role="note">
      <AlertCircle class="mt-0.5 h-4 w-4 shrink-0 text-warning" aria-hidden="true" />
      <p class="text-[11px] leading-relaxed text-fg-secondary">
        {{ l('本功能不读取游戏内存、不注入游戏进程。图中路径是鼠标原始计数，不能当作弹着点或后坐力补偿表。若系统提示需要管理员权限，系 Windows 对全局输入监听的权限要求。', 'This feature does not read game memory or inject into the game process. The path is raw mouse counts, not bullet impacts or a recoil compensation table. Administrator access may be required by Windows for global input capture.') }}
      </p>
    </div>
  </div>
</template>
