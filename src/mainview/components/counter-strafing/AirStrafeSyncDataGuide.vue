<script setup lang="ts">
import SettingsCard from '../settings/SettingsCard.vue';
import { AlertCircle, CircleHelp, Gauge, Info, MoveHorizontal, Target } from 'lucide-vue-next';
import { computed } from 'vue';
import { localize as l } from '../../i18n';

const syncLegend = computed(() => [
  {
    color: 'text-emerald-500',
    label: l('同步', 'Synced'),
    desc: l('左转只按 A，或右转只按 D。该时间片计入协调率和推算有效率。', 'A left turn with A only, or a right turn with D only. That slice counts toward coordination and estimated effectiveness.'),
  },
  {
    color: 'text-red-500',
    label: l('反向切键', 'Late switch'),
    desc: l('转向已经反向，但仍按着原方向键。对应按键会变红，该时间片不同步。', 'The turn has reversed while the original key is still held. That key turns red and the slice is not synced.'),
  },
  {
    color: 'text-fg-muted',
    label: l('噪声 / 无效转向', 'Noise / invalid turn'),
    desc: l('24ms 滚动水平位移未形成稳定方向时，不记为有效转向，也不计入覆盖率。', 'When the 24ms rolling horizontal motion has no stable direction, the slice is not a valid turn and does not count toward coverage.'),
  },
]);
</script>

<template>
  <div class="space-y-5">
    <section class="overflow-hidden rounded-lg border border-accent/20 bg-linear-to-br from-emerald-500/8 via-surface to-surface px-5 py-5">
      <div class="flex items-start gap-3">
        <div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg bg-emerald-500/12 text-emerald-600">
          <CircleHelp class="h-5 w-5" aria-hidden="true" />
        </div>
        <div class="min-w-0">
          <h3 class="text-[15px] font-semibold text-fg">{{ l('功能概述', 'Overview') }}</h3>
          <p class="mt-1.5 text-[13px] leading-relaxed text-fg-secondary">
            {{ l('本模块用 Raw Input 评估跳跃过程中「鼠标转向」与「A/D 按键」是否协调。跳跃触发后开启一段固定推算窗口（默认 755ms），窗口结束生成一条记录。', 'This module uses Raw Input to estimate whether mouse turning and A/D keys are coordinated during a jump. A jump starts a fixed inferred window (755ms by default), and one record is written when it ends.') }}
          </p>
          <p class="mt-2 text-[12px] leading-relaxed text-fg-muted">
            {{ l('这是一项纯输入代理，不等同于 KZTimer、GOKZ 或 CS2KZ 基于水平速度增长与 AirAccelerate 计算的社区服真值 Sync。可选 GSI 只过滤非对局状态，不参与评分。', 'This is an input-only proxy, not the server truth Sync that KZTimer, GOKZ, or CS2KZ calculate from horizontal speed gain and AirAccelerate. Optional GSI only filters non-match states and does not score the jump.') }}
          </p>
        </div>
      </div>
    </section>

    <SettingsCard
      :title="l('输入代理口径', 'Input proxy model')"
      :description="l('中间大数字是有效转向内的协调率', 'The center number is coordination during valid turns')"
      :icon="MoveHorizontal"
    >
      <div class="space-y-4">
        <p class="text-[13px] leading-relaxed text-fg-secondary">
          {{ l('A/D 会按当前空中输入点亮。每次同步加速会弹出 ×N combo；底条表示空中窗口进度，落地后保持上次结果。', 'A/D light up with the current air input. Each synced accel pops an ×N combo. The rail is air-window progress and holds the last result after landing.') }}
        </p>
        <div class="grid gap-2 sm:grid-cols-2">
          <div
            v-for="item in syncLegend"
            :key="item.label"
            class="rounded-lg border border-border-subtle bg-elevated/40 px-3.5 py-3"
          >
            <p class="text-[12px] font-semibold" :class="item.color">{{ item.label }}</p>
            <p class="mt-0.5 text-[11px] leading-relaxed text-fg-muted">{{ item.desc }}</p>
          </div>
        </div>
      </div>
    </SettingsCard>

    <SettingsCard
      :title="l('统计指标', 'Metrics')"
      :description="l('有效评分才会进入会话平均', 'Only rated jumps enter the session average')"
      :icon="Gauge"
    >
      <ul class="space-y-2 text-[12px] leading-relaxed text-fg-secondary">
        <li>
          {{ l('协调率：匹配时间 ÷ 有效转向时间，是 HUD 的主数字；会话协调率按所有有效评分的总匹配时间 ÷ 总有效转向时间聚合。', 'Coordination: matched time divided by valid-turn time. It is the HUD’s primary number; session coordination uses total matched time divided by total valid-turn time across rated jumps.') }}
        </li>
        <li>
          {{ l('推算有效率：匹配时间 ÷ 整个推算窗口。它保留旧版 syncRate 公式，并满足「有效率 ≈ 协调率 × 覆盖率」。', 'Estimated effectiveness: matched time divided by the full inferred window. It preserves the legacy syncRate formula and satisfies “effectiveness ≈ coordination × coverage.”') }}
        </li>
        <li>
          {{ l('有效转向覆盖：超过噪声阈值的转向时间占窗口的比例。覆盖率过低说明这次跳跃几乎没有有效转向。', 'Turn coverage: Valid turning time above the noise threshold, as a fraction of the window. Very low coverage means almost no usable turning.') }}
        </li>
        <li>
          {{ l('加速次数：转向与按键同向切换成功的次数，对应 HUD 上的 ×N combo。', 'Accels: Successful same-direction turn-and-key switches, shown as the ×N combo.') }}
        </li>
        <li>
          {{ l('切键偏移：后续反转中，独占同向按键形成时间减去转向起点；负数为提前，正数为滞后。另列平均绝对误差；首次转向不计样本，未完成的切换只计漏切。', 'Switch offset: for later reversals, exclusive matching-key time minus turn onset; negative is early and positive is late. Mean absolute error is shown separately. The first turn is excluded, and incomplete switches count only as misses.') }}
        </li>
        <li>
          {{ l('Overlap / Dead air：分别表示 A、D 同时按下和两键均未按下占窗口的比例；反向键比例表示明确转向时只按错侧键的时间。', 'Overlap / dead air: the share of the window with both A/D held or neither held. Opposed rate is time with only the wrong-side key during a clear turn.') }}
        </li>
        <li>
          {{ l('有效跳跃：覆盖率至少 15%，且有效转向不少于 100ms 的跳跃。未达标准的记录仍会显示，但不计入会话平均。', 'Rated jumps: Coverage of at least 15% and at least 100ms of valid turning. Unrated jumps stay in the list but are excluded from the session average.') }}
        </li>
      </ul>
      <div class="flex gap-2.5 rounded-lg border border-border-subtle bg-elevated/30 px-3.5 py-3">
        <Info class="mt-0.5 h-4 w-4 shrink-0 text-fg-muted" aria-hidden="true" />
        <p class="text-[11px] leading-relaxed text-fg-muted">
          {{ l('推算空中窗口与鼠标噪声阈值只影响本模块。改窗口长度不会改游戏内跳跃物理，只改评分取样时长。', 'The inferred air window and mouse noise threshold affect only this module. Changing the window does not change in-game jump physics; it only changes how long the jump is scored.') }}
        </p>
      </div>
    </SettingsCard>

    <SettingsCard :title="l('使用建议', 'Recommended workflow')" :description="l('推荐练习与复盘方式', 'How to practice and review')" :icon="Target">
      <ul class="space-y-3 text-[12px] leading-relaxed text-fg-secondary">
        <li class="flex gap-2.5">
          <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-500" aria-hidden="true" />
          <span>{{ l('先确认 A/D 与跳跃绑定，再开始记录。标准同高度跳可保持 755ms 窗口；更高或更远的跳再加长取样。', 'Confirm A/D and jump bindings, then start recording. Keep 755ms for a standard same-height jump; lengthen the window for higher or longer jumps.') }}</span>
        </li>
        <li class="flex gap-2.5">
          <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-500" aria-hidden="true" />
          <span>{{ l('协调率看「明确转向时按键是否同向」，推算有效率同时反映整个窗口里的转向覆盖。协调率高但有效率低，通常先检查覆盖率与 dead air。', 'Coordination asks whether keys match during clear turns; estimated effectiveness also reflects turn coverage across the window. High coordination with low effectiveness usually points to coverage or dead air.') }}</span>
        </li>
        <li class="flex gap-2.5">
          <span class="mt-1.5 h-1.5 w-1.5 shrink-0 rounded-full bg-emerald-500" aria-hidden="true" />
          <span>{{ l('若桌面轻微抖动被算成转向，可提高鼠标噪声阈值；若细微同步切键被吃掉，再把阈值调低。', 'Raise the mouse noise threshold if desk vibration is counted as turning; lower it if fine sync switches are being dropped.') }}</span>
        </li>
      </ul>
    </SettingsCard>

    <div class="flex gap-2.5 rounded-lg border border-warning/25 bg-warning/5 px-4 py-3.5" role="note">
      <AlertCircle class="mt-0.5 h-4 w-4 shrink-0 text-warning" aria-hidden="true" />
      <p class="text-[11px] leading-relaxed text-fg-secondary">
        {{ l('本功能不读取游戏内存、不注入游戏进程，也不能代替游戏内速度或空气加速计算。管理员权限提示来自 Windows 对全局输入监听的要求。', 'This feature does not read game memory or inject into the game process, and it is not a substitute for in-game speed or air-accelerate math. Administrator prompts come from Windows global input capture requirements.') }}
      </p>
    </div>
  </div>
</template>
