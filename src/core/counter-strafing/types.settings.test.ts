import { describe, expect, it } from 'vitest';
import { mergeCounterStrafingSettings } from './types';

describe('counter strafing chart settings', () => {
  it('默认将滚轮下设为跳跃副绑定，并保留用户明确禁用的设置', () => {
    expect(mergeCounterStrafingSettings({}).keyMap.jumpSecondary).toEqual({
      kind: 'wheel',
      direction: 'down',
      label: '滚轮下',
    });

    expect(mergeCounterStrafingSettings({
      keyMap: {
        jumpSecondary: { kind: 'disabled', label: '未设置' },
      } as any,
    }).keyMap.jumpSecondary).toEqual({ kind: 'disabled', label: '未设置' });
  });

  it('旧设置默认开启 GSI 增强', () => {
    const settings = mergeCounterStrafingSettings({});
    expect(settings.gsiEnhancementEnabled).toBe(true);
  });

  it('保留用户关闭的 GSI 增强设置', () => {
    const settings = mergeCounterStrafingSettings({
      gsiEnhancementEnabled: false,
    });
    expect(settings.gsiEnhancementEnabled).toBe(false);
  });

  it('将旧版空中同步噪声阈值 1 迁移为三桶滤波的最小值 2', () => {
    expect(mergeCounterStrafingSettings({}).airSyncNoiseThreshold).toBe(2);
    expect(mergeCounterStrafingSettings({ airSyncNoiseThreshold: 1 }).airSyncNoiseThreshold).toBe(2);
    expect(mergeCounterStrafingSettings({ airSyncNoiseThreshold: 5 }).airSyncNoiseThreshold).toBe(5);
  });

  it('旧设置默认使用直线折线图', () => {
    const settings = mergeCounterStrafingSettings({});
    expect(settings.assessmentChartType).toBe('line');
  });

  it('保留散点模式', () => {
    const settings = mergeCounterStrafingSettings({
      assessmentChartType: 'scatter',
    });
    expect(settings.assessmentChartType).toBe('scatter');
  });

  it('将旧 Game Bar 面板字段迁移到新版面板 profile 并保留旧值', () => {
    const settings = mergeCounterStrafingSettings({
      gamebarShowAssessmentChart: false,
      gamebarShowShootingChart: true,
      gamebarAssessmentRatio: 0.3,
      gamebarAssessmentOnTop: false,
    });
    const assessment = settings.hudLayout.gameBarPanel.modules.find((module) => module.id === 'counter-strafing-assessment');
    const shooting = settings.hudLayout.gameBarPanel.modules.find((module) => module.id === 'shooting-error');

    expect('gamebarShowAssessmentChart' in settings).toBe(false);
    expect('gamebarAssessmentRatio' in settings).toBe(false);
    expect(settings.gameBarWidget).toEqual({
      showAssessmentChart: false,
      showShootingChart: true,
      assessmentRatio: 0.3,
      assessmentOnTop: false,
    });
    expect(settings.hudLayout.version).toBe(2);
    expect(assessment).toMatchObject({ visible: false, height: 300, zIndex: 1 });
    expect(shooting).toMatchObject({ visible: true, height: 700, zIndex: 0 });
  });

  it('鍗曠嫭淇濈暀 Game Bar 鎬ュ仠鍐呴儴鍥捐〃璁剧疆', () => {
    const settings = mergeCounterStrafingSettings({
      gameBarWidget: {
        showAssessmentChart: true,
        showShootingChart: false,
        assessmentRatio: 0.35,
        assessmentOnTop: false,
      },
    });

    expect(settings.gameBarWidget).toEqual({
      showAssessmentChart: true,
      showShootingChart: false,
      assessmentRatio: 0.35,
      assessmentOnTop: false,
    });
  });

  it('保持 Game Bar 面板与画布布局相互独立', () => {
    const settings = mergeCounterStrafingSettings({});
    const panelModule = settings.hudLayout.gameBarPanel.modules[0];
    const canvasModule = settings.hudLayout.gameBarCanvas.modules[0];

    panelModule.u = 0.75;
    panelModule.width = 640;

    expect(canvasModule.u).toBe(0.02);
    expect(canvasModule.width).toBe(360);
    expect(settings.hudLayout.gameBarPanel).not.toBe(settings.hudLayout.gameBarCanvas);
    expect(panelModule).not.toBe(canvasModule);
  });

  it('保留已有新版画布布局且不再用旧字段覆盖', () => {
    const source = mergeCounterStrafingSettings({}).hudLayout;
    source.gameBarPanel.modules[0].visible = true;
    source.gameBarCanvas.modules[0].u = 0.64;
    const settings = mergeCounterStrafingSettings({
      gamebarShowAssessmentChart: false,
      hudLayout: source,
    });

    expect(settings.hudLayout.gameBarPanel.modules[0].visible).toBe(true);
    expect(settings.hudLayout.gameBarCanvas.modules[0].u).toBe(0.64);
  });

  it('从部分新版布局中补齐缺失 HUD 模块', () => {
    const settings = mergeCounterStrafingSettings({
      hudLayout: {
        version: 1,
        gameBarCanvas: {
          mode: 'canvas',
          canvasWidth: 1920,
          canvasHeight: 1080,
          modules: [{
            id: 'counter-strafing-assessment',
            visible: false,
            u: 0.4,
            v: 0.3,
            width: 480,
            height: 180,
            opacity: 0.8,
            zIndex: 5,
          }],
        },
      } as any,
    });

    expect(settings.hudLayout.gameBarCanvas.modules).toHaveLength(4);
    expect(settings.hudLayout.gameBarCanvas.modules[0]).toMatchObject({
      id: 'counter-strafing-assessment',
      visible: false,
      u: 0.4,
      width: 480,
    });
    expect(settings.hudLayout.gameBarCanvas.modules.map((module) => module.id)).toContain('recoil-trace');
    expect(settings.hudLayout.gameBarCanvas.modules.map((module) => module.id)).toContain('air-strafe-sync');
  });

  it('保留桌面 HUD 的显示器选择且不影响 Game Bar 布局', () => {
    const source = mergeCounterStrafingSettings({}).hudLayout;
    source.desktop.modules[0].monitorId = 'DISPLAY-SECONDARY';
    const settings = mergeCounterStrafingSettings({ hudLayout: source });

    expect(settings.hudLayout.desktop.modules[0].monitorId).toBe('DISPLAY-SECONDARY');
    expect(settings.hudLayout.gameBarCanvas.modules[0].monitorId).toBeUndefined();
  });

  it('旧设置默认 HUD 背景全透明', () => {
    const settings = mergeCounterStrafingSettings({});
    expect(settings.hudAssessmentBackgroundColor).toBe('#00000000');
    expect(settings.hudShootingBackgroundColor).toBe('#00000000');
    expect(settings.recoilTraceHudBackgroundColor).toBe('#00000000');
    expect(settings.airStrafeSyncHudBackgroundColor).toBe('#00000000');
  });

  it('规范化 HUD 背景 HEX 并保留合法 8 位色值', () => {
    const settings = mergeCounterStrafingSettings({
      hudAssessmentBackgroundColor: '#7dd3fc',
      hudShootingBackgroundColor: 'abc',
      recoilTraceHudBackgroundColor: '#02061780',
      airStrafeSyncHudBackgroundColor: 'not-a-color',
    });
    expect(settings.hudAssessmentBackgroundColor).toBe('#7DD3FCFF');
    expect(settings.hudShootingBackgroundColor).toBe('#AABBCCFF');
    expect(settings.recoilTraceHudBackgroundColor).toBe('#02061780');
    expect(settings.airStrafeSyncHudBackgroundColor).toBe('#00000000');
  });
});
