export type NotchStyle = 'flush_top' | 'floating_pill'
export type NotchAnchor = 'center' | 'left' | 'right'
export type ExecutionMode = 'dry_run' | 'background' | 'drive'
export type ProviderId =
  | 'gemini_live'
  | 'openai_realtime'
  | 'openrouter'
  | 'chatgpt_codex'

export type NotchViewState =
  | 'docked'
  | 'listening'
  | 'command'
  | 'working'
  | 'confirm'
  | 'drawer'

export type PointerTolerance = 'sensitive' | 'standard' | 'controller'

export type OverlayAnnotation =
  | {
      id: string
      kind: 'label'
      x: number
      y: number
      text: string
      ttlMs: number
      createdAt: number
    }
  | {
      id: string
      kind: 'box'
      x: number
      y: number
      w: number
      h: number
      text?: string
      ttlMs: number
      createdAt: number
    }
  | {
      id: string
      kind: 'line'
      x1: number
      y1: number
      x2: number
      y2: number
      text?: string
      ttlMs: number
      createdAt: number
    }
  | {
      id: string
      kind: 'circle'
      x: number
      y: number
      r: number
      text?: string
      ttlMs: number
      createdAt: number
    }

export interface CompanionCursorState {
  visible: boolean
  x: number
  y: number
  clicking: boolean
  label?: string
  mode: ExecutionMode
}

export interface ConfirmRequest {
  id: string
  title: string
  detail: string
  reason: string
  destructive: boolean
  timeoutSec: number
  actionSummary: string
}

export interface ActionHistoryItem {
  id: string
  summary: string
  mode: ExecutionMode
  status: 'ok' | 'denied' | 'cancelled' | 'error'
  elapsedMs: number
  timestamp: number
}

export interface SixClockMetrics {
  observationMs: number
  transportMs: number
  inferenceMs: number
  dispatchMs: number
  appResponseMs: number
  feedbackMs: number
}

export interface ProviderStatus {
  id: ProviderId
  label: string
  configured: boolean
  model: string
  defaultModel: string
  authKind: 'api_key' | 'oauth_codex'
  keyPrefixHint: string
  description: string
}

export interface ConstDiveSettings {
  notchStyle: NotchStyle
  notchAnchor: NotchAnchor
  autoHideNotch: boolean
  executionMode: ExecutionMode
  activeProvider: ProviderId
  models: Record<ProviderId, string>
  pointerTolerance: PointerTolerance
  companionCursor: boolean
  bargeInEnabled: boolean
  gamepadFilter: boolean
  targetAppLockTitle: string | null
}

export interface SessionSnapshot {
  viewState: NotchViewState
  epoch: number
  voiceActive: boolean
  liveConnected: boolean
  micLevel: number
  partialTranscript: string
  statusText: string
  lastAnswer: string | null
  activeStep: string | null
  stepElapsedMs: number
  pendingConfirm: ConfirmRequest | null
  history: ActionHistoryItem[]
  metrics: SixClockMetrics
  settings: ConstDiveSettings
  providers: ProviderStatus[]
}
