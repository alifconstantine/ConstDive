import { useEffect, useState } from 'react'
import { api, isTauriRuntime } from '@/shared/ipc'
import type { CompanionCursorState, OverlayAnnotation } from '@/shared/types'

export function OverlayApp() {
  const [annotations, setAnnotations] = useState<OverlayAnnotation[]>([])
  const [cursor, setCursor] = useState<CompanionCursorState>({
    visible: false,
    x: 500,
    y: 500,
    clicking: false,
    mode: 'background',
  })

  useEffect(() => {
    if (!isTauriRuntime()) return
    const unlisteners: Array<() => void> = []
    void api.onAnnotations((items) => setAnnotations(items)).then((u) => unlisteners.push(u))
    void api.onCompanionCursor((c) => setCursor(c)).then((u) => unlisteners.push(u))

    const timer = window.setInterval(() => {
      const now = Date.now()
      setAnnotations((prev) => prev.filter((item) => now - item.createdAt < item.ttlMs))
    }, 350)

    return () => {
      window.clearInterval(timer)
      for (const u of unlisteners) u()
    }
  }, [])

  return (
    <div className="pointer-events-none fixed inset-0 h-screen w-screen overflow-hidden select-none">
      {/* SVG Layer for Lines */}
      <svg className="pointer-events-none fixed inset-0 h-full w-full">
        <defs>
          <filter id="constdive-glow" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="2.5" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>
        {annotations
          .filter((a): a is Extract<OverlayAnnotation, { kind: 'line' }> => a.kind === 'line')
          .map((line) => (
            <g key={line.id}>
              <line
                x1={`${line.x1 / 10}%`}
                y1={`${line.y1 / 10}%`}
                x2={`${line.x2 / 10}%`}
                y2={`${line.y2 / 10}%`}
                stroke="#38bdf8"
                strokeWidth="3.5"
                strokeLinecap="round"
                filter="url(#constdive-glow)"
              />
            </g>
          ))}
      </svg>

      {/* Boxes */}
      {annotations
        .filter((a): a is Extract<OverlayAnnotation, { kind: 'box' }> => a.kind === 'box')
        .map((box) => (
          <div
            key={box.id}
            style={{
              left: `${box.x / 10}vw`,
              top: `${box.y / 10}vh`,
              width: `${box.w / 10}vw`,
              height: `${box.h / 10}vh`,
            }}
            className="fixed rounded-xl border-[2.5px] border-sky-400 bg-sky-400/12 shadow-[0_0_0_2px_rgba(255,255,255,0.55),0_8px_24px_rgba(14,165,233,0.3)] transition-all duration-150"
          >
            {box.text ? (
              <div className="absolute -top-8 left-0 whitespace-nowrap rounded-full border border-white/20 bg-slate-950/88 px-2.5 py-0.5 text-xs font-medium text-sky-100 shadow-lg backdrop-blur-md">
                {box.text}
              </div>
            ) : null}
          </div>
        ))}

      {/* Circles (Inspect / Focus) */}
      {annotations
        .filter((a): a is Extract<OverlayAnnotation, { kind: 'circle' }> => a.kind === 'circle')
        .map((c) => {
          const diam = Math.max(32, Math.min(260, c.r * 2))
          return (
            <div
              key={c.id}
              style={{
                left: `${c.x / 10}vw`,
                top: `${c.y / 10}vh`,
                width: `${diam}px`,
                height: `${diam}px`,
              }}
              className="constdive-pulse-ring fixed rounded-full border-2 border-cyan-300 bg-cyan-400/10 shadow-[0_0_24px_rgba(34,211,238,0.45)]"
            >
              {c.text ? (
                <span className="absolute left-1/2 top-full mt-2 -translate-x-1/2 whitespace-nowrap rounded-full border border-white/20 bg-slate-950/90 px-2.5 py-0.5 text-xs font-medium text-cyan-100">
                  {c.text}
                </span>
              ) : null}
            </div>
          )
        })}

      {/* Pointing Labels (Auto-flip when near top edge) */}
      {annotations
        .filter((a): a is Extract<OverlayAnnotation, { kind: 'label' }> => a.kind === 'label')
        .map((lbl) => {
          const flipBelow = lbl.y < 90
          return (
            <div
              key={lbl.id}
              style={{
                left: `${lbl.x / 10}vw`,
                top: `${lbl.y / 10}vh`,
              }}
              className="fixed z-30"
            >
              <div
                className={`relative flex flex-col items-center ${
                  flipBelow ? 'translate-y-0' : '-translate-y-full'
                } -translate-x-1/2`}
              >
                {flipBelow ? (
                  <>
                    <svg width="18" height="22" viewBox="0 0 18 22" className="drop-shadow">
                      <path d="M9 0L17 18H1L9 0Z" fill="#0ea5e9" stroke="#e0f2fe" strokeWidth="1.2" />
                    </svg>
                    <div className="mt-0.5 max-w-xs whitespace-nowrap rounded-full border border-sky-300/40 bg-slate-950/92 px-3 py-1 text-xs font-semibold text-white shadow-[0_10px_28px_rgba(2,6,23,0.65)]">
                      {lbl.text}
                    </div>
                  </>
                ) : (
                  <>
                    <div className="mb-0.5 max-w-xs whitespace-nowrap rounded-full border border-sky-300/40 bg-slate-950/92 px-3 py-1 text-xs font-semibold text-white shadow-[0_10px_28px_rgba(2,6,23,0.65)]">
                      {lbl.text}
                    </div>
                    <svg width="18" height="22" viewBox="0 0 18 22" className="drop-shadow">
                      <path d="M9 22L1 4H17L9 22Z" fill="#0ea5e9" stroke="#e0f2fe" strokeWidth="1.2" />
                    </svg>
                  </>
                )}
              </div>
            </div>
          )
        })}

      {/* Line midpoint labels */}
      {annotations
        .filter((a): a is Extract<OverlayAnnotation, { kind: 'line' }> => a.kind === 'line' && Boolean(a.text))
        .map((line) => (
          <div
            key={`${line.id}-tag`}
            style={{
              left: `${(line.x1 + line.x2) / 20}vw`,
              top: `${(line.y1 + line.y2) / 20}vh`,
            }}
            className="fixed -translate-x-1/2 -translate-y-1/2 rounded-full border border-sky-300/35 bg-slate-950/90 px-2.5 py-0.5 text-xs font-medium text-sky-100 shadow-lg"
          >
            {line.text}
          </div>
        ))}

      {/* Companion Cursor (Shown only in Background & Dry-Run modes — hidden in Drive mode) */}
      {cursor.visible && cursor.mode !== 'drive' ? (
        <div
          style={{
            left: `${cursor.x / 10}vw`,
            top: `${cursor.y / 10}vh`,
            transition: 'left 320ms cubic-bezier(0.22, 1, 0.36, 1), top 320ms cubic-bezier(0.22, 1, 0.36, 1)',
          }}
          className="fixed z-40"
        >
          {cursor.clicking ? (
            <div className="constdive-ripple absolute left-1 top-1 h-9 w-9 rounded-full border-2 border-emerald-400 bg-emerald-400/20" />
          ) : null}
          <svg
            width="28"
            height="28"
            viewBox="0 0 28 28"
            className="-translate-x-1 -translate-y-1 drop-shadow-[0_6px_14px_rgba(14,165,233,0.45)]"
          >
            <path
              d="M3 3C11 3 23 8 23 16.5C23 21.2 19.2 25 14.5 25C9.8 25 6 21.2 6 16.5C6 12.2 4.5 7.5 3 3Z"
              fill={cursor.mode === 'dry_run' ? '#a855f7' : '#10b981'}
              stroke="#ffffff"
              strokeWidth="1.8"
            />
          </svg>
          {cursor.label ? (
            <div className="ml-5 -mt-1 whitespace-nowrap rounded-full border border-white/20 bg-slate-950/90 px-2.5 py-0.5 text-[11px] font-medium text-white shadow-lg">
              {cursor.label}
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}
