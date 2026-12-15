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
    <div className="pointer-events-none fixed inset-0 h-screen w-screen overflow-hidden select-none font-sans">
      {/* SVG Layer for Lines */}
      <svg className="pointer-events-none fixed inset-0 h-full w-full">
        {annotations
          .filter((a): a is Extract<OverlayAnnotation, { kind: 'line' }> => a.kind === 'line')
          .map((line) => (
            <line
              key={line.id}
              x1={`${line.x1 / 10}%`}
              y1={`${line.y1 / 10}%`}
              x2={`${line.x2 / 10}%`}
              y2={`${line.y2 / 10}%`}
              stroke="#0066ff"
              strokeWidth="3"
              strokeLinecap="round"
            />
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
            className="fixed rounded-[12px] border-2 border-[#0066ff] bg-[#0066ff]/10 transition-all duration-150"
          >
            {box.text ? (
              <div className="absolute -top-8 left-0 whitespace-nowrap rounded-full border border-[#383838] bg-[#161616] px-2.5 py-0.5 text-xs font-medium text-white">
                {box.text}
              </div>
            ) : null}
          </div>
        ))}

      {/* Circles */}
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
              className="constdive-pulse-ring fixed rounded-full border-2 border-[#0066ff] bg-[#0066ff]/10"
            >
              {c.text ? (
                <span className="absolute left-1/2 top-full mt-2 -translate-x-1/2 whitespace-nowrap rounded-full border border-[#383838] bg-[#161616] px-2.5 py-0.5 text-xs font-medium text-white">
                  {c.text}
                </span>
              ) : null}
            </div>
          )
        })}

      {/* Pointing Labels (auto-flip below near top edge) */}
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
                    <svg width="16" height="20" viewBox="0 0 16 20">
                      <path d="M8 0L15 16H1L8 0Z" fill="#0066ff" />
                    </svg>
                    <div className="mt-0.5 max-w-xs whitespace-nowrap rounded-full border border-[#383838] bg-[#161616] px-3 py-1 text-xs font-medium text-white">
                      {lbl.text}
                    </div>
                  </>
                ) : (
                  <>
                    <div className="mb-0.5 max-w-xs whitespace-nowrap rounded-full border border-[#383838] bg-[#161616] px-3 py-1 text-xs font-medium text-white">
                      {lbl.text}
                    </div>
                    <svg width="16" height="20" viewBox="0 0 16 20">
                      <path d="M8 20L1 4H15L8 20Z" fill="#0066ff" />
                    </svg>
                  </>
                )}
              </div>
            </div>
          )
        })}

      {/* Line midpoint labels */}
      {annotations
        .filter(
          (a): a is Extract<OverlayAnnotation, { kind: 'line' }> =>
            a.kind === 'line' && Boolean(a.text),
        )
        .map((line) => (
          <div
            key={`${line.id}-tag`}
            style={{
              left: `${(line.x1 + line.x2) / 20}vw`,
              top: `${(line.y1 + line.y2) / 20}vh`,
            }}
            className="fixed -translate-x-1/2 -translate-y-1/2 rounded-full border border-[#383838] bg-[#161616] px-2.5 py-0.5 text-xs font-medium text-white"
          >
            {line.text}
          </div>
        ))}

      {/* Companion Cursor (Background & Dry-Run modes only; hidden in Drive mode) */}
      {cursor.visible && cursor.mode !== 'drive' ? (
        <div
          style={{
            left: `${cursor.x / 10}vw`,
            top: `${cursor.y / 10}vh`,
            transition:
              'left 300ms cubic-bezier(0.22, 1, 0.36, 1), top 300ms cubic-bezier(0.22, 1, 0.36, 1)',
          }}
          className="fixed z-40"
        >
          {cursor.clicking ? (
            <div className="constdive-ripple absolute left-1 top-1 h-9 w-9 rounded-full border-2 border-[#86efac] bg-[#86efac]/15" />
          ) : null}
          <svg width="26" height="26" viewBox="0 0 28 28" className="-translate-x-1 -translate-y-1">
            <path
              d="M3 3C11 3 23 8 23 16.5C23 21.2 19.2 25 14.5 25C9.8 25 6 21.2 6 16.5C6 12.2 4.5 7.5 3 3Z"
              fill={cursor.mode === 'dry_run' ? '#c084fc' : '#86efac'}
              stroke="#161616"
              strokeWidth="2"
            />
          </svg>
          {cursor.label ? (
            <div className="ml-5 -mt-1 whitespace-nowrap rounded-full border border-[#383838] bg-[#161616] px-2.5 py-0.5 text-[11px] font-medium text-white">
              {cursor.label}
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}
