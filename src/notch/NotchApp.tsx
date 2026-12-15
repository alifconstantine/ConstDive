import { useCallback, useEffect, useRef, useState } from 'react'
import { HugeiconsIcon } from '@hugeicons/react'
import {
  ArrowUp02Icon,
  Cancel01Icon,
  Cursor01Icon,
  Mic01Icon,
  MicOff01Icon,
  Settings01Icon,
  SparklesIcon,
  StopIcon,
} from '@hugeicons/core-free-icons'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassButtonGroup, GlassButtonGroupItem } from '@/components/liquid-glass/glass-button-group'
import { GlassInput } from '@/components/liquid-glass/glass-input'
import { GlassTabs } from '@/components/liquid-glass/glass-tabs'
import { GlassToaster, toast } from '@/components/liquid-glass/glass-toast'
import { api, isTauriRuntime } from '@/shared/ipc'
import type { ExecutionMode, NotchViewState, SessionSnapshot } from '@/shared/types'
import { VoiceEngine } from './audio/voiceEngine'
import { ConfirmCard } from './components/ConfirmCard'
import { SettingsDrawer } from './components/SettingsDrawer'
import { VoiceWave } from './components/VoiceWave'

const FALLBACK_SNAPSHOT: SessionSnapshot = {
  viewState: 'docked',
  epoch: 1,
  voiceActive: false,
  liveConnected: false,
  micLevel: 0,
  partialTranscript: '',
  statusText: 'Ready',
  lastAnswer: null,
  activeStep: null,
  stepElapsedMs: 0,
  pendingConfirm: null,
  history: [],
  metrics: {
    observationMs: 0,
    transportMs: 0,
    inferenceMs: 0,
    dispatchMs: 0,
    appResponseMs: 0,
    feedbackMs: 0,
  },
  settings: {
    notchStyle: 'flush_top',
    notchAnchor: 'center',
    autoHideNotch: false,
    executionMode: 'background',
    activeProvider: 'gemini_live',
    models: {
      gemini_live: 'gemini-2.5-flash-native-audio-preview-09-2025',
      openai_realtime: 'gpt-4o-realtime-preview',
      openrouter: 'google/gemini-2.5-flash',
      chatgpt_codex: 'gpt-5-codex',
    },
    pointerTolerance: 'standard',
    companionCursor: true,
    bargeInEnabled: true,
    gamepadFilter: true,
    targetAppLockTitle: null,
  },
  providers: [
    {
      id: 'gemini_live',
      label: 'Gemini Live API',
      configured: false,
      model: 'gemini-2.5-flash-native-audio-preview-09-2025',
      defaultModel: 'gemini-2.5-flash-native-audio-preview-09-2025',
      authKind: 'api_key',
      keyPrefixHint: 'AIza',
      description: 'Google BidiGenerateContent real-time voice + continuous screen streaming.',
    },
    {
      id: 'openai_realtime',
      label: 'OpenAI Realtime API',
      configured: false,
      model: 'gpt-4o-realtime-preview',
      defaultModel: 'gpt-4o-realtime-preview',
      authKind: 'api_key',
      keyPrefixHint: 'sk-',
      description: 'OpenAI Realtime WebSocket with speculative screen prefetch & early tool dispatch.',
    },
    {
      id: 'openrouter',
      label: 'OpenRouter',
      configured: false,
      model: 'google/gemini-2.5-flash',
      defaultModel: 'google/gemini-2.5-flash',
      authKind: 'api_key',
      keyPrefixHint: 'sk-or-',
      description: 'Multi-model vision + tool calling through OpenRouter.',
    },
    {
      id: 'chatgpt_codex',
      label: 'ChatGPT Codex OAuth',
      configured: false,
      model: 'gpt-5-codex',
      defaultModel: 'gpt-5-codex',
      authKind: 'oauth_codex',
      keyPrefixHint: 'OAuth',
      description: 'Use your ChatGPT Plus/Pro subscription via local codex app-server.',
    },
  ],
}

const NOTCH_BOUNDS: Record<NotchViewState, { w: number; h: number; focus: boolean }> = {
  docked: { w: 224, h: 46, focus: false },
  listening: { w: 380, h: 66, focus: false },
  command: { w: 560, h: 128, focus: true },
  working: { w: 430, h: 64, focus: false },
  confirm: { w: 488, h: 186, focus: true },
  drawer: { w: 564, h: 556, focus: true },
}

export function NotchApp() {
  const [snapshot, setSnapshot] = useState<SessionSnapshot>(FALLBACK_SNAPSHOT)
  const [prompt, setPrompt] = useState('')
  const [micLevel, setMicLevel] = useState(0)
  const voiceRef = useRef<VoiceEngine | null>(null)
  const lastEscAtRef = useRef(0)

  if (!voiceRef.current) {
    voiceRef.current = new VoiceEngine()
  }

  // Subscribe to Rust session state, voice-out PCM, and toast events
  useEffect(() => {
    if (!isTauriRuntime()) return
    let mounted = true
    const unlisteners: Array<() => void> = []

    void api.getSnapshot().then((snap) => {
      if (mounted) setSnapshot(snap)
    })

    void api
      .onSnapshot((snap) => {
        if (mounted) setSnapshot(snap)
      })
      .then((u) => unlisteners.push(u))

    void api
      .onVoiceOut((payload) => {
        if (payload.flush) {
          voiceRef.current?.flushVoiceOut()
          return
        }
        if (payload.pcmBase64) {
          voiceRef.current?.enqueueVoiceOut(payload.pcmBase64, payload.sampleRate || 24000)
        }
      })
      .then((u) => unlisteners.push(u))

    void api
      .onToast((t) => {
        if (t.kind === 'error') toast.error(t.title, { description: t.description })
        else if (t.kind === 'warning') toast.warning(t.title, { description: t.description })
        else if (t.kind === 'success') toast.success(t.title, { description: t.description })
        else toast.info(t.title, { description: t.description })
      })
      .then((u) => unlisteners.push(u))

    return () => {
      mounted = false
      voiceRef.current?.stopMic()
      voiceRef.current?.flushVoiceOut()
      for (const u of unlisteners) u()
    }
  }, [])

  // Sync window size & focus with current viewState and Notch style
  useEffect(() => {
    const dim = NOTCH_BOUNDS[snapshot.viewState]
    const extraH = snapshot.settings.notchStyle === 'floating_pill' ? 18 : 6
    const answerBonus =
      snapshot.viewState === 'command' && snapshot.lastAnswer ? 58 : 0
    void api.resizeNotch(dim.w + 28, dim.h + extraH + answerBonus, dim.focus)
  }, [snapshot.viewState, snapshot.settings.notchStyle, snapshot.lastAnswer])

  // Start/stop browser WebAudio mic capture when voiceActive flips
  useEffect(() => {
    const engine = voiceRef.current
    if (!engine) return
    if (snapshot.voiceActive) {
      const sampleRate = snapshot.settings.activeProvider === 'gemini_live' ? 16000 : 24000
      void engine.startMic(sampleRate, setMicLevel).catch((err) => {
        toast.error('Microphone unavailable', { description: String(err) })
        void api.toggleVoice(false)
      })
    } else {
      engine.stopMic()
      setMicLevel(0)
    }
  }, [snapshot.voiceActive, snapshot.settings.activeProvider])

  // Keyboard shortcuts inside Notch window (Esc / Esc×2 kill switch, Ctrl+D toggle)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        const now = Date.now()
        if (now - lastEscAtRef.current < 1000) {
          void api.stopSession('double_escape')
          lastEscAtRef.current = 0
          return
        }
        lastEscAtRef.current = now
        if (snapshot.viewState === 'confirm' && snapshot.pendingConfirm) {
          void api.resolveConfirmation(snapshot.pendingConfirm.id, false)
        } else if (snapshot.viewState === 'working' || snapshot.voiceActive) {
          void api.stopSession('escape')
        } else {
          void api.setViewState('docked')
          void api.restorePreviousFocus()
        }
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'd') {
        e.preventDefault()
        void api.toggleVoice(!snapshot.voiceActive).then(setSnapshot)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [snapshot.viewState, snapshot.pendingConfirm, snapshot.voiceActive])

  const handleSubmit = useCallback(async () => {
    const text = prompt.trim()
    if (!text) return
    setPrompt('')
    await api.submitCommand(text)
  }, [prompt])

  const handleToggleModeQuick = useCallback(
    async (mode: ExecutionMode) => {
      const updated = await api.setExecutionMode(mode)
      setSnapshot(updated)
    },
    [],
  )

  const handleToggleVoice = useCallback(async () => {
    const updated = await api.toggleVoice(!snapshot.voiceActive)
    setSnapshot(updated)
  }, [snapshot.voiceActive])

  const isFlush = snapshot.settings.notchStyle === 'flush_top'
  const isDrive = snapshot.settings.executionMode === 'drive'
  const isDryRun = snapshot.settings.executionMode === 'dry_run'
  const dim = NOTCH_BOUNDS[snapshot.viewState]

  // Ambient aura gradient behind Liquid Glass controls so clear/tinted glass refracts vibrant color
  const ambientAura =
    snapshot.viewState === 'confirm'
      ? 'from-amber-500/28 via-rose-500/18 to-orange-500/22'
      : snapshot.voiceActive || snapshot.viewState === 'listening'
        ? 'from-sky-500/30 via-cyan-400/20 to-indigo-500/25'
        : isDrive
          ? 'from-amber-500/24 via-orange-500/14 to-sky-500/18'
          : 'from-emerald-500/22 via-sky-500/16 to-indigo-500/20'

  const modeAccentDot = isDrive
    ? 'bg-amber-400 shadow-[0_0_8px_rgba(251,191,36,0.85)]'
    : isDryRun
      ? 'bg-purple-400 shadow-[0_0_8px_rgba(192,132,252,0.85)]'
      : 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.85)]'

  return (
    <div
      className={`flex h-full w-full justify-center bg-transparent ${
        isFlush ? 'items-start pt-0' : 'items-start pt-2.5'
      }`}
    >
      <div className="relative flex items-start">
        {/* Concave MacBook-style outer ears when in Flush Top Notch mode */}
        {isFlush ? (
          <svg
            aria-hidden
            width="14"
            height="14"
            viewBox="0 0 14 14"
            className="shrink-0 text-[#090c14]"
          >
            <path d="M14 0H0C7.732 0 14 6.268 14 14V0Z" fill="currentColor" />
          </svg>
        ) : null}

        {/* Main Dynamic Notch Chassis */}
        <main
          style={{ width: `${dim.w}px` }}
          className={`constdive-notch-shell relative overflow-hidden bg-[#090c14]/95 text-white ${
            isFlush
              ? 'rounded-b-[26px] rounded-t-none border-x border-b border-white/12 shadow-[0_14px_40px_rgba(0,0,0,0.65)]'
              : 'rounded-[28px] border border-white/16 shadow-[0_16px_44px_rgba(0,0,0,0.62),inset_0_1px_0_rgba(255,255,255,0.16)]'
          }`}
        >
          {/* Ambient refraction backdrop for Liquid Glass */}
          <div
            aria-hidden
            className={`pointer-events-none absolute inset-0 bg-gradient-to-r ${ambientAura} opacity-90`}
          />

          <div className="relative z-10">
            {/* STATE 1: DOCKED MICRO-NOTCH */}
            {snapshot.viewState === 'docked' ? (
              <div
                role="button"
                tabIndex={0}
                onClick={() => void api.setViewState('command')}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') void api.setViewState('command')
                }}
                className="flex h-[36px] cursor-pointer items-center justify-between gap-2 px-3.5"
              >
                <div className="flex items-center gap-2">
                  <span className={`size-2 rounded-full ${modeAccentDot}`} />
                  <span className="text-xs font-semibold tracking-tight text-white/95">
                    ConstDive
                  </span>
                </div>
                <div className="flex items-center gap-1.5">
                  <span className="rounded-full bg-white/10 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-white/80">
                    {isDrive ? 'Drive' : isDryRun ? 'Dry' : 'BG'}
                  </span>
                  <span className="text-[10px] text-white/45">Ctrl+Space</span>
                </div>
              </div>
            ) : null}

            {/* STATE 2: LISTENING (LIVE VOICE) */}
            {snapshot.viewState === 'listening' ? (
              <div className="flex h-[56px] items-center justify-between gap-2 px-3.5">
                <div className="flex min-w-0 flex-1 items-center gap-2.5">
                  <VoiceWave level={micLevel} active={snapshot.voiceActive} />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-xs font-semibold text-sky-100">
                      {snapshot.partialTranscript || 'Listening… speak naturally'}
                    </div>
                    <div className="text-[10px] text-white/55">
                      {isDrive ? 'Drive Full Access' : 'Background UIA'} · Ctrl+D for text
                    </div>
                  </div>
                </div>
                <GlassButtonGroup
                  aria-label="Voice controls"
                  size="sm"
                  material="tinted"
                  className="bg-white/12 text-white"
                >
                  <GlassButtonGroupItem
                    aria-label="Switch to text command"
                    onClick={() => {
                      void api.toggleVoice(false)
                      void api.setViewState('command')
                    }}
                  >
                    <HugeiconsIcon icon={SparklesIcon} />
                  </GlassButtonGroupItem>
                  <GlassButtonGroupItem
                    aria-label="Stop listening"
                    onClick={() => void api.stopSession('voice_stop')}
                  >
                    <HugeiconsIcon icon={StopIcon} className="text-rose-300" />
                  </GlassButtonGroupItem>
                </GlassButtonGroup>
              </div>
            ) : null}

            {/* STATE 4: WORKING (STREAMING ACTIONS) */}
            {snapshot.viewState === 'working' ? (
              <div className="relative flex h-[54px] items-center justify-between gap-3 px-3.5">
                <div
                  aria-hidden
                  className="constdive-shimmer-bar pointer-events-none absolute inset-y-0 left-0 w-1/3 bg-gradient-to-r from-transparent via-sky-400/18 to-transparent"
                />
                <div className="flex min-w-0 flex-1 items-center gap-2.5">
                  <span className={`size-2.5 shrink-0 animate-pulse rounded-full ${modeAccentDot}`} />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-xs font-semibold text-white">
                      {snapshot.activeStep ?? snapshot.statusText}
                    </div>
                    <div className="text-[10px] text-white/55">
                      {isDrive ? 'Drive Mode — move mouse to take over' : 'Background UIA'} ·{' '}
                      {snapshot.stepElapsedMs}ms
                    </div>
                  </div>
                </div>
                <GlassButton
                  size="sm"
                  material="tinted"
                  icon={<HugeiconsIcon icon={StopIcon} />}
                  className="bg-rose-500 text-white"
                  onClick={() => void api.stopSession('user_stop')}
                >
                  Stop
                </GlassButton>
              </div>
            ) : null}

            {/* STATE 5: CONFIRMATION GUARDRAIL */}
            {snapshot.viewState === 'confirm' && snapshot.pendingConfirm ? (
              <ConfirmCard
                request={snapshot.pendingConfirm}
                onResolve={async (id, approved) => {
                  await api.resolveConfirmation(id, approved)
                }}
              />
            ) : null}

            {/* STATE 3 & 6: COMMAND INPUT + OPTIONAL DRAWER */}
            {snapshot.viewState === 'command' || snapshot.viewState === 'drawer' ? (
              <div className="flex flex-col">
                <div className="flex flex-col gap-2.5 px-3.5 py-3">
                  {/* Top Row: Input + Action Group (40px row height) */}
                  <div className="flex items-center gap-2">
                    <form
                      className="min-w-0 flex-1"
                      onSubmit={(e) => {
                        e.preventDefault()
                        void handleSubmit()
                      }}
                    >
                      <GlassInput
                        size="md"
                        autoFocus
                        material="tinted"
                        className="w-full bg-neutral-900/85 text-white"
                        value={prompt}
                        onValueChange={(v) => setPrompt(v)}
                        placeholder="Ask ConstDive or say a command (e.g. 'scroll down', 'open notepad')…"
                      />
                    </form>

                    <GlassButton
                      size="md"
                      material="tinted"
                      aria-label="Send command"
                      disabled={!prompt.trim()}
                      icon={<HugeiconsIcon icon={ArrowUp02Icon} />}
                      className="w-10 !px-0 bg-sky-500 text-white"
                      onClick={() => void handleSubmit()}
                    />

                    <GlassButtonGroup
                      aria-label="Notch tools"
                      size="md"
                      material="tinted"
                      className="bg-white/12 text-white"
                    >
                      <GlassButtonGroupItem
                        aria-label={snapshot.voiceActive ? 'Mute voice' : 'Start voice'}
                        onClick={() => void handleToggleVoice()}
                      >
                        <HugeiconsIcon
                          icon={snapshot.voiceActive ? MicOff01Icon : Mic01Icon}
                          className={snapshot.voiceActive ? 'text-sky-300' : ''}
                        />
                      </GlassButtonGroupItem>
                      <GlassButtonGroupItem
                        aria-label="Toggle settings drawer"
                        onClick={() =>
                          void api.setViewState(
                            snapshot.viewState === 'drawer' ? 'command' : 'drawer',
                          )
                        }
                      >
                        <HugeiconsIcon icon={Settings01Icon} />
                      </GlassButtonGroupItem>
                      <GlassButtonGroupItem
                        aria-label="Minimize to docked notch"
                        onClick={() => {
                          void api.setViewState('docked')
                          void api.restorePreviousFocus()
                        }}
                      >
                        <HugeiconsIcon icon={Cancel01Icon} />
                      </GlassButtonGroupItem>
                    </GlassButtonGroup>
                  </div>

                  {/* Second Row: Fast Execution Mode Switch (Background default <-> Drive Full Access) + Notch Style */}
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <GlassTabs<ExecutionMode>
                        aria-label="Quick execution mode toggle"
                        size="sm"
                        value={snapshot.settings.executionMode}
                        highlightClassName={
                          isDrive
                            ? 'bg-amber-500 text-neutral-950'
                            : isDryRun
                              ? 'bg-purple-500 text-white'
                              : 'bg-emerald-500 text-neutral-950'
                        }
                        onValueChange={(m) => void handleToggleModeQuick(m)}
                        options={[
                          { value: 'dry_run', label: 'Dry-run' },
                          { value: 'background', label: 'Background' },
                          {
                            value: 'drive',
                            label: 'Drive',
                            icon: <HugeiconsIcon icon={Cursor01Icon} />,
                          },
                        ]}
                      />
                    </div>

                    <div className="flex items-center gap-2 text-[11px] text-white/65">
                      <button
                        type="button"
                        onClick={() =>
                          void api
                            .setNotchStyle(isFlush ? 'floating_pill' : 'flush_top')
                            .then(setSnapshot)
                        }
                        className="cursor-pointer rounded-full border border-white/12 bg-white/[0.06] px-2.5 py-1 text-[11px] font-medium text-white/85 transition hover:bg-white/14"
                      >
                        {isFlush ? 'Flush Top' : 'Floating Pill'}
                      </button>
                      <span className="truncate max-w-[120px] text-white/55">
                        {
                          snapshot.providers.find((p) => p.id === snapshot.settings.activeProvider)
                            ?.label
                        }
                      </span>
                    </div>
                  </div>

                  {snapshot.lastAnswer && snapshot.viewState === 'command' ? (
                    <div className="rounded-2xl border border-white/10 bg-white/[0.06] px-3 py-2 text-xs text-white/90">
                      {snapshot.lastAnswer}
                    </div>
                  ) : null}
                </div>

                {snapshot.viewState === 'drawer' ? (
                  <SettingsDrawer snapshot={snapshot} onSnapshotChange={setSnapshot} />
                ) : null}
              </div>
            ) : null}
          </div>
        </main>

        {/* Right concave outer ear when Flush Top Notch */}
        {isFlush ? (
          <svg
            aria-hidden
            width="14"
            height="14"
            viewBox="0 0 14 14"
            className="shrink-0 text-[#090c14]"
          >
            <path d="M0 0H14C6.268 0 0 6.268 0 14V0Z" fill="currentColor" />
          </svg>
        ) : null}
      </div>

      <GlassToaster side="bottom" align="center" />
    </div>
  )
}
