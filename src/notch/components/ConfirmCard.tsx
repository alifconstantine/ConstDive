import { useEffect, useState } from 'react'
import { HugeiconsIcon } from '@hugeicons/react'
import { Cancel01Icon, CheckmarkCircle02Icon, Shield01Icon } from '@hugeicons/core-free-icons'
import { GlassButton } from '@/components/liquid-glass/glass-button'
import { GlassSlideToConfirm } from '@/components/liquid-glass/glass-slide-to-confirm'
import type { ConfirmRequest } from '@/shared/types'

interface ConfirmCardProps {
  request: ConfirmRequest
  onResolve: (id: string, approved: boolean) => Promise<void>
}

export function ConfirmCard({ request, onResolve }: ConfirmCardProps) {
  const [remainingMs, setRemainingMs] = useState(request.timeoutSec * 1000)
  const [hovered, setHovered] = useState(false)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    setRemainingMs(request.timeoutSec * 1000)
    setBusy(false)
  }, [request.id, request.timeoutSec])

  useEffect(() => {
    if (hovered || busy) return
    const interval = window.setInterval(() => {
      setRemainingMs((prev) => {
        const next = Math.max(0, prev - 100)
        if (next === 0) {
          setBusy(true)
          void onResolve(request.id, false)
        }
        return next
      })
    }, 100)
    return () => window.clearInterval(interval)
  }, [hovered, busy, request.id, onResolve])

  const totalMs = Math.max(1000, request.timeoutSec * 1000)
  const progress = remainingMs / totalMs
  const circumference = 2 * Math.PI * 13
  const dashOffset = circumference * (1 - progress)
  const secondsLeft = Math.ceil(remainingMs / 1000)

  const handleDecision = async (approved: boolean) => {
    if (busy) return
    setBusy(true)
    await onResolve(request.id, approved)
  }

  return (
    <div
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      className="flex flex-col gap-3 px-4 py-3 text-white"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-2.5">
          <div
            className={`mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-full ${
              request.destructive
                ? 'bg-rose-500/25 text-rose-300 ring-1 ring-rose-400/40'
                : 'bg-amber-500/25 text-amber-300 ring-1 ring-amber-400/40'
            }`}
          >
            <HugeiconsIcon icon={Shield01Icon} size={16} />
          </div>
          <div className="min-w-0">
            <div className="truncate text-sm font-semibold text-white">{request.title}</div>
            <div className="mt-0.5 line-clamp-2 text-xs text-white/75">{request.detail}</div>
            <div className="mt-1 text-[11px] font-medium text-amber-200/85">
              {request.reason}
              {hovered ? ' · Countdown paused' : ''}
            </div>
          </div>
        </div>

        {/* Circular fail-closed countdown ring */}
        <div
          title={hovered ? 'Paused while hovering' : `Auto-denies in ${secondsLeft}s`}
          className="relative flex size-9 shrink-0 items-center justify-center"
        >
          <svg className="size-9 -rotate-90" viewBox="0 0 32 32">
            <circle
              cx="16"
              cy="16"
              r="13"
              fill="none"
              stroke="rgba(255,255,255,0.14)"
              strokeWidth="2.5"
            />
            <circle
              cx="16"
              cy="16"
              r="13"
              fill="none"
              stroke={request.destructive ? '#fb7185' : '#fbbf24'}
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={dashOffset}
            />
          </svg>
          <span className="absolute text-[10px] font-bold text-white/90">{secondsLeft}s</span>
        </div>
      </div>

      {request.destructive ? (
        <div className="flex items-center gap-2">
          <GlassButton
            size="md"
            material="tinted"
            disabled={busy}
            icon={<HugeiconsIcon icon={Cancel01Icon} />}
            className="bg-neutral-800 text-white"
            onClick={() => void handleDecision(false)}
          >
            Cancel
          </GlassButton>
          <div className="min-w-0 flex-1">
            <GlassSlideToConfirm
              size="sm"
              disabled={busy}
              fillClassName="bg-rose-500 text-white"
              pendingLabel="Running"
              successLabel="Approved"
              onConfirm={() => handleDecision(true)}
            >
              {`Slide to ${request.actionSummary}`}
            </GlassSlideToConfirm>
          </div>
        </div>
      ) : (
        <div className="flex items-center justify-end gap-2">
          <GlassButton
            size="sm"
            material="tinted"
            disabled={busy}
            icon={<HugeiconsIcon icon={Cancel01Icon} />}
            className="bg-neutral-800 text-white"
            onClick={() => void handleDecision(false)}
          >
            Cancel
          </GlassButton>
          <GlassButton
            size="sm"
            material="tinted"
            disabled={busy}
            icon={<HugeiconsIcon icon={CheckmarkCircle02Icon} />}
            className="bg-sky-500 text-white"
            onClick={() => void handleDecision(true)}
          >
            Allow Action
          </GlassButton>
        </div>
      )}
    </div>
  )
}
