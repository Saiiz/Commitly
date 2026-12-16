import { invoke, isTauri } from '@tauri-apps/api/core';
import { open as openDialog } from '@tauri-apps/plugin-dialog';

import { isRecord, pickOneOf } from './storage';

/**
 * Typed bridge to the Rust backend. Every command returns a `Result` instead
 * of throwing, so the UI always handles failures explicitly.
 */

export type HeadState =
  | { kind: 'branch'; name: string }
  | { kind: 'unborn'; name: string }
  | { kind: 'detached'; commit: string };

export interface RepositoryInfo {
  root: string;
  name: string;
  head: HeadState;
}

export const APP_ERROR_CODES = [
  'invalid_path',
  'path_not_found',
  'not_a_directory',
  'not_a_repository',
  'bare_repository',
  'unsafe_repository',
  'git_not_found',
  'git_timeout',
  'git_failed',
  'output_too_large',
  'io',
  'internal',
  'ipc_unavailable',
] as const;
export type AppErrorCode = (typeof APP_ERROR_CODES)[number];

export interface AppError {
  code: AppErrorCode;
  /** Technical detail, shown only on demand. */
  message: string;
}

export type Result<T> = { ok: true; value: T } | { ok: false; error: AppError };

/** Normalizes anything thrown by `invoke` or a plugin into an `AppError`. */
export function toAppError(error: unknown): AppError {
  if (isRecord(error) && typeof error.code === 'string' && typeof error.message === 'string') {
    return { code: pickOneOf(error.code, APP_ERROR_CODES, 'internal'), message: error.message };
  }
  if (error instanceof Error) return { code: 'internal', message: error.message };
  return { code: 'internal', message: typeof error === 'string' ? error : 'Unknown error' };
}

const unavailable: AppError = {
  code: 'ipc_unavailable',
  message: 'The Tauri runtime is not available in this context.',
};

async function call<T>(command: string, args?: Record<string, unknown>): Promise<Result<T>> {
  if (!isTauri()) return { ok: false, error: unavailable };
  try {
    return { ok: true, value: await invoke<T>(command, args) };
  } catch (error) {
    return { ok: false, error: toAppError(error) };
  }
}

export function openRepository(path: string): Promise<Result<RepositoryInfo>> {
  return call<RepositoryInfo>('open_repository', { path });
}

/** Native folder picker. Resolves to `null` when the user cancels. */
export async function pickDirectory(title: string): Promise<Result<string | null>> {
  if (!isTauri()) return { ok: false, error: unavailable };
  try {
    const selected = await openDialog({ directory: true, multiple: false, title });
    return { ok: true, value: selected };
  } catch (error) {
    return { ok: false, error: toAppError(error) };
  }
}
