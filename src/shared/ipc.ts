import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  CompanionCursorState,
  ConstDiveSettings,
  ExecutionMode,
  NotchAnchor,
  NotchStyle,
  NotchViewState,
  OverlayAnnotation,
  ProviderId,
  SessionSnapshot,
} from './types'

export const isTauriRuntime = (): boolean =>
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

export const api = {
  async getSnapshot(): Promise<SessionSnapshot> {
    return invoke<SessionSnapshot>('get_session_snapshot')
  },

  async resizeNotch(width: number, height: number, focus: boolean): Promise<void> {
    if (!isTauriRuntime()) return
    await invoke('resize_notch', { width, height, focus })
  },

  async setViewState(viewState: NotchViewState): Promise<void> {
    if (!isTauriRuntime()) return
    await invoke('set_view_state', { viewState })
  },

  async setNotchStyle(style: NotchStyle, anchor?: NotchAnchor): Promise<SessionSnapshot> {
    return invoke<SessionSnapshot>('set_notch_style', { style, anchor: anchor ?? null })
  },

  async setExecutionMode(mode: ExecutionMode): Promise<SessionSnapshot> {
    return invoke<SessionSnapshot>('set_execution_mode', { mode })
  },

  async updateSettings(patch: Partial<ConstDiveSettings>): Promise<SessionSnapshot> {
    return invoke<SessionSnapshot>('update_settings', { patch })
  },

  async saveProviderKey(provider: ProviderId, secret: string): Promise<SessionSnapshot> {
    return invoke<SessionSnapshot>('save_provider_key', { provider, secret })
  },

  async clearProviderKey(provider: ProviderId): Promise<SessionSnapshot> {
    return invoke<SessionSnapshot>('clear_provider_key', { provider })
  },

  async testProviderConnection(provider: ProviderId): Promise<{ ok: boolean; message: string }> {
    return invoke<{ ok: boolean; message: string }>('test_provider_connection', { provider })
  },

  async startCodexLogin(): Promise<{ ok: boolean; message: string }> {
    return invoke<{ ok: boolean; message: string }>('start_codex_login')
  },

  async submitCommand(text: string): Promise<void> {
    await invoke('submit_command', { text })
  },

  async toggleVoice(active?: boolean): Promise<SessionSnapshot> {
    return invoke<SessionSnapshot>('toggle_voice', { active: active ?? null })
  },

  async pushAudioChunk(pcmBase64: string, sampleRate: number, rms: number): Promise<void> {
    if (!isTauriRuntime()) return
    await invoke('push_audio_chunk', { pcmBase64, sampleRate, rms })
  },

  async resolveConfirmation(id: string, approved: boolean): Promise<void> {
    await invoke('resolve_confirmation', { id, approved })
  },

  async stopSession(reason?: string): Promise<void> {
    await invoke('stop_session', { reason: reason ?? 'user_stop' })
  },

  async restorePreviousFocus(): Promise<void> {
    if (!isTauriRuntime()) return
    await invoke('restore_previous_focus')
  },

  async inspectActiveWindow(): Promise<{ title: string; elementCount: number; preview: string }> {
    return invoke('inspect_active_window')
  },

  async clearAnnotations(): Promise<void> {
    if (!isTauriRuntime()) return
    await invoke('clear_annotations')
  },

  onSnapshot(cb: (snap: SessionSnapshot) => void): Promise<UnlistenFn> {
    return listen<SessionSnapshot>('constdive://snapshot', (e) => cb(e.payload))
  },

  onAnnotations(cb: (items: OverlayAnnotation[]) => void): Promise<UnlistenFn> {
    return listen<OverlayAnnotation[]>('constdive://annotations', (e) => cb(e.payload))
  },

  onCompanionCursor(cb: (cursor: CompanionCursorState) => void): Promise<UnlistenFn> {
    return listen<CompanionCursorState>('constdive://cursor', (e) => cb(e.payload))
  },

  onVoiceOut(cb: (payload: { pcmBase64: string; sampleRate: number; flush?: boolean }) => void): Promise<UnlistenFn> {
    return listen<{ pcmBase64: string; sampleRate: number; flush?: boolean }>(
      'constdive://voice-out',
      (e) => cb(e.payload),
    )
  },

  onToast(cb: (payload: { kind: 'info' | 'success' | 'warning' | 'error'; title: string; description?: string }) => void): Promise<UnlistenFn> {
    return listen('constdive://toast', (e) => cb(e.payload as never))
  },
}
