import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { openUrl } from '@tauri-apps/plugin-opener';
import { getCurrentWindow, PhysicalSize } from '@tauri-apps/api/window';
import type { DownloadUpdateResult, UpdateCheckResult, UpdateProgressEvent } from '@core/update/types';
import type { ChangelogReleaseDetail, ChangelogReleaseSummary } from '@core/update/changelog';
import type { AppLocale } from './i18n';

export const isTauriRuntime =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
const appWindow = isTauriRuntime ? getCurrentWindow() : null;

function waitForFirstPaint(): Promise<void> {
  return new Promise((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  });
}

export async function showMainWindowAfterFirstPaint(): Promise<void> {
  await waitForFirstPaint();
  if (!appWindow) return;
  await appWindow.show();

  try {
    const size = await appWindow.innerSize();
    await appWindow.setSize(new PhysicalSize(size.width + 1, size.height));
    await appWindow.setSize(new PhysicalSize(size.width, size.height));
  } catch {
    // The resize nudge only works around an occasional WebView2 first-paint issue.
  }
}

export async function openExternalUrl(url: string): Promise<void> {
  try {
    await openUrl(url);
  } catch {
    window.open(url, '_blank', 'noopener,noreferrer');
  }
}

export async function minimizeWindow(): Promise<void> {
  await appWindow?.minimize();
}

export async function toggleMaximizeWindow(): Promise<void> {
  await appWindow?.toggleMaximize();
}

export async function closeWindow(): Promise<void> {
  await appWindow?.close();
}

export async function closeApp(): Promise<void> {
  if (!isTauriRuntime) return;
  await invoke('close_app');
}

export async function setAppLocale(locale: AppLocale): Promise<void> {
  if (!isTauriRuntime) return;
  await invoke('set_app_locale', { locale });
}

export async function getAppVersion(): Promise<string> {
  return invoke<string>('get_app_version');
}

export async function checkForUpdate(): Promise<UpdateCheckResult> {
  return invoke<UpdateCheckResult>('check_for_update');
}

export async function listChangelogReleases(): Promise<ChangelogReleaseSummary[]> {
  return invoke('list_changelog_releases');
}

export async function getChangelogRelease(tag: string): Promise<ChangelogReleaseDetail> {
  return invoke('get_changelog_release', { tag });
}

export async function downloadUpdate(version: string): Promise<DownloadUpdateResult> {
  return invoke<DownloadUpdateResult>('download_update', { version });
}

export async function applyUpdateAndRestart(newExePath: string): Promise<void> {
  await invoke('apply_update_and_restart', { newExePath });
}

export async function onUpdateProgress(
  handler: (event: UpdateProgressEvent) => void,
): Promise<UnlistenFn> {
  return listen<UpdateProgressEvent>('update-progress', (event) => {
    handler(event.payload);
  });
}
