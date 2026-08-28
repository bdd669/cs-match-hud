export const INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS = 3_000;
export const START_CONFIRM_TIMEOUT_MESSAGE = '启动确认超时';
export const STOP_CONFIRM_TIMEOUT_MESSAGE = '停止确认超时';

export function withTimeout<T>(promise: Promise<T>, ms: number, message: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    let settled = false;
    const finish = (action: () => void) => {
      if (settled) return;
      settled = true;
      action();
    };
    const timer = setTimeout(() => {
      finish(() => reject(new Error(message)));
    }, ms);
    promise.then(
      (value) => {
        clearTimeout(timer);
        finish(() => resolve(value));
      },
      (cause) => {
        clearTimeout(timer);
        finish(() => reject(cause));
      },
    );
  });
}
