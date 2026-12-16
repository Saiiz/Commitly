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

/** A multi-step Git operation stopped in the middle (usually on a conflict). */
export const REPOSITORY_OPERATIONS = [
  'merge',
  'rebase',
  'applyMailbox',
  'cherryPick',
  'revert',
  'bisect',
] as const;
export type RepositoryOperation = (typeof REPOSITORY_OPERATIONS)[number];

export interface RepositoryInfo {
  root: string;
  name: string;
  head: HeadState;
  operations: RepositoryOperation[];
  /** Filter drivers declared by the repository itself, which Commitly never runs. */
  disabledFilters: string[];
}

export const APP_ERROR_CODES = [
  'invalid_path',
  'path_not_found',
  'not_a_directory',
  'not_a_repository',
  'bare_repository',
  'unsafe_repository',
  'worktree_outside_repository',
  'unsafe_configuration',
  'git_not_found',
  'git_version_unsupported',
  'git_timeout',
  'git_failed',
  'output_too_large',
  'network_blocked',
  'repository_unavailable',
  'no_repository_open',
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

/** Opens the repository containing `path` and makes it the window's repository. */
export function openRepository(path: string): Promise<Result<RepositoryInfo>> {
  return call<RepositoryInfo>('open_repository', { path });
}

/** Checks the open repository again. The backend knows which one it is. */
export function refreshRepository(): Promise<Result<RepositoryInfo>> {
  return call<RepositoryInfo>('refresh_repository');
}

/** Errors after which the backend has closed the repository. */
const CLOSING_ERROR_CODES: readonly AppErrorCode[] = [
  'repository_unavailable',
  'worktree_outside_repository',
  'unsafe_configuration',
  'unsafe_repository',
  'no_repository_open',
];

export function closesRepository(code: AppErrorCode): boolean {
  return CLOSING_ERROR_CODES.includes(code);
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
