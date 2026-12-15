interface VoiceWaveProps {
  level: number
  active: boolean
}

const BAR_WEIGHTS = [0.45, 0.72, 0.95, 1.0, 0.92, 0.68, 0.42]

export function VoiceWave({ level, active }: VoiceWaveProps) {
  const clamped = Math.max(0.08, Math.min(1, level))
  return (
    <div
      aria-label={active ? 'Microphone active' : 'Microphone idle'}
      className="flex h-6 items-center gap-[3px] px-1"
    >
      {BAR_WEIGHTS.map((weight, idx) => {
        const heightPct = active
          ? Math.max(22, Math.min(100, Math.round((0.22 + clamped * 0.78 * weight) * 100)))
          : 22
        return (
          <span
            key={idx}
            style={{
              height: `${heightPct}%`,
              transition: 'height 70ms cubic-bezier(0.22, 1, 0.36, 1)',
            }}
            className={`w-[3px] rounded-full ${
              active
                ? 'bg-gradient-to-t from-sky-400 via-cyan-300 to-white shadow-[0_0_8px_rgba(56,189,248,0.65)]'
                : 'bg-white/30'
            }`}
          />
        )
      })}
    </div>
  )
}
