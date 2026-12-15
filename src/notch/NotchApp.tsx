import { useCallback, useEffect, useRef, useState } from 'react'
import {
  ArrowUp,
  ChevronUp,
  KeyRound,
  Layers,
  Mic,
  MicOff,
  MousePointer,
  PanelTop,
  Shield,
  Sparkles,
  Square,
  X,
} from 'lucide-react'
import { ScrollArea } from '@/components/ui/scroll-area'
import { api, isTauriRuntime } from '@/shared/ipc'
import type { ExecutionMode, NotchViewState, SessionSnapshot } from '@/shared/types'
import { VoiceEngine } from './audio/voiceEngine'
import { ConfirmCard } from './components/ConfirmCard'
import { SettingsPanel, type NotchTabId } from './components/SettingsDrawer'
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
      gemini_live: 'gemini-4-live',
      openai_realtime: 'gpt-realtime-2.1',
      openrouter: 'google/gemini-4-neon',
      chatgpt_codex: 'gpt-6.3-astra',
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
      model: 'gemini-4-live',
      defaultModel: 'gemini-4-live',
      authKind: 'api_key',
      keyPrefixHint: 'AIza',
      description:
        'Google BidiGenerateContent real-time voice + continuous screen streaming (REST fallback: gemini-4-neon).',
    },
    {
      id: 'openai_realtime',
      label: 'OpenAI Realtime API',
      configured: false,
      model: 'gpt-realtime-2.1',
      defaultModel: 'gpt-realtime-2.1',
      authKind: 'api_key',
      keyPrefixHint: 'sk-',
      description:
        'OpenAI Realtime WebSocket (24 kHz PCM) with server VAD & early tool dispatch (REST fallback: gpt-5.6-terra).',
    },
    {
      id: 'openrouter',
      label: 'OpenRouter',
      configured: false,
      model: 'google/gemini-4-neon',
      defaultModel: 'google/gemini-4-neon',
      authKind: 'api_key',
      keyPrefixHint: 'sk-or-',
      description: 'Multi-model vision + desktop tool calling through OpenRouter.',
    },
    {
      id: 'chatgpt_codex',
      label: 'ChatGPT Codex OAuth',
      configured: false,
      model: 'gpt-6.3-astra',
      defaultModel: 'gpt-6.3-astra',
      authKind: 'oauth_codex',
      keyPrefixHint: 'OAuth',
      description: 'Use your ChatGPT Plus/Pro subscription via local codex app-server.',
    },
  ],
}

interface SideBubble {
  kind: 'info' | 'success' | 'warning' | 'error'
  text: string
}

const NOTCH_DIMS: Record<NotchViewState, { w: number; h: number; focus: boolean }> = {
  docked: { w: 222, h: 36, focus: false },
  listening: { w: 368, h: 52, focus: false },
  command: { w: 528, h: 176, focus: true },
  working: { w: 400, h: 52, focus: false },
  confirm: { w: 468, h: 164, focus: true },
  drawer: { w: 528, h: 432, focus: true },
}

export function NotchApp() {
  const [snapshot, setSnapshot] = useState<SessionSnapshot>(FALLBACK_SNAPSHOT)
  const [activeTab, setActiveTab] = useState<NotchTabId>('command')
  const activeTabRef = useRef<NotchTabId>('command')
  const [prompt, setPrompt] = useState('')
  const [micLevel, setMicLevel] = useState(0)
  const [dockHovered, setDockHovered] = useState(false)
  const [sideBubble, setSideBubble] = useState<SideBubble | null>(null)
  const bubbleTimerRef = useRef<number | null>(null)
  const voiceRef = useRef<VoiceEngine | null>(null)
  const lastEscAtRef = useRef(0)

  activeTabRef.current = activeTab

  if (!voiceRef.current) {
    voiceRef.current = new VoiceEngine()
  }

  const showSideBubble = useCallback(
    (kind: SideBubble['kind'], text: string) => {
      setSideBubble({ kind, text })
      if (bubbleTimerRef.current) window.clearTimeout(bubbleTimerRef.current)
      bubbleTimerRef.current = window.setTimeout(() => {
        setSideBubble(null)
      }, 3600)
    },
    [],
  )

  // Subscribe to Rust session state, voice-out PCM, and transient alerts (Side Bubble)
  useEffect(() => {
    if (!isTauriRuntime()) return
    let mounted = true
    const unlisteners: Array<() => void> = []

    void api.getSnapshot().then((snap) => {
      if (mounted) setSnapshot(snap)
    })

    void api
      .onSnapshot((snap) => {
        if (mounted) {
          setSnapshot(snap)
          if (snap.viewState === 'drawer' && activeTabRef.current === 'command') {
            setActiveTab('providers')
          } else if (snap.viewState === 'command') {
            setActiveTab('command')
          }
        }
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
        const text = t.description ? `${t.title} · ${t.description}` : t.title
        showSideBubble(t.kind, text)
      })
      .then((u) => unlisteners.push(u))

    return () => {
      mounted = false
      if (bubbleTimerRef.current) window.clearTimeout(bubbleTimerRef.current)
      voiceRef.current?.stopMic()
      voiceRef.current?.flushVoiceOut()
      for (const u of unlisteners) u()
    }
  }, [showSideBubble])

  // Synchronize native Win32 window bounds with current Notchly silhouette, anchor, & Side Bubble
  useEffect(() => {
    const dim = NOTCH_DIMS[snapshot.viewState]
    const extraY = snapshot.settings.notchStyle === 'floating_pill' ? 14 : 4
    const earRoom = snapshot.settings.notchStyle === 'flush_top' ? 32 : 12
    const answerBonus =
      snapshot.viewState === 'command' && snapshot.lastAnswer ? 58 : 0
    const bubbleBonus =
      sideBubble && (snapshot.viewState === 'docked' || snapshot.viewState === 'working')
        ? 220
        : 0
    void api.resizeNotch(
      dim.w + earRoom + bubbleBonus,
      dim.h + extraY + answerBonus,
      dim.focus,
    )
  }, [
    snapshot.viewState,
    snapshot.settings.notchStyle,
    snapshot.settings.notchAnchor,
    snapshot.lastAnswer,
    sideBubble,
  ])

  // Toggle WebAudio mic capture with voiceActive
  useEffect(() => {
    const engine = voiceRef.current
    if (!engine) return
    if (snapshot.voiceActive) {
      const sampleRate = snapshot.settings.activeProvider === 'gemini_live' ? 16000 : 24000
      void engine.startMic(sampleRate, setMicLevel).catch((err) => {
        showSideBubble('error', `Mic error: ${String(err)}`)
        void api.toggleVoice(false)
      })
    } else {
      engine.stopMic()
      setMicLevel(0)
    }
  }, [snapshot.voiceActive, snapshot.settings.activeProvider, showSideBubble])

  // Keyboard shortcuts inside Notch (Esc, Esc×2, Ctrl+D)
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

  const handleSwitchTab = (tab: NotchTabId) => {
    setActiveTab(tab)
    void api.setViewState(tab === 'command' ? 'command' : 'drawer')
  }

  const handleToggleMode = async (mode: ExecutionMode) => {
    const updated = await api.setExecutionMode(mode)
    setSnapshot(updated)
    showSideBubble(
      mode === 'drive' ? 'warning' : 'info',
      mode === 'drive'
        ? 'Drive Mode (Full Access)'
        : mode === 'dry_run'
          ? 'Dry-run Simulation'
          : 'Background UIA Mode',
    )
  }

  const isFlush = snapshot.settings.notchStyle === 'flush_top'
  const anchor = snapshot.settings.notchAnchor
  const isDrive = snapshot.settings.executionMode === 'drive'
  const isDryRun = snapshot.settings.executionMode === 'dry_run'
  const dim = NOTCH_DIMS[snapshot.viewState]

  // Notchly corner-aware ears: TopLeft shows right ear only, TopRight shows left ear only
  const showLeftEar = isFlush && anchor !== 'left'
  const showRightEar = isFlush && anchor !== 'right'

  // Notchly anchor alignment
  const justifyAlign =
    anchor === 'left'
      ? 'justify-start'
      : anchor === 'right'
        ? 'justify-end'
        : 'justify-center'

  // Detached Side Bubble opens right on Left/Center, flips left on Right anchor
  const bubbleOnLeft = anchor === 'right'
  const showBubble =
    Boolean(sideBubble) &&
    (snapshot.viewState === 'docked' || snapshot.viewState === 'working')

  const modeDotColor = isDrive
    ? 'bg-[#fde047]'
    : isDryRun
      ? 'bg-[#c084fc]'
      : 'bg-[#86efac]'

  const modeChipClasses = isDrive
    ? 'border-[#3e3b2a] bg-[#2b291d] text-[#fde047]'
    : isDryRun
      ? 'border-[#3a2d42] bg-[#28202d] text-[#c084fc]'
      : 'border-[#2b3d30] bg-[#1d2820] text-[#86efac]'

  const renderedWidth =
    snapshot.viewState === 'docked' && dockHovered ? dim.w + 8 : dim.w

  const bubbleElement = showBubble && sideBubble ? (
    <div
      className={`constdive-side-bubble flex h-[32px] max-w-[210px] items-center gap-2 rounded-full border border-[#383838] bg-[#161616] px-3 text-[12px] font-medium text-white outline-none ring-0 ${
        isFlush ? 'mt-1' : 'mt-0.5'
      }`}
    >
      <span
        className={`size-2 shrink-0 rounded-full ${
          sideBubble.kind === 'error'
            ? 'bg-[#fda4af]'
            : sideBubble.kind === 'warning'
              ? 'bg-[#fde047]'
              : sideBubble.kind === 'success'
                ? 'bg-[#86efac]'
                : 'bg-[#0066ff]'
        }`}
      />
      <span className="truncate">{sideBubble.text}</span>
    </div>
  ) : null

  return (
    <div
      className={`flex h-full w-full items-start bg-transparent font-sans outline-none ring-0 ${justifyAlign} ${
        isFlush ? 'pt-0' : 'pt-1.5 px-1.5'
      }`}
    >
      <div className="flex items-start gap-2.5">
        {bubbleOnLeft ? bubbleElement : null}

        <div className="flex items-start">
          {/* Left Concave MacBook Top-Bezel Ear (Notchly silhouette) */}
          {showLeftEar ? (
            <svg
              aria-hidden
              width="14"
              height="14"
              viewBox="0 0 14 14"
              className="shrink-0 text-[#161616]"
            >
              <path d="M14 0H0C7.732 0 14 6.268 14 14V0Z" fill="currentColor" />
            </svg>
          ) : null}

          {/* Main Const Monochrome Dynamic Notch Chassis */}
          <main
            style={{ width: `${renderedWidth}px` }}
            className={`constdive-notch-shell overflow-hidden bg-[#161616] text-white outline-none ring-0 focus:outline-none focus-visible:outline-none ${
              isFlush
                ? snapshot.viewState === 'docked'
                  ? 'rounded-b-[18px] rounded-t-none border-x border-b border-[#383838]'
                  : 'rounded-b-[26px] rounded-t-none border-x border-b border-[#383838]'
                : snapshot.viewState === 'docked' ||
                    snapshot.viewState === 'listening' ||
                    snapshot.viewState === 'working'
                  ? 'rounded-full border border-[#383838]'
                  : 'rounded-[26px] border border-[#383838]'
            }`}
          >
            {/* STATE 1: COLLAPSED / DOCKED PILL (Notchly Glance) */}
            {snapshot.viewState === 'docked' ? (
              <div
                role="button"
                tabIndex={0}
                onMouseEnter={() => setDockHovered(true)}
                onMouseLeave={() => setDockHovered(false)}
                onClick={() => {
                  setActiveTab('command')
                  void api.setViewState('command')
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' || e.key === ' ') {
                    setActiveTab('command')
                    void api.setViewState('command')
                  }
                }}
                className="flex h-[34px] cursor-pointer items-center justify-between gap-2 px-3.5 outline-none ring-0"
              >
                <div className="flex items-center gap-2">
                  <span className={`size-2 rounded-full ${modeDotColor}`} />
                  <span className="text-[12px] font-medium tracking-tight text-white">
                    ConstDive
                  </span>
                </div>
                <div className="flex items-center gap-1.5">
                  <span
                    className={`rounded-full border px-2 py-0.5 text-[10px] font-medium ${modeChipClasses}`}
                  >
                    {isDrive ? 'Drive' : isDryRun ? 'Dry-run' : 'BG'}
                  </span>
                  <span className="text-[11px] text-[#969696]">Ctrl+Space</span>
                </div>
              </div>
            ) : null}

            {/* STATE 2: LISTENING (LIVE VOICE) */}
            {snapshot.viewState === 'listening' ? (
              <div className="flex h-[50px] items-center justify-between gap-2.5 px-3.5">
                <div className="flex min-w-0 flex-1 items-center gap-2.5">
                  <VoiceWave level={micLevel} active={snapshot.voiceActive} />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[13px] font-medium text-white">
                      {snapshot.partialTranscript || 'Listening… speak naturally'}
                    </div>
                    <div className="text-[11px] text-[#969696]">
                      {isDrive ? 'Drive Full Access' : 'Background UIA'} · Ctrl+D for text
                    </div>
                  </div>
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    aria-label="Switch to text command"
                    onClick={() => {
                      void api.toggleVoice(false)
                      setActiveTab('command')
                      void api.setViewState('command')
                    }}
                    className="inline-flex size-7 cursor-pointer items-center justify-center rounded-full bg-[#222222] text-[#d4d4d4] transition-colors hover:bg-[#383838] hover:text-white"
                  >
                    <Sparkles className="size-3.5" />
                  </button>
                  <button
                    type="button"
                    aria-label="Stop listening"
                    onClick={() => void api.stopSession('voice_stop')}
                    className="inline-flex size-7 cursor-pointer items-center justify-center rounded-full border border-[#47282f] bg-[#2e1c20] text-[#fda4af] transition-colors hover:bg-[#3d2329]"
                  >
                    <Square className="size-3 fill-current" />
                  </button>
                </div>
              </div>
            ) : null}

            {/* STATE 4: WORKING (STREAMING ACTIONS) */}
            {snapshot.viewState === 'working' ? (
              <div className="relative flex h-[50px] items-center justify-between gap-3 px-3.5">
                <div
                  aria-hidden
                  className="constdive-shimmer-bar pointer-events-none absolute inset-y-0 left-0 w-1/3 bg-gradient-to-r from-transparent via-[#0066ff]/18 to-transparent"
                />
                <div className="relative flex min-w-0 flex-1 items-center gap-2.5">
                  <span className="size-2 shrink-0 animate-pulse rounded-full bg-[#0066ff]" />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[13px] font-medium text-white">
                      {snapshot.activeStep ?? snapshot.statusText}
                    </div>
                    <div className="text-[11px] tabular-nums text-[#969696]">
                      {isDrive ? 'Drive · move mouse to take over' : 'Background UIA'} ·{' '}
                      {snapshot.stepElapsedMs} ms
                    </div>
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => void api.stopSession('user_stop')}
                  className="relative inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full border border-[#47282f] bg-[#2e1c20] px-3 text-[12px] font-medium text-[#fda4af] transition-colors hover:bg-[#3d2329]"
                >
                  <Square className="size-3 fill-current" />
                  <span>Stop</span>
                </button>
              </div>
            ) : null}

            {/* STATE 5: SAFETY CONFIRMATION */}
            {snapshot.viewState === 'confirm' && snapshot.pendingConfirm ? (
              <ConfirmCard
                request={snapshot.pendingConfirm}
                onResolve={async (id, approved) => {
                  await api.resolveConfirmation(id, approved)
                }}
              />
            ) : null}

            {/* STATE 3 & 6: EXPANDED NOTCH (Notchly Top Icon Rail × Const Borderless Content) */}
            {snapshot.viewState === 'command' || snapshot.viewState === 'drawer' ? (
              <div className="flex flex-col gap-3 p-3.5">
                {/* Notchly Top Icon Rail — ZERO bottom divider line per Const Design System */}
                <div className="flex items-center justify-between gap-2">
                  {/* Left: Compact Icon Tab Pill Track (#222222) */}
                  <div
                    role="tablist"
                    aria-label="ConstDive Notch Tabs"
                    className="inline-flex items-center gap-1 rounded-full bg-[#222222] p-1"
                  >
                    {(
                      [
                        ['command', 'Ask', Sparkles],
                        ['safety', 'Safety', Shield],
                        ['providers', 'Providers', KeyRound],
                        ['notch', 'Notch', Layers],
                      ] as const
                    ).map(([id, label, Icon]) => {
                      const active = activeTab === id
                      return (
                        <button
                          key={id}
                          role="tab"
                          type="button"
                          aria-selected={active}
                          onClick={() => handleSwitchTab(id)}
                          className={`inline-flex h-7 cursor-pointer items-center gap-1.5 rounded-full px-2.5 text-[12px] font-medium transition-colors ${
                            active
                              ? 'bg-[#2b2b2b] text-white'
                              : 'text-[#969696] hover:text-white'
                          }`}
                        >
                          <Icon className="size-3.5" />
                          <span>{label}</span>
                        </button>
                      )
                    })}
                  </div>

                  {/* Right: Compact Utility Action Icons (Voice, Shape Toggle, Collapse) */}
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      title={snapshot.voiceActive ? 'Stop voice (Ctrl+D)' : 'Start voice (Ctrl+D)'}
                      aria-label={snapshot.voiceActive ? 'Stop voice' : 'Start voice'}
                      onClick={() => void api.toggleVoice(!snapshot.voiceActive).then(setSnapshot)}
                      className={`inline-flex size-7 cursor-pointer items-center justify-center rounded-full transition-colors ${
                        snapshot.voiceActive
                          ? 'bg-[#0066ff] text-white'
                          : 'bg-[#222222] text-[#d4d4d4] hover:bg-[#383838] hover:text-white'
                      }`}
                    >
                      {snapshot.voiceActive ? (
                        <MicOff className="size-3.5" />
                      ) : (
                        <Mic className="size-3.5" />
                      )}
                    </button>

                    <button
                      type="button"
                      title={isFlush ? 'Switch to Floating Pill' : 'Switch to Flush Top Notch'}
                      aria-label="Toggle Notch silhouette"
                      onClick={() =>
                        void api
                          .setNotchStyle(isFlush ? 'floating_pill' : 'flush_top')
                          .then(setSnapshot)
                      }
                      className="inline-flex size-7 cursor-pointer items-center justify-center rounded-full bg-[#222222] text-[#d4d4d4] transition-colors hover:bg-[#383838] hover:text-white"
                    >
                      <PanelTop className="size-3.5" />
                    </button>

                    <button
                      type="button"
                      title="Collapse Notch (Esc)"
                      aria-label="Collapse Notch"
                      onClick={() => {
                        void api.setViewState('docked')
                        void api.restorePreviousFocus()
                      }}
                      className="inline-flex size-7 cursor-pointer items-center justify-center rounded-full bg-[#222222] text-[#d4d4d4] transition-colors hover:bg-[#383838] hover:text-white"
                    >
                      <ChevronUp className="size-3.5" />
                    </button>
                  </div>
                </div>

                {/* CONTENT PANE: ASK / COMMAND */}
                {activeTab === 'command' ? (
                  <div className="flex flex-col gap-2.5">
                    {/* Const Input Field (#2b2b2b, rounded-2xl, borderless, crisp #ffffff text) */}
                    <form
                      onSubmit={(e) => {
                        e.preventDefault()
                        void handleSubmit()
                      }}
                      className="flex items-center gap-2 rounded-[16px] bg-[#2b2b2b] px-3 py-1.5"
                    >
                      <input
                        autoFocus
                        type="text"
                        value={prompt}
                        onChange={(e) => setPrompt(e.target.value)}
                        placeholder="Ask ConstDive or type a command (e.g. 'scroll down', 'open notepad')…"
                        className="h-8 min-w-0 flex-1 bg-transparent text-[14px] text-white placeholder-[#5d5d5d] outline-none"
                      />
                      {prompt ? (
                        <button
                          type="button"
                          aria-label="Clear input"
                          onClick={() => setPrompt('')}
                          className="inline-flex size-6 cursor-pointer items-center justify-center rounded-full text-[#969696] hover:bg-[#383838] hover:text-white"
                        >
                          <X className="size-3.5" />
                        </button>
                      ) : null}
                      <button
                        type="submit"
                        disabled={!prompt.trim()}
                        aria-label="Send command"
                        className="inline-flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-full bg-[#0066ff] text-white transition-colors hover:bg-[#1a75ff] disabled:bg-[#383838] disabled:text-[#5d5d5d]"
                      >
                        <ArrowUp className="size-4" />
                      </button>
                    </form>

                    {/* Quick Execution Mode Switch (Background default <-> Drive Full Access) + Active Model */}
                    <div className="flex items-center justify-between gap-2">
                      <div className="inline-flex items-center gap-1 rounded-[12px] bg-[#222222] p-1">
                        {(['dry_run', 'background', 'drive'] as ExecutionMode[]).map((m) => {
                          const active = snapshot.settings.executionMode === m
                          const activeColor =
                            m === 'drive'
                              ? 'bg-[#2b291d] text-[#fde047]'
                              : m === 'dry_run'
                                ? 'bg-[#28202d] text-[#c084fc]'
                                : 'bg-[#1d2820] text-[#86efac]'
                          return (
                            <button
                              key={m}
                              type="button"
                              onClick={() => void handleToggleMode(m)}
                              className={`inline-flex h-6 cursor-pointer items-center gap-1 rounded-[8px] px-2.5 text-[11px] font-medium transition-colors ${
                                active ? activeColor : 'text-[#969696] hover:text-white'
                              }`}
                            >
                              {m === 'drive' ? <MousePointer className="size-3" /> : null}
                              <span>
                                {m === 'dry_run'
                                  ? 'Dry-run'
                                  : m === 'background'
                                    ? 'Background'
                                    : 'Drive'}
                              </span>
                            </button>
                          )
                        })}
                      </div>

                      <button
                        type="button"
                        onClick={() => handleSwitchTab('providers')}
                        className="inline-flex h-7 max-w-[210px] cursor-pointer items-center gap-1.5 rounded-[12px] border border-[#2e2e2e] bg-[#1b1b1b] px-2.5 text-[11px] font-medium text-[#d4d4d4] transition-colors hover:bg-[#252528] hover:text-white"
                      >
                        <span
                          className={`size-1.5 shrink-0 rounded-full ${
                            snapshot.providers.find(
                              (p) => p.id === snapshot.settings.activeProvider,
                            )?.configured
                              ? 'bg-[#86efac]'
                              : 'bg-[#5d5d5d]'
                          }`}
                        />
                        <span className="truncate">
                          {snapshot.settings.models[snapshot.settings.activeProvider]}
                        </span>
                      </button>
                    </div>

                    {/* AI Answer Area (Crisp #ffffff reading ink inside Radix ScrollArea) */}
                    {snapshot.lastAnswer ? (
                      <ScrollArea className="max-h-[76px] rounded-[12px] bg-[#222222]">
                        <p className="px-3 py-2 text-[13px] leading-[1.43] text-white">
                          {snapshot.lastAnswer}
                        </p>
                      </ScrollArea>
                    ) : null}
                  </div>
                ) : (
                  <SettingsPanel
                    activeTab={activeTab}
                    snapshot={snapshot}
                    onSnapshotChange={setSnapshot}
                    onNotify={showSideBubble}
                  />
                )}
              </div>
            ) : null}
          </main>

          {/* Right Concave MacBook Top-Bezel Ear (Notchly silhouette) */}
          {showRightEar ? (
            <svg
              aria-hidden
              width="14"
              height="14"
              viewBox="0 0 14 14"
              className="shrink-0 text-[#161616]"
            >
              <path d="M0 0H14C6.268 0 0 6.268 0 14V0Z" fill="currentColor" />
            </svg>
          ) : null}
        </div>

        {!bubbleOnLeft ? bubbleElement : null}
      </div>
    </div>
  )
}
