import { useState } from 'react'
import { HugeiconsIcon } from '@hugeicons/react'
import {
  ComputerIcon,
  Delete02Icon,
  EyeIcon,
  FlashIcon,
  Key01Icon,
  Layers01Icon,
  Shield01Icon,
} from '@hugeicons/core-free-icons'
import { GlassActionButton } from '@/components/liquid-glass/glass-action-button'
import { GlassBadge } from '@/components/liquid-glass/glass-badge'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassInput } from '@/components/liquid-glass/glass-input'
import { GlassSelect } from '@/components/liquid-glass/glass-select'
import { GlassTabs } from '@/components/liquid-glass/glass-tabs'
import { Switch } from '@/components/liquid-glass/controls/Switch'
import { toast } from '@/components/liquid-glass/glass-toast'
import { api } from '@/shared/ipc'
import type {
  ExecutionMode,
  NotchAnchor,
  NotchStyle,
  PointerTolerance,
  ProviderId,
  SessionSnapshot,
} from '@/shared/types'

interface SettingsDrawerProps {
  snapshot: SessionSnapshot
  onSnapshotChange: (snap: SessionSnapshot) => void
}

type DrawerTab = 'providers' | 'safety' | 'notch'

const PROVIDER_MODELS: Record<ProviderId, Array<{ value: string; label: string }>> = {
  gemini_live: [
    { value: 'gemini-2.5-flash-native-audio-preview-09-2025', label: 'Gemini 2.5 Flash Live' },
    { value: 'gemini-2.0-flash-live-001', label: 'Gemini 2.0 Flash Live' },
  ],
  openai_realtime: [
    { value: 'gpt-4o-realtime-preview', label: 'GPT-4o Realtime' },
    { value: 'gpt-4o-mini-realtime-preview', label: 'GPT-4o Mini Realtime' },
  ],
  openrouter: [
    { value: 'google/gemini-2.5-flash', label: 'Gemini 2.5 Flash (OR)' },
    { value: 'openai/gpt-4o', label: 'GPT-4o (OR)' },
    { value: 'anthropic/claude-sonnet-4', label: 'Claude Sonnet 4 (OR)' },
  ],
  chatgpt_codex: [
    { value: 'gpt-5-codex', label: 'ChatGPT Codex (OAuth)' },
    { value: 'gpt-5-mini', label: 'ChatGPT Fast (OAuth)' },
  ],
}

export function SettingsDrawer({ snapshot, onSnapshotChange }: SettingsDrawerProps) {
  const [tab, setTab] = useState<DrawerTab>('providers')
  const [apiKeyDraft, setApiKeyDraft] = useState('')
  const [inspectSummary, setInspectSummary] = useState<string | null>(null)

  const { settings, providers, metrics, history } = snapshot
  const activeProviderMeta =
    providers.find((p) => p.id === settings.activeProvider) ?? providers[0]

  const handleSelectProvider = async (next: string | null) => {
    if (!next) return
    const provider = next as ProviderId
    const updated = await api.updateSettings({ activeProvider: provider })
    onSnapshotChange(updated)
    setApiKeyDraft('')
  }

  const handleSelectModel = async (next: string | null) => {
    if (!next) return
    const updated = await api.updateSettings({
      models: { ...settings.models, [settings.activeProvider]: next },
    })
    onSnapshotChange(updated)
  }

  const handleSaveAndTest = async () => {
    if (activeProviderMeta.authKind === 'oauth_codex') {
      const res = await api.startCodexLogin()
      if (!res.ok) {
        toast.error('Codex OAuth failed', { description: res.message })
        throw new Error(res.message)
      }
      const fresh = await api.getSnapshot()
      onSnapshotChange(fresh)
      toast.success('ChatGPT Codex connected', { description: res.message })
      return
    }

    if (apiKeyDraft.trim().length > 0) {
      const saved = await api.saveProviderKey(settings.activeProvider, apiKeyDraft.trim())
      onSnapshotChange(saved)
      setApiKeyDraft('')
    }

    const res = await api.testProviderConnection(settings.activeProvider)
    if (!res.ok) {
      toast.error('Connection check failed', { description: res.message })
      throw new Error(res.message)
    }
    toast.success('Provider ready', { description: res.message })
  }

  const handleClearKey = async () => {
    const updated = await api.clearProviderKey(settings.activeProvider)
    onSnapshotChange(updated)
    toast.info('Credential removed from Windows Credential Manager')
  }

  const handleInspectWindow = async () => {
    try {
      const info = await api.inspectActiveWindow()
      setInspectSummary(`${info.title} (${info.elementCount} UIA nodes) — ${info.preview}`)
    } catch (err) {
      toast.error('UIA inspect failed', { description: String(err) })
    }
  }

  return (
    <div className="flex max-h-[430px] flex-col gap-3 border-t border-white/10 px-4 py-3 text-white">
      <div className="flex items-center justify-between gap-2">
        <GlassTabs<DrawerTab>
          aria-label="ConstDive Settings Sections"
          size="sm"
          value={tab}
          onValueChange={setTab}
          highlightClassName="bg-sky-500/80 text-white"
          options={[
            {
              value: 'providers',
              label: 'Providers',
              icon: <HugeiconsIcon icon={Key01Icon} />,
            },
            {
              value: 'safety',
              label: 'Modes & Safety',
              icon: <HugeiconsIcon icon={Shield01Icon} />,
            },
            {
              value: 'notch',
              label: 'Notch & Stats',
              icon: <HugeiconsIcon icon={Layers01Icon} />,
            },
          ]}
        />
        <GlassBadge>{activeProviderMeta?.configured ? 'Ready' : 'Setup'}</GlassBadge>
      </div>

      <div className="min-h-0 flex-1 overflow-y-auto pr-1">
        {tab === 'providers' ? (
          <div className="flex flex-col gap-3 pb-2">
            <div className="grid grid-cols-2 gap-3">
              <GlassSelect
                label="AI Provider (4 Supported)"
                className="w-full"
                value={settings.activeProvider}
                onValueChange={(v) => void handleSelectProvider(v)}
                options={providers.map((p) => ({
                  value: p.id,
                  label: `${p.label}${p.configured ? ' ✓' : ''}`,
                }))}
              />
              <GlassSelect
                label="Model"
                className="w-full"
                value={settings.models[settings.activeProvider] ?? activeProviderMeta?.defaultModel}
                onValueChange={(v) => void handleSelectModel(v)}
                options={PROVIDER_MODELS[settings.activeProvider]}
              />
            </div>

            <div className="rounded-2xl border border-white/10 bg-white/[0.04] p-3 text-xs text-white/75">
              <div className="font-semibold text-white">{activeProviderMeta?.label}</div>
              <p className="mt-0.5 leading-relaxed">{activeProviderMeta?.description}</p>
            </div>

            {activeProviderMeta?.authKind === 'api_key' ? (
              <div className="flex flex-col gap-2">
                <label className="text-xs font-medium text-white/80">
                  API Key (stored only in Windows Credential Manager)
                </label>
                <div className="flex items-center gap-2">
                  <GlassInput
                    size="md"
                    type="password"
                    material="tinted"
                    className="w-full bg-neutral-900/90 text-white"
                    value={apiKeyDraft}
                    onValueChange={(v) => setApiKeyDraft(v)}
                    placeholder={
                      activeProviderMeta.configured
                        ? `Saved (${activeProviderMeta.keyPrefixHint}••••) — paste to replace`
                        : `Paste key (${activeProviderMeta.keyPrefixHint}...)`
                    }
                  />
                  {activeProviderMeta.configured ? (
                    <GlassButton
                      size="md"
                      material="tinted"
                      aria-label="Remove saved credential"
                      icon={<HugeiconsIcon icon={Delete02Icon} />}
                      className="w-10 !px-0 bg-neutral-800 text-rose-300"
                      onClick={() => void handleClearKey()}
                    />
                  ) : null}
                </div>
              </div>
            ) : (
              <div className="rounded-2xl border border-emerald-400/20 bg-emerald-500/10 p-3 text-xs text-emerald-100">
                Uses your ChatGPT Plus/Pro subscription through local{' '}
                <code className="rounded bg-black/30 px-1 py-0.5">codex app-server --stdio</code>{' '}
                with read-only sandbox and shell tools disabled.
              </div>
            )}

            <div className="flex items-center justify-between gap-2 pt-1">
              <span className="text-[11px] text-white/55">
                Keys never touch disk JSON or git.
              </span>
              <GlassActionButton
                size="md"
                material="tinted"
                className="bg-sky-500 text-white"
                pendingLabel="Checking"
                successLabel="Connected"
                errorLabel="Retry"
                resetAfter={2400}
                onAction={handleSaveAndTest}
              >
                {activeProviderMeta?.authKind === 'oauth_codex'
                  ? 'Sign in with Codex'
                  : 'Save & Test'}
              </GlassActionButton>
            </div>
          </div>
        ) : null}

        {tab === 'safety' ? (
          <div className="flex flex-col gap-3 pb-2">
            <div className="flex items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <div>
                <div className="text-xs font-semibold text-white">Default Execution Mode</div>
                <div className="text-[11px] text-white/65">
                  Background uses UIA without stealing focus; Drive gives full mouse access.
                </div>
              </div>
              <GlassTabs<ExecutionMode>
                aria-label="Execution Mode"
                size="sm"
                value={settings.executionMode}
                highlightClassName={
                  settings.executionMode === 'drive'
                    ? 'bg-amber-500 text-neutral-950'
                    : 'bg-emerald-500 text-neutral-950'
                }
                onValueChange={(mode) => {
                  void api.setExecutionMode(mode).then(onSnapshotChange)
                }}
                options={[
                  { value: 'dry_run', label: 'Dry-run' },
                  { value: 'background', label: 'Background' },
                  { value: 'drive', label: 'Drive' },
                ]}
              />
            </div>

            <div className="flex items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <div>
                <div className="text-xs font-semibold text-white">Takeover Pointer Sensitivity</div>
                <div className="text-[11px] text-white/65">
                  Physical mouse threshold before pausing Drive mode.
                </div>
              </div>
              <GlassTabs<PointerTolerance>
                aria-label="Pointer Sensitivity"
                size="sm"
                value={settings.pointerTolerance}
                highlightClassName="bg-sky-500 text-white"
                onValueChange={(pointerTolerance) => {
                  void api.updateSettings({ pointerTolerance }).then(onSnapshotChange)
                }}
                options={[
                  { value: 'sensitive', label: '5 px' },
                  { value: 'standard', label: '10 px' },
                  { value: 'controller', label: 'Gamepad' },
                ]}
              />
            </div>

            <div className="grid grid-cols-1 gap-2.5 rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <Switch
                size="sm"
                checked={settings.companionCursor}
                onChange={(companionCursor) =>
                  void api.updateSettings({ companionCursor }).then(onSnapshotChange)
                }
                label="Show AI Companion Cursor (Background & Dry-run)"
                color="#10b981"
              />
              <Switch
                size="sm"
                checked={settings.bargeInEnabled}
                onChange={(bargeInEnabled) =>
                  void api.updateSettings({ bargeInEnabled }).then(onSnapshotChange)
                }
                label="Live Voice Barge-In (flush audio when you speak)"
                color="#0ea5e9"
              />
              <Switch
                size="sm"
                checked={settings.gamepadFilter}
                onChange={(gamepadFilter) =>
                  void api.updateSettings({ gamepadFilter }).then(onSnapshotChange)
                }
                label="Ignore Xbox / Gamepad VK codes during takeover watch"
                color="#6366f1"
              />
            </div>

            <div className="flex items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <div className="min-w-0 flex-1">
                <div className="text-xs font-semibold text-white">Windows UIA Probe</div>
                <div className="truncate text-[11px] text-white/65">
                  {inspectSummary ?? 'Verify CUIAutomation8 semantic tree on active app'}
                </div>
              </div>
              <GlassButton
                size="sm"
                material="tinted"
                icon={<HugeiconsIcon icon={EyeIcon} />}
                className="bg-neutral-800 text-white"
                onClick={() => void handleInspectWindow()}
              >
                Inspect UIA
              </GlassButton>
            </div>
          </div>
        ) : null}

        {tab === 'notch' ? (
          <div className="flex flex-col gap-3 pb-2">
            <div className="flex items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <div>
                <div className="text-xs font-semibold text-white">Notch Form Factor</div>
                <div className="text-[11px] text-white/65">
                  Switch live between Flush Top bezel & Floating Pill.
                </div>
              </div>
              <GlassTabs<NotchStyle>
                aria-label="Notch Style"
                size="sm"
                value={settings.notchStyle}
                highlightClassName="bg-sky-500 text-white"
                onValueChange={(style) => {
                  void api.setNotchStyle(style).then(onSnapshotChange)
                }}
                options={[
                  { value: 'flush_top', label: 'Flush Top' },
                  { value: 'floating_pill', label: 'Floating Pill' },
                ]}
              />
            </div>

            <div className="flex items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <div>
                <div className="text-xs font-semibold text-white">Top Screen Anchor</div>
                <div className="text-[11px] text-white/65">
                  Snap Notch to left, center, or right edge.
                </div>
              </div>
              <GlassTabs<NotchAnchor>
                aria-label="Notch Anchor"
                size="sm"
                value={settings.notchAnchor}
                highlightClassName="bg-indigo-500 text-white"
                onValueChange={(anchor) => {
                  void api.setNotchStyle(settings.notchStyle, anchor).then(onSnapshotChange)
                }}
                options={[
                  { value: 'left', label: 'Left' },
                  { value: 'center', label: 'Center' },
                  { value: 'right', label: 'Right' },
                ]}
              />
            </div>

            {/* Six-Clock Latency Telemetry */}
            <div className="rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold text-white">
                <HugeiconsIcon icon={FlashIcon} size={14} className="text-sky-400" />
                <span>Six-Clock Latency Telemetry</span>
              </div>
              <div className="grid grid-cols-3 gap-2 text-[11px]">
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
                    className="flex items-center justify-between rounded-xl bg-black/30 px-2.5 py-1.5"
                  >
                    <span className="text-white/60">{label}</span>
                    <span className="font-mono font-semibold text-sky-300">{val} ms</span>
                  </div>
                ))}
              </div>
            </div>

            {/* Recent Action History */}
            <div className="rounded-2xl border border-white/10 bg-white/[0.04] p-3">
              <div className="mb-2 flex items-center gap-1.5 text-xs font-semibold text-white">
                <HugeiconsIcon icon={ComputerIcon} size={14} className="text-emerald-400" />
                <span>Recent Actions ({history.length})</span>
              </div>
              {history.length === 0 ? (
                <div className="text-[11px] text-white/50">
                  No actions yet. Press Ctrl+Space or try &quot;scroll down&quot;.
                </div>
              ) : (
                <div className="flex flex-col gap-1.5">
                  {history.slice(0, 5).map((item) => (
                    <div
                      key={item.id}
                      className="flex items-center justify-between gap-2 rounded-xl bg-black/30 px-2.5 py-1.5 text-[11px]"
                    >
                      <span className="truncate text-white/90">{item.summary}</span>
                      <span
                        className={`shrink-0 font-mono ${
                          item.status === 'ok'
                            ? 'text-emerald-300'
                            : item.status === 'denied'
                              ? 'text-amber-300'
                              : 'text-rose-300'
                        }`}
                      >
                        {item.elapsedMs}ms
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-white/10 bg-white/[0.03] px-3 py-2 text-[11px] text-white/65">
              <span>Ctrl+Space: Summon</span>
              <span>Ctrl+D: Voice/Text</span>
              <span>Esc×2: Kill Switch</span>
            </div>
          </div>
        ) : null}
      </div>
    </div>
  )
}
