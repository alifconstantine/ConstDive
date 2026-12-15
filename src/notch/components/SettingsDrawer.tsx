import { useState } from 'react'
import {
  Activity,
  Check,
  Eye,
  KeyRound,
  Loader2,
  Monitor,
  Trash2,
} from 'lucide-react'
import { ScrollArea } from '@/components/ui/scroll-area'
import { api } from '@/shared/ipc'
import type {
  ExecutionMode,
  NotchAnchor,
  NotchStyle,
  PointerTolerance,
  ProviderId,
  SessionSnapshot,
} from '@/shared/types'

export type NotchTabId = 'command' | 'safety' | 'providers' | 'notch'

interface SettingsPanelProps {
  activeTab: Exclude<NotchTabId, 'command'>
  snapshot: SessionSnapshot
  onSnapshotChange: (snap: SessionSnapshot) => void
  onNotify: (kind: 'info' | 'success' | 'warning' | 'error', message: string) => void
}

/** Verified 2026 production model IDs across all 4 scope-locked providers */
export const PROVIDER_MODELS: Record<ProviderId, Array<{ value: string; label: string }>> = {
  gemini_live: [
    { value: 'gemini-4-live', label: 'Gemini 4 Live (Recommended)' },
    { value: 'gemini-3.8-live', label: 'Gemini 3.8 Live (Low-Latency)' },
    { value: 'gemini-live-2.5-flash-native-audio', label: 'Gemini 2.5 Flash Native Audio' },
  ],
  openai_realtime: [
    { value: 'gpt-realtime-2.1', label: 'GPT Realtime 2.1 (Recommended)' },
    { value: 'gpt-realtime-2.1-mini', label: 'GPT Realtime 2.1 Mini (Fast)' },
    { value: 'gpt-realtime', label: 'GPT Realtime (Latest Alias)' },
  ],
  openrouter: [
    { value: 'google/gemini-4-neon', label: 'Google Gemini 4 Neon' },
    { value: 'google/gemini-4-hydrogen', label: 'Google Gemini 4 Hydrogen' },
    { value: 'google/gemini-3.5-flash', label: 'Google Gemini 3.5 Flash' },
    { value: 'openai/gpt-6.1-terra', label: 'OpenAI GPT 6.1 Terra' },
    { value: 'anthropic/claude-3.7-sonnet', label: 'Anthropic Claude 3.7 Sonnet' },
  ],
  chatgpt_codex: [
    { value: 'gpt-6.3-astra', label: 'GPT 6.3 Astra (Default Codex)' },
    { value: 'gpt-6.2-sol', label: 'GPT 6.2 Sol (Flagship)' },
    { value: 'gpt-6-luna', label: 'GPT 6 Luna (Fast)' },
    { value: 'gpt-5.6-terra', label: 'GPT 5.6 Terra (Balanced)' },
    { value: 'gpt-5-codex', label: 'GPT 5 Codex' },
  ],
}

interface ToggleRowProps {
  label: string
  hint: string
  checked: boolean
  onToggle: (next: boolean) => void
}

function ToggleRow({ label, hint, checked, onToggle }: ToggleRowProps) {
  return (
    <button
      type="button"
      onClick={() => onToggle(!checked)}
      className="flex w-full cursor-pointer items-center justify-between gap-3 rounded-[12px] bg-[#222222] px-3 py-2.5 text-left transition-colors hover:bg-[#2b2b2b]"
    >
      <div className="min-w-0">
        <div className="text-[13px] font-medium text-white">{label}</div>
        <div className="text-[11px] text-[#969696]">{hint}</div>
      </div>
      <span
        aria-hidden
        className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors ${
          checked ? 'bg-[#0066ff]' : 'bg-[#383838]'
        }`}
      >
        <span
          className={`inline-block size-3.5 rounded-full bg-white transition-transform ${
            checked ? 'translate-x-[18px]' : 'translate-x-[3px]'
          }`}
        />
      </span>
    </button>
  )
}

export function SettingsPanel({
  activeTab,
  snapshot,
  onSnapshotChange,
  onNotify,
}: SettingsPanelProps) {
  const [apiKeyDraft, setApiKeyDraft] = useState('')
  const [saving, setSaving] = useState(false)
  const [testing, setTesting] = useState(false)
  const [providerFeedback, setProviderFeedback] = useState<{
    kind: 'success' | 'error' | 'info'
    text: string
  } | null>(null)
  const [inspectSummary, setInspectSummary] = useState<string | null>(null)

  const { settings, providers, metrics, history } = snapshot
  const activeProviderMeta =
    providers.find((p) => p.id === settings.activeProvider) ?? providers[0]

  const handleSelectProvider = async (provider: ProviderId) => {
    try {
      const updated = await api.updateSettings({ activeProvider: provider })
      onSnapshotChange(updated)
      setApiKeyDraft('')
      setProviderFeedback(null)
    } catch (err) {
      setProviderFeedback({ kind: 'error', text: String(err) })
    }
  }

  const handleSelectModel = async (model: string) => {
    try {
      const updated = await api.updateSettings({
        models: { ...settings.models, [settings.activeProvider]: model },
      })
      onSnapshotChange(updated)
      setProviderFeedback({ kind: 'info', text: `Model saved: ${model}` })
    } catch (err) {
      setProviderFeedback({ kind: 'error', text: String(err) })
    }
  }

  const handleSaveKey = async () => {
    const trimmed = apiKeyDraft.trim()
    if (!trimmed) {
      setProviderFeedback({
        kind: 'error',
        text: activeProviderMeta?.configured
          ? 'Paste a new key to replace the saved key, or click Test.'
          : `Paste your ${activeProviderMeta?.label} key first (${activeProviderMeta?.keyPrefixHint}...).`,
      })
      return
    }
    setSaving(true)
    setProviderFeedback(null)
    try {
      const saved = await api.saveProviderKey(settings.activeProvider, trimmed)
      onSnapshotChange(saved)
      setApiKeyDraft('')
      const msg = `Saved ${activeProviderMeta?.label} key to Windows Credential Manager.`
      setProviderFeedback({ kind: 'success', text: msg })
      onNotify('success', msg)
    } catch (err) {
      const msg = String(err)
      setProviderFeedback({ kind: 'error', text: msg })
      onNotify('error', msg)
    } finally {
      setSaving(false)
    }
  }

  const handleTestConnection = async () => {
    setTesting(true)
    setProviderFeedback(null)
    try {
      if (activeProviderMeta.authKind === 'oauth_codex') {
        const res = await api.startCodexLogin()
        setProviderFeedback({ kind: res.ok ? 'success' : 'error', text: res.message })
        onNotify(res.ok ? 'success' : 'error', res.message)
        const fresh = await api.getSnapshot()
        onSnapshotChange(fresh)
        return
      }

      // If user typed a key and clicked Test directly, save it first automatically
      if (apiKeyDraft.trim().length > 0) {
        const saved = await api.saveProviderKey(settings.activeProvider, apiKeyDraft.trim())
        onSnapshotChange(saved)
        setApiKeyDraft('')
      }

      const res = await api.testProviderConnection(settings.activeProvider)
      setProviderFeedback({ kind: res.ok ? 'success' : 'error', text: res.message })
      onNotify(res.ok ? 'success' : 'error', res.message)
    } catch (err) {
      const msg = String(err)
      setProviderFeedback({ kind: 'error', text: msg })
      onNotify('error', msg)
    } finally {
      setTesting(false)
    }
  }

  const handleClearKey = async () => {
    try {
      const updated = await api.clearProviderKey(settings.activeProvider)
      onSnapshotChange(updated)
      setProviderFeedback({ kind: 'info', text: 'Key removed from Windows Credential Manager.' })
      onNotify('info', 'Credential cleared')
    } catch (err) {
      setProviderFeedback({ kind: 'error', text: String(err) })
    }
  }

  const handleInspectWindow = async () => {
    try {
      const info = await api.inspectActiveWindow()
      setInspectSummary(`${info.title} (${info.elementCount} UIA nodes) · ${info.preview}`)
    } catch (err) {
      onNotify('error', String(err))
    }
  }

  return (
    <ScrollArea className="h-[358px] w-full outline-none ring-0">
      <div className="flex flex-col gap-2.5 pr-3 pb-1 font-sans">
        {/* TAB: PROVIDERS */}
        {activeTab === 'providers' ? (
          <>
            <div className="grid grid-cols-2 gap-2">
              {providers.map((p) => {
                const selected = p.id === settings.activeProvider
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => void handleSelectProvider(p.id)}
                    className={`flex cursor-pointer items-center justify-between gap-2 rounded-[12px] border px-3 py-2 text-left transition-colors ${
                      selected
                        ? 'border-[#383838] bg-[#2b2b2b] text-white'
                        : 'border-[#2e2e2e] bg-[#1b1b1b] text-[#d4d4d4] hover:bg-[#252528] hover:text-white'
                    }`}
                  >
                    <div className="min-w-0">
                      <div className="truncate text-[12px] font-medium text-white">{p.label}</div>
                      <div className="truncate text-[11px] text-[#969696]">
                        {settings.models[p.id] ?? p.defaultModel}
                      </div>
                    </div>
                    <span
                      className={`size-2 shrink-0 rounded-full ${
                        p.configured ? 'bg-[#86efac]' : 'bg-[#5d5d5d]'
                      }`}
                    />
                  </button>
                )
              })}
            </div>

            <div className="flex flex-col gap-2 rounded-[12px] bg-[#222222] p-3">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[12px] font-medium text-white">Active Model</span>
                <span className="text-[11px] text-[#969696]">
                  {activeProviderMeta?.configured ? 'Configured' : 'Needs credentials'}
                </span>
              </div>
              <select
                aria-label="Select AI Model"
                value={
                  settings.models[settings.activeProvider] ?? activeProviderMeta?.defaultModel
                }
                onChange={(e) => void handleSelectModel(e.target.value)}
                className="h-9 w-full cursor-pointer rounded-[12px] border border-[#2e2e2e] bg-[#2b2b2b] px-3 text-[13px] font-medium text-white outline-none transition-colors hover:bg-[#383838]"
              >
                {PROVIDER_MODELS[settings.activeProvider].map((m) => (
                  <option key={m.value} value={m.value} className="bg-[#161616] text-white">
                    {m.label} ({m.value})
                  </option>
                ))}
              </select>
              <p className="text-[11px] leading-relaxed text-[#969696]">
                {activeProviderMeta?.description}
              </p>
            </div>

            {activeProviderMeta?.authKind === 'api_key' ? (
              <form
                onSubmit={(e) => {
                  e.preventDefault()
                  void handleSaveKey()
                }}
                className="flex flex-col gap-2 rounded-[12px] bg-[#222222] p-3"
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-[12px] font-medium text-white">
                    <KeyRound className="size-3.5 text-[#d4d4d4]" />
                    <span>Windows Credential Manager Key</span>
                  </div>
                  <span
                    className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${
                      activeProviderMeta.configured
                        ? 'border-[#2b3d30] bg-[#1d2820] text-[#86efac]'
                        : 'border-[#2e2e2e] bg-[#1b1b1b] text-[#969696]'
                    }`}
                  >
                    {activeProviderMeta.configured ? 'Saved' : 'Not saved'}
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    type="password"
                    value={apiKeyDraft}
                    onChange={(e) => {
                      setApiKeyDraft(e.target.value)
                      if (providerFeedback) setProviderFeedback(null)
                    }}
                    placeholder={
                      activeProviderMeta.configured
                        ? `Saved (${activeProviderMeta.keyPrefixHint}••••) — paste to replace`
                        : `Paste ${activeProviderMeta.keyPrefixHint}... key`
                    }
                    className="h-9 min-w-0 flex-1 rounded-[12px] bg-[#2b2b2b] px-3 text-[13px] text-white placeholder-[#5d5d5d] outline-none transition-colors focus:bg-[#383838]"
                  />
                  {activeProviderMeta.configured ? (
                    <button
                      type="button"
                      title="Remove saved key"
                      aria-label="Remove saved key"
                      onClick={() => void handleClearKey()}
                      className="inline-flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-[12px] border border-[#47282f] bg-[#2e1c20] text-[#fda4af] transition-colors hover:bg-[#3d2329]"
                    >
                      <Trash2 className="size-4" />
                    </button>
                  ) : null}
                  <button
                    type="submit"
                    disabled={saving || testing}
                    className="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-[12px] bg-[#0066ff] px-3.5 text-[12px] font-medium text-white transition-colors hover:bg-[#1a75ff] disabled:opacity-50"
                  >
                    {saving ? (
                      <Loader2 className="size-3.5 animate-spin" />
                    ) : (
                      <Check className="size-3.5" />
                    )}
                    <span>{saving ? 'Saving' : 'Save'}</span>
                  </button>
                  <button
                    type="button"
                    disabled={saving || testing}
                    onClick={() => void handleTestConnection()}
                    className="inline-flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-[12px] border border-[#2e2e2e] bg-[#1b1b1b] px-3 text-[12px] font-medium text-[#d4d4d4] transition-colors hover:bg-[#252528] hover:text-white disabled:opacity-50"
                  >
                    {testing ? <Loader2 className="size-3.5 animate-spin" /> : null}
                    <span>{testing ? 'Testing' : 'Test'}</span>
                  </button>
                </div>
              </form>
            ) : (
              <div className="flex items-center justify-between gap-3 rounded-[12px] border border-[#2b3d30] bg-[#1d2820] p-3">
                <div className="min-w-0">
                  <div className="text-[12px] font-medium text-[#86efac]">
                    ChatGPT Codex OAuth (Read-Only Sandbox)
                  </div>
                  <div className="mt-0.5 text-[11px] text-[#d4d4d4]">
                    Runs local codex app-server with shell tools disabled and API keys stripped.
                  </div>
                </div>
                <button
                  type="button"
                  disabled={testing}
                  onClick={() => void handleTestConnection()}
                  className="inline-flex h-8 shrink-0 cursor-pointer items-center gap-1.5 rounded-[12px] bg-[#0066ff] px-3 text-[12px] font-medium text-white transition-colors hover:bg-[#1a75ff] disabled:opacity-50"
                >
                  {testing ? <Loader2 className="size-3.5 animate-spin" /> : null}
                  <span>Sign in</span>
                </button>
              </div>
            )}

            {providerFeedback ? (
              <div
                role="status"
                className={`rounded-[12px] border px-3 py-2 text-[12px] font-medium ${
                  providerFeedback.kind === 'success'
                    ? 'border-[#2b3d30] bg-[#1d2820] text-[#86efac]'
                    : providerFeedback.kind === 'error'
                      ? 'border-[#47282f] bg-[#2e1c20] text-[#fda4af]'
                      : 'border-[#22334f] bg-[#172133] text-[#60a5fa]'
                }`}
              >
                {providerFeedback.text}
              </div>
            ) : null}
          </>
        ) : null}

        {/* TAB: MODES & SAFETY */}
        {activeTab === 'safety' ? (
          <>
            <div className="flex items-center justify-between gap-3 rounded-[12px] bg-[#222222] p-3">
              <div>
                <div className="text-[13px] font-medium text-white">Default Execution Mode</div>
                <div className="text-[11px] text-[#969696]">
                  Background uses UIA without stealing focus; Drive gives full mouse access.
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-1 rounded-[12px] bg-[#161616] p-1">
                {(['dry_run', 'background', 'drive'] as ExecutionMode[]).map((m) => {
                  const active = settings.executionMode === m
                  const activeStyle =
                    m === 'drive'
                      ? 'bg-[#2b291d] text-[#fde047]'
                      : m === 'dry_run'
                        ? 'bg-[#28202d] text-[#c084fc]'
                        : 'bg-[#1d2820] text-[#86efac]'
                  return (
                    <button
                      key={m}
                      type="button"
                      onClick={() => void api.setExecutionMode(m).then(onSnapshotChange)}
                      className={`h-7 cursor-pointer rounded-[8px] px-2.5 text-[12px] font-medium transition-colors ${
                        active ? activeStyle : 'text-[#969696] hover:text-white'
                      }`}
                    >
                      {m === 'dry_run' ? 'Dry-run' : m === 'background' ? 'Background' : 'Drive'}
                    </button>
                  )
                })}
              </div>
            </div>

            <div className="flex items-center justify-between gap-3 rounded-[12px] bg-[#222222] p-3">
              <div>
                <div className="text-[13px] font-medium text-white">Takeover Sensitivity</div>
                <div className="text-[11px] text-[#969696]">
                  Physical mouse threshold before Drive mode pauses for you.
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-1 rounded-[12px] bg-[#161616] p-1">
                {(
                  [
                    ['sensitive', '5 px'],
                    ['standard', '10 px'],
                    ['controller', 'Gamepad'],
                  ] as Array<[PointerTolerance, string]>
                ).map(([tol, label]) => (
                  <button
                    key={tol}
                    type="button"
                    onClick={() =>
                      void api.updateSettings({ pointerTolerance: tol }).then(onSnapshotChange)
                    }
                    className={`h-7 cursor-pointer rounded-[8px] px-2.5 text-[12px] font-medium transition-colors ${
                      settings.pointerTolerance === tol
                        ? 'bg-[#2b2b2b] text-white'
                        : 'text-[#969696] hover:text-white'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>

            <ToggleRow
              label="Companion Cursor"
              hint="Show animated AI cursor in Background & Dry-run modes (hidden in Drive)"
              checked={settings.companionCursor}
              onToggle={(companionCursor) =>
                void api.updateSettings({ companionCursor }).then(onSnapshotChange)
              }
            />
            <ToggleRow
              label="Live Voice Barge-In"
              hint="Flush agent voice playback instantly when you interrupt"
              checked={settings.bargeInEnabled}
              onToggle={(bargeInEnabled) =>
                void api.updateSettings({ bargeInEnabled }).then(onSnapshotChange)
              }
            />
            <ToggleRow
              label="Ignore Gamepad Virtual Keys"
              hint="Filter Xbox / controller VK codes during takeover monitoring"
              checked={settings.gamepadFilter}
              onToggle={(gamepadFilter) =>
                void api.updateSettings({ gamepadFilter }).then(onSnapshotChange)
              }
            />

            <div className="flex items-center justify-between gap-2 rounded-[12px] bg-[#222222] p-3">
              <div className="min-w-0 flex-1">
                <div className="text-[12px] font-medium text-white">Windows UIA Probe</div>
                <div className="truncate text-[11px] text-[#969696]">
                  {inspectSummary ?? 'Verify CUIAutomation8 semantic tree on active window'}
                </div>
              </div>
              <button
                type="button"
                onClick={() => void handleInspectWindow()}
                className="inline-flex h-8 shrink-0 cursor-pointer items-center gap-1.5 rounded-[12px] border border-[#2e2e2e] bg-[#1b1b1b] px-3 text-[12px] font-medium text-[#d4d4d4] transition-colors hover:bg-[#252528] hover:text-white"
              >
                <Eye className="size-3.5" />
                <span>Inspect</span>
              </button>
            </div>
          </>
        ) : null}

        {/* TAB: NOTCH LAYOUT & TELEMETRY */}
        {activeTab === 'notch' ? (
          <>
            <div className="grid grid-cols-2 gap-2">
              <div className="flex flex-col gap-2 rounded-[12px] bg-[#222222] p-3">
                <div className="text-[12px] font-medium text-white">Notch Silhouette</div>
                <div className="flex items-center gap-1 rounded-[10px] bg-[#161616] p-1">
                  {(
                    [
                      ['flush_top', 'Flush Top'],
                      ['floating_pill', 'Floating Pill'],
                    ] as Array<[NotchStyle, string]>
                  ).map(([style, label]) => (
                    <button
                      key={style}
                      type="button"
                      onClick={() => void api.setNotchStyle(style).then(onSnapshotChange)}
                      className={`h-7 flex-1 cursor-pointer rounded-[8px] text-[12px] font-medium transition-colors ${
                        settings.notchStyle === style
                          ? 'bg-[#2b2b2b] text-white'
                          : 'text-[#969696] hover:text-white'
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex flex-col gap-2 rounded-[12px] bg-[#222222] p-3">
                <div className="text-[12px] font-medium text-white">Top Screen Anchor</div>
                <div className="flex items-center gap-1 rounded-[10px] bg-[#161616] p-1">
                  {(
                    [
                      ['left', 'Left'],
                      ['center', 'Center'],
                      ['right', 'Right'],
                    ] as Array<[NotchAnchor, string]>
                  ).map(([anchor, label]) => (
                    <button
                      key={anchor}
                      type="button"
                      onClick={() =>
                        void api
                          .setNotchStyle(settings.notchStyle, anchor)
                          .then(onSnapshotChange)
                      }
                      className={`h-7 flex-1 cursor-pointer rounded-[8px] text-[12px] font-medium transition-colors ${
                        settings.notchAnchor === anchor
                          ? 'bg-[#2b2b2b] text-white'
                          : 'text-[#969696] hover:text-white'
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {/* Six-Clock Latency Telemetry (pure font-sans tabular-nums — no font-mono!) */}
            <div className="rounded-[12px] bg-[#222222] p-3">
              <div className="mb-2 flex items-center gap-1.5 text-[12px] font-medium text-white">
                <Activity className="size-3.5 text-[#60a5fa]" />
                <span>Six-Clock Latency</span>
              </div>
              <div className="grid grid-cols-3 gap-1.5 text-[11px]">
                {[
                  ['Obs', metrics.observationMs],
                  ['Net', metrics.transportMs],
                  ['Infer', metrics.inferenceMs],
                  ['Dispatch', metrics.dispatchMs],
                  ['App', metrics.appResponseMs],
                  ['Feedback', metrics.feedbackMs],
                ].map(([label, val]) => (
                  <div
                    key={String(label)}
                    className="flex items-center justify-between rounded-[8px] bg-[#1b1b1b] px-2.5 py-1.5"
                  >
                    <span className="text-[#969696]">{label}</span>
                    <span className="font-medium tabular-nums text-white">{val} ms</span>
                  </div>
                ))}
              </div>
            </div>

            {/* Recent Action History */}
            <div className="rounded-[12px] bg-[#222222] p-3">
              <div className="mb-2 flex items-center gap-1.5 text-[12px] font-medium text-white">
                <Monitor className="size-3.5 text-[#86efac]" />
                <span>Recent Actions ({history.length})</span>
              </div>
              {history.length === 0 ? (
                <div className="text-[12px] text-[#969696]">
                  No actions yet. Press Ctrl+Space or type &quot;scroll down&quot;.
                </div>
              ) : (
                <div className="flex flex-col gap-1.5">
                  {history.slice(0, 6).map((item) => (
                    <div
                      key={item.id}
                      className="flex items-center justify-between gap-2 rounded-[8px] bg-[#1b1b1b] px-2.5 py-1.5 text-[12px]"
                    >
                      <span className="truncate text-white">{item.summary}</span>
                      <span
                        className={`shrink-0 text-[11px] font-medium tabular-nums ${
                          item.status === 'ok'
                            ? 'text-[#86efac]'
                            : item.status === 'denied'
                              ? 'text-[#fde047]'
                              : 'text-[#fda4af]'
                        }`}
                      >
                        {item.elapsedMs} ms
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="flex items-center justify-between rounded-[12px] bg-[#1b1b1b] px-3 py-2 text-[11px] text-[#969696]">
              <span>Ctrl+Space · Summon</span>
              <span>Ctrl+D · Voice / Text</span>
              <span>Esc×2 · Kill Switch</span>
            </div>
          </>
        ) : null}
      </div>
    </ScrollArea>
  )
}
