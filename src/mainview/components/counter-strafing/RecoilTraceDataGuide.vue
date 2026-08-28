<script setup lang="ts">
import SettingsCard from '../settings/SettingsCard.vue';
import { AlertCircle, ChartSpline, CircleHelp, Info, MousePointer2, Target } from 'lucide-vue-next';
import { computed } from 'vue';
import { localize as l } from '../../i18n';

const chartLegend = computed(() => [
  {
    color: 'bg-sky-400',
    label: l('实时轨迹', 'Live path'),
    desc: l('开火键按下到松开期间的原始鼠标位移；松开后会用净化后的有效段替换。坐标是 Raw Input 计数，不是弹着点。', 'Raw mouse displacement from fire press to release; after release the cleaned effective segment replaces it. Coordinates are Raw Input counts, not bullet impacts.'),
  },
  {
    color: 'bg-white/55',
    label: l('平均轨迹', 'Average path'),
    desc: l('本次会话中所有完整、未损坏输入段在时间轴上对齐后的均值路径。', 'Mean path of every complete, undamaged segment in this session, aligned over time.'),
  },
  {
    color: 'bg-sky-500/35',
    label: l('历史轨迹', 'History paths'),
    desc: l('最近若干次完整输入段的半透明叠加，用来对照本次与平均的偏移。', 'Recent complete segments overlaid at reduced opacity, for comparing this pull against the average.'),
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
            {{ l('压枪轨迹记录开火键按下到松开期间的原始鼠标路径，用来复盘压枪手感是否稳定、纵向补偿是否足够。它不读取游戏内存，也不模拟弹道或后坐力表。', 'Recoil trace records the raw mouse path from fire press to release, so you can review whether the pull is consistent and whether vertical compensation is enough. It does not read game memory or simulate bullet trajectories or recoil tables.') }}
          </p>
          <p class="mt-2 text-[12px] leading-relaxed text-fg-muted">
            {{ l('采集复用全局唯一 Raw Input 监听。可选的 CS2 数据联动使用官方 GSI 确认最后一次射击的时间上界并裁掉松键后的污染尾段；GSI 不是弹道或逐发时钟，断连时自动回退到高置信度的仅输入裁剪。', 'Capture uses the shared Raw Input listener. Optional CS2 data integration uses official GSI to confirm the last-shot time bound and trim polluted tails after release. GSI is not a ballistic or per-bullet clock, and the module falls back to high-confidence input-only trimming when disconnected.') }}
          </p>
        </div>
      </div>
    </section>

    <SettingsCard
      :title="l('轨迹图怎么看', 'How to read the chart')"
      :description="l('实时、历史与平均共用同一固定比例尺', 'Live, history, and average traces share one fixed scale')"
      :icon="ChartSpline"
    >
      <div class="space-y-4">
        <p class="text-[13px] leading-relaxed text-fg-secondary">
          {{ l('按下开火键开始一段输入，松开后完成样本。图中向上通常对应压枪时的纵向补偿方向；左右偏移表示水平拉枪是否走偏。比例尺、颜色和粗细可在 HUD 设置中调整，实时、历史、平均和 Widget 同步变化。', 'Press fire to start a segment and release to finish it. Upward motion is typically the vertical compensation of a recoil pull; left/right drift shows horizontal wander. Scale, color, and thickness can be changed in HUD settings for live, history, average, and Widget traces together.') }}
        </p>
        <p class="text-[12px] leading-relaxed text-fg-muted">
          {{ l('有效段截止于松键时刻与最后一次弹药下降观测上界的较早者。GSI 只辅助确认尾段，不能对齐每一颗子弹。', 'The effective segment ends at the earlier of fire-release and the last ammo-drop observation bound. GSI only helps confirm the tail; it cannot align every bullet.') }}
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
      :description="l('只统计完整且未损坏的开火输入段', 'Only complete, undamaged fire segments are scored')"
      :icon="MousePointer2"
    >
      <ul class="space-y-2 text-[12px] leading-relaxed text-fg-secondary">
        <li>
          {{ l('会话样本：本次记录中完成「按下并松开开火键」且通过射击确认的有效段数。干火或损坏段不会进入平均轨迹。', 'Session samples: Valid press-and-release fire segments that passed shot confirmation. Dry-fire or damaged segments are excluded from the average.') }}
        </li>
        <li>
          {{ l('水平离散：各次轨迹相对平均路径在水平方向的均方根偏差，单位 raw。数值越低，左右走枪越稳。', 'Horizontal spread: RMS horizontal deviation from the average path, in raw counts. Lower means less left/right wander.') }}
        </li>
        <li>
          {{ l('纵向补偿：各次完整输入段纵向位移绝对值的均值，单位 raw。用来对照压枪下拉是否足够，而不是弹着点距离。', 'Vertical input: Mean absolute vertical displacement of complete segments, in raw counts. Use it to judge whether the downward pull is enough, not impact distance.') }}
        </li>
        <li>
          {{ l('重复性：相对平均路径的形状接近程度。越接近 100%，多次压枪路径越重合。', 'Repeatability: How closely successive paths match the average. Closer to 100% means more repeatable pulls.') }}
        </li>
      </ul>
      <div class="flex gap-2.5 rounded-lg border border-border-subtle bg-elevated/30 px-3.5 py-3">
        <Info class="mt-0.5 h-4 w-4 shrink-0 text-fg-muted" aria-hidden="true" />
        <p class="text-[11px] leading-relaxed text-fg-muted">
          {{ l('轨迹统计与急停、空中同步率相互独立。清空本页统计不会影响其他模块。损坏或未完成的输入段不会进入平均轨迹。', 'Trace statistics are independent of counter-strafe and air sync. Clearing this page does not affect other modules. Damaged or incomplete segments are excluded from the average.') }}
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
          <span>{{ l('先看重复性与水平离散，再看纵向补偿。路径乱、左右晃，通常比“拉得不够深”更先暴露问题。', 'Read repeatability and horizontal spread before vertical compensation. A wandering path usually shows up before a pull that is simply too short.') }}</span>
        </li>
        <li class="flex gap-2.5">
          <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-sky-500" aria-hidden="true" />
          <span>{{ l('比例尺只改变显示大小，不改变统计。调大 raw / px 会让同样的位移在图上看起来更短。', 'Scale only changes display size, not the statistics. A larger raw / px value makes the same motion look shorter.') }}</span>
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
