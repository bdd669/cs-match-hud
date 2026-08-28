import { createI18n } from 'vue-i18n';
import enUS from './en-US.json';
import zhCN from './zh-CN.json';

export const APP_LOCALES = ['zh-CN', 'en-US'] as const;
export type AppLocale = (typeof APP_LOCALES)[number];
export type LocalePreference = 'system' | AppLocale;

const STORAGE_KEY = 'cs-match-hud.locale-preference.v1';

export const I18N_MESSAGES = { 'zh-CN': zhCN, 'en-US': enUS } as const;

export function resolveSystemLocale(
  language = typeof navigator !== 'undefined' ? navigator.language : 'en-US',
): AppLocale {
  return language.toLowerCase().startsWith('zh') ? 'zh-CN' : 'en-US';
}

export function readLocalePreference(): LocalePreference {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    if (value === 'zh-CN' || value === 'en-US' || value === 'system') return value;
  } catch {
    // Storage can be unavailable in restricted WebViews.
  }
  return 'system';
}

export function resolveLocale(preference: LocalePreference): AppLocale {
  return preference === 'system' ? resolveSystemLocale() : preference;
}

export function persistLocalePreference(preference: LocalePreference): void {
  try {
    localStorage.setItem(STORAGE_KEY, preference);
  } catch {
    // The active session still switches even if persistence fails.
  }
}

export const i18n = createI18n({
  legacy: false,
  locale: resolveLocale(readLocalePreference()),
  fallbackLocale: 'en-US',
  messages: I18N_MESSAGES,
});

export function currentLocale(): AppLocale {
  return i18n.global.locale.value as AppLocale;
}

/** Reactive inline copy helper for one-off UI phrases. */
export function localize(zhCNText: string, enUSText: string): string {
  return currentLocale() === 'zh-CN' ? zhCNText : enUSText;
}

const EN_ERROR_REPLACEMENTS: ReadonlyArray<readonly [string, string]> = [
  ['无法获取程序路径', 'Could not locate the application executable'],
  ['无法获取程序所在目录', 'Could not locate the application directory'],
  ['无法定位程序目录', 'Could not locate the application directory'],
  ['读取设置失败', 'Could not read settings'],
  ['解析设置失败', 'Could not parse settings'],
  ['保存设置失败', 'Could not save settings'],
  ['序列化设置失败', 'Could not serialize settings'],
  ['创建 HTTP 客户端失败', 'Could not create the HTTP client'],
  ['获取发布列表失败', 'Could not fetch releases'],
  ['解析发布列表失败', 'Could not parse the release list'],
  ['获取更新详情失败', 'Could not fetch release details'],
  ['解析更新详情失败', 'Could not parse release details'],
  ['检查更新失败', 'Could not check for updates'],
  ['解析更新信息失败', 'Could not parse update information'],
  ['下载更新失败', 'Could not download the update'],
  ['文件校验失败', 'File verification failed'],
  ['更新文件不存在，请重新下载', 'The update file is missing. Download it again'],
  ['版本号无效', 'Invalid version number'],
  ['该版本不可用', 'This version is unavailable'],
  ['未找到版本', 'Could not find version'],
  ['的发布说明', ' release notes'],
  ['按键监听启动失败', 'Input capture could not start'],
  ['监听全局按键通常需要管理员权限', 'Global input capture normally requires administrator access'],
  ['请右键「CS 对局 HUD」→「以管理员身份运行」后重试', 'Right-click CS Match HUD, select Run as administrator, and try again'],
  ['急停采集仅支持 Windows', 'Counter-strafe capture is only supported on Windows'],
  ['显示急停评估 HUD 失败', 'Could not show the counter-strafe HUD'],
  ['显示 HUD 失败', 'Could not show the HUD'],
  ['创建急停评估 HUD 窗口失败', 'Could not create the counter-strafe HUD window'],
  ['创建 HUD 窗口失败', 'Could not create the HUD window'],
  ['启动急停记录失败', 'Could not start counter-strafe recording'],
  ['停止急停记录失败', 'Could not stop counter-strafe recording'],
  ['下载 Widget 失败', 'Could not download the Widget'],
  ['获取 Widget 版本信息失败', 'Could not fetch Widget version information'],
  ['查询 Widget 状态失败', 'Could not query Widget status'],
  ['Widget 安装包校验失败', 'Widget package verification failed'],
  ['无法打开安装包', 'Could not open the package'],
  ['无法读取 zip 安装包（文件可能已损坏）', 'Could not read the zip package; the file may be corrupted'],
  ['安装任务失败', 'Widget setup task failed'],
  ['路径不存在', 'Path does not exist'],
  ['安装包不完整', 'The package is incomplete'],
  ['仅支持 .zip 安装包', 'Only .zip packages are supported'],
  ['无法获取配置目录', 'Could not locate the configuration directory'],
  ['请求失败', 'Request failed'],
  ['操作失败，请稍后重试', 'The action failed. Try again later'],
  ['停止确认超时', 'Stop confirmation timed out'],
  ['启动确认超时', 'Start confirmation timed out'],
  ['停止空中同步失败', 'Could not stop air-strafe sync'],
  ['未检测到弹药下降，已忽略干火输入段', 'No ammo drop was detected, so the dry-fire segment was ignored'],
];

/** Localize app/backend error summaries while retaining unknown diagnostic details verbatim. */
export function localizeErrorMessage(error: unknown): string {
  const raw = (error instanceof Error ? error.message : String(error)).replace(/^Error:\s*/, '');
  if (currentLocale() === 'zh-CN') return raw;
  let translated = raw;
  for (const [source, target] of EN_ERROR_REPLACEMENTS) {
    translated = translated.replaceAll(source, target);
  }
  return translated;
}

export function setDocumentLocale(locale: AppLocale): void {
  if (typeof document === 'undefined') return;
  document.documentElement.lang = locale;
  document.title = locale === 'zh-CN' ? 'CS 对局 HUD' : 'CS Match HUD';
}

export function applyResolvedLocale(locale: AppLocale): void {
  i18n.global.locale.value = locale;
  setDocumentLocale(locale);
}

export async function setLocale(
  preference: LocalePreference,
  syncNative?: (locale: AppLocale) => Promise<void>,
): Promise<AppLocale> {
  persistLocalePreference(preference);
  const locale = resolveLocale(preference);
  i18n.global.locale.value = locale;
  setDocumentLocale(locale);
  await syncNative?.(locale);
  return locale;
}
