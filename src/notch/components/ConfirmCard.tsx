import { useEffect, useState } from 'react'
import { Check, ShieldAlert, X } from 'lucide-react'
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
      className="flex flex-col gap-3 p-3.5 font-sans text-white outline-none ring-0"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-2.5 min-w-0">
          <div
            className={`mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-[12px] border ${
              request.destructive
                ? 'border-[#47282f] bg-[#2e1c20] text-[#fda4af]'
                : 'border-[#3e3b2a] bg-[#2b291d] text-[#fde047]'
            }`}
          >
            <ShieldAlert className="size-4" />
          </div>
          <div className="min-w-0">
            <div className="truncate text-[14px] font-medium text-white">{request.title}</div>
            <div className="mt-0.5 line-clamp-2 text-[13px] text-[#d4d4d4]">{request.detail}</div>
            <div className="mt-1 text-[11px] font-medium text-[#969696]">
              {request.reason}
              {hovered ? ' · Countdown paused' : ''}
            </div>
          </div>
        </div>

        {/* Circular fail-closed countdown ring (tabular-nums) */}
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
              stroke="#2b2b2b"
              strokeWidth="2.5"
            />
            <circle
              cx="16"
              cy="16"
              r="13"
              fill="none"
              stroke={request.destructive ? '#fda4af' : '#fde047'}
              strokeWidth="2.5"
              strokeLinecap="round"
              strokeDasharray={circumference}
              strokeDashoffset={dashOffset}
            />
          </svg>
          <span className="absolute text-[11px] font-medium tabular-nums text-white">
            {secondsLeft}s
          </span>
        </div>
      </div>

      <div className="flex items-center justify-end gap-2">
        <button
          type="button"
          disabled={busy}
          onClick={() => void handleDecision(false)}
          className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[12px] border border-[#2e2e2e] bg-[#1b1b1b] px-3 text-[12px] font-medium text-[#d4d4d4] transition-colors hover:bg-[#252528] hover:text-white disabled:opacity-45"
        >
          <X className="size-3.5" />
          <span>Cancel</span>
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => void handleDecision(true)}
          className={`inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-[12px] px-3.5 text-[12px] font-medium transition-colors disabled:opacity-45 ${
            request.destructive
              ? 'border border-[#47282f] bg-[#2e1c20] text-[#fda4af] hover:bg-[#3d2329]'
              : 'bg-[#0066ff] text-white hover:bg-[#1a75ff]'
          }`}
        >
          <Check className="size-3.5" />
          <span>{request.destructive ? `Confirm ${request.actionSummary}` : 'Allow Action'}</span>
        </button>
      </div>
    </div>
  )
}
